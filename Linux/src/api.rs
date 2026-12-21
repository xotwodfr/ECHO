//! ECHO's API as this client uses it (docs/api/openapi.yaml): a device token from
//! `POST /auth/device`, sent as a bearer header (the server's Origin check exempts it), the
//! allow-listed Subsonic proxy for the library, signed stream URLs for the player, which sends
//! no header of its own, plus the queue that follows the user and the play history. Blocking:
//! the window calls it from a worker thread and takes the answer back on its own.

use serde_json::{Value, json};

use crate::model::{
    Album, Artist, LyricLine, LyricWord, Lyrics, Playlist, QueueState, Song, WantedItem, album_of,
    encode, playlist_of, song_of, text,
};

#[derive(Debug, Clone)]
pub enum ApiError {
    /// 401: the token was revoked or expired, or the credentials were wrong; ECHO's error code.
    Unauthorized(Option<String>),
    /// 409 on the queue save: another device won; the body carries its queue and updatedAt.
    Conflict(Value),
    Failed(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ApiError::Unauthorized(code) => {
                write!(f, "signed out ({})", code.as_deref().unwrap_or("401"))
            }
            ApiError::Conflict(_) => write!(f, "changed_elsewhere"),
            ApiError::Failed(why) => write!(f, "{why}"),
        }
    }
}

#[derive(Clone, Default)]
pub struct SearchResults {
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub songs: Vec<Song>,
}

#[derive(Clone)]
pub struct Api {
    pub base: String,
    agent: ureq::Agent,
}

impl Api {
    pub fn new(base: &str) -> Self {
        // Error answers carry ECHO's code ({ "error": … }): read them instead of failing on status.
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build();
        Api {
            base: base.trim_end_matches('/').to_string(),
            agent: config.into(),
        }
    }

    fn answer(
        res: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<Value, ApiError> {
        let mut res = res.map_err(|e| ApiError::Failed(e.to_string()))?;
        let status = res.status().as_u16();
        let body: Value = res.body_mut().read_json().unwrap_or(Value::Null);
        let code = body["error"]
            .as_str()
            .or(body["code"].as_str())
            .map(String::from);
        match status {
            200..=299 => Ok(body),
            401 => Err(ApiError::Unauthorized(code)),
            409 => Err(ApiError::Conflict(body)),
            _ => Err(ApiError::Failed(
                code.unwrap_or_else(|| format!("HTTP {status}")),
            )),
        }
    }

    fn get(&self, token: &str, path: &str) -> Result<Value, ApiError> {
        let res = self
            .agent
            .get(format!("{}/api/v1{path}", self.base))
            .header("Authorization", format!("Bearer {token}"))
            .call();
        Self::answer(res)
    }

    fn send_json(
        &self,
        token: Option<&str>,
        method: &str,
        path: &str,
        body: &Value,
    ) -> Result<Value, ApiError> {
        let url = format!("{}/api/v1{path}", self.base);
        fn auth<S>(req: ureq::RequestBuilder<S>, token: Option<&str>) -> ureq::RequestBuilder<S> {
            match token {
                Some(t) => req.header("Authorization", format!("Bearer {t}")),
                None => req,
            }
        }
        match method {
            "PUT" => Self::answer(auth(self.agent.put(&url), token).send_json(body)),
            "DELETE" => Self::answer(auth(self.agent.delete(&url), token).call()),
            _ => Self::answer(auth(self.agent.post(&url), token).send_json(body)),
        }
    }

    /// A device token for this computer: credentials and, with two-factor on, the code, in one go.
    pub fn sign_in(
        &self,
        user: &str,
        password: &str,
        code: &str,
        name: &str,
    ) -> Result<String, ApiError> {
        let mut body = json!({ "username": user, "password": password, "name": name });
        if !code.trim().is_empty() {
            body["code"] = json!(code.trim());
        }
        let r = self.send_json(None, "POST", "/auth/device", &body)?;
        r["token"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| ApiError::Failed("no token in the answer".into()))
    }

    /// Ends this device's session on the server (Settings → Account → Sessions loses it).
    pub fn sign_out(&self, token: &str) {
        let _ = self.send_json(Some(token), "POST", "/auth/logout", &json!({}));
    }

    fn subsonic(&self, token: &str, method: &str, query: &str) -> Result<Value, ApiError> {
        let r = self.get(token, &format!("/navidrome/rest/{method}?{query}"))?;
        let r = r["subsonic-response"].clone();
        if r["status"] == "ok" {
            Ok(r)
        } else {
            Err(ApiError::Failed(
                r["error"]["message"]
                    .as_str()
                    .unwrap_or("Navidrome refused")
                    .into(),
            ))
        }
    }

    /// A state-changing Subsonic method: POST only, so the server's Origin check applies;
    /// a device token is exempt from it (the header carries the identity instead).
    fn subsonic_post(&self, token: &str, method: &str, query: &str) -> Result<Value, ApiError> {
        let r = self.send_json(
            Some(token),
            "POST",
            &format!("/navidrome/rest/{method}?{query}"),
            &json!({}),
        )?;
        let r = r["subsonic-response"].clone();
        if r["status"] == "ok" {
            Ok(r)
        } else {
            Err(ApiError::Failed(
                r["error"]["message"]
                    .as_str()
                    .unwrap_or("Navidrome refused")
                    .into(),
            ))
        }
    }

    pub fn albums(&self, token: &str) -> Result<Vec<Album>, ApiError> {
        let r = self.subsonic(token, "getAlbumList2", "type=alphabeticalByName&size=500")?;
        let list = r["albumList2"]["album"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(album_of).collect())
    }

    /// One album's songs, in album order (track numbers where the server sends them).
    pub fn album_songs(&self, token: &str, album_id: &str) -> Result<Vec<Song>, ApiError> {
        let r = self.subsonic(token, "getAlbum", &format!("id={}", encode(album_id)))?;
        let album = r["album"].clone();
        let list = album["song"].as_array().cloned().unwrap_or_default();
        let mut songs: Vec<Song> = list.iter().map(|s| song_of(s, Some(&album))).collect();
        songs.sort_by_key(|s| (s.track_no == 0, s.track_no));
        Ok(songs)
    }

    pub fn playlists(&self, token: &str) -> Result<Vec<Playlist>, ApiError> {
        let r = self.subsonic(token, "getPlaylists", "")?;
        let list = r["playlists"]["playlist"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(playlist_of).collect())
    }

    pub fn playlist_songs(&self, token: &str, playlist_id: &str) -> Result<Vec<Song>, ApiError> {
        let r = self.subsonic(token, "getPlaylist", &format!("id={}", encode(playlist_id)))?;
        let list = r["playlist"]["entry"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(|s| song_of(s, None)).collect())
    }

    pub fn starred(&self, token: &str) -> Result<SearchResults, ApiError> {
        let r = self.subsonic(token, "getStarred2", "")?;
        let s = &r["starred2"];
        Ok(SearchResults {
            artists: list(&s["artist"]).iter().map(artist_of).collect(),
            albums: list(&s["album"]).iter().map(album_of).collect(),
            songs: list(&s["song"]).iter().map(|x| song_of(x, None)).collect(),
        })
    }

    pub fn artists(&self, token: &str) -> Result<Vec<Artist>, ApiError> {
        let r = self.subsonic(token, "getArtists", "")?;
        let mut out = Vec::new();
        if let Some(indexes) = r["artists"]["index"].as_array() {
            for ix in indexes {
                out.extend(list(&ix["artist"]).iter().map(artist_of));
            }
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        Ok(out)
    }

    /// An artist page's albums (getArtist carries them), cheapest first call there is.
    pub fn artist_albums(&self, token: &str, artist_id: &str) -> Result<Vec<Album>, ApiError> {
        let r = self.subsonic(token, "getArtist", &format!("id={}", encode(artist_id)))?;
        Ok(list(&r["artist"]["album"]).iter().map(album_of).collect())
    }

    pub fn search(&self, token: &str, query: &str) -> Result<SearchResults, ApiError> {
        let r = self.subsonic(
            token,
            "search3",
            &format!(
                "query={}&songCount=50&albumCount=30&artistCount=15",
                encode(query)
            ),
        )?;
        let s = &r["searchResult3"];
        Ok(SearchResults {
            artists: list(&s["artist"]).iter().map(artist_of).collect(),
            albums: list(&s["album"]).iter().map(album_of).collect(),
            songs: list(&s["song"]).iter().map(|x| song_of(x, None)).collect(),
        })
    }

    /// A signed stream URL (6 h, this song only) the player opens without a header. GStreamer
    /// plays every format Navidrome holds, so the file comes as it is.
    pub fn stream_url(&self, token: &str, song_id: &str) -> Result<String, ApiError> {
        let r = self.get(token, &format!("/navidrome/stream-url/{}", encode(song_id)))?;
        let path = r["url"]
            .as_str()
            .ok_or_else(|| ApiError::Failed("no stream URL".into()))?;
        Ok(format!("{}{path}&format=raw", self.base))
    }

    /// Cover bytes through the proxy, under the device token (the server caches them a week).
    pub fn cover_bytes(&self, token: &str, cover_id: &str, size: u32) -> Result<Vec<u8>, ApiError> {
        let url = format!(
            "{}/api/v1/navidrome/cover/{}?size={size}",
            self.base,
            encode(cover_id)
        );
        let mut res = self
            .agent
            .get(&url)
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(|e| ApiError::Failed(e.to_string()))?;
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            let body: Value = res.body_mut().read_json().unwrap_or(Value::Null);
            let code = body["error"]
                .as_str()
                .or(body["code"].as_str())
                .map(String::from)
                .unwrap_or_else(|| format!("HTTP {status}"));
            return Err(if status == 401 {
                ApiError::Unauthorized(Some(code))
            } else {
                ApiError::Failed(code)
            });
        }
        res.body_mut()
            .read_to_vec()
            .map_err(|e| ApiError::Failed(e.to_string()))
    }

    /// Star or unstar a song or album (POST, per the proxy's state-changing allow-list).
    pub fn set_starred(&self, token: &str, kind: &str, id: &str, on: bool) -> Result<(), ApiError> {
        let param = match kind {
            "album" => "albumId",
            "artist" => "artistId",
            _ => "id",
        };
        let method = if on { "star" } else { "unstar" };
        self.subsonic_post(token, method, &format!("{param}={}", encode(id)))?;
        Ok(())
    }

    /// Play, half-played: `submission=false` at the start, true past the scrobble point
    /// (half the song or four minutes, as the web client counts it).
    pub fn scrobble(&self, token: &str, song_id: &str, submission: bool) {
        let _ = self.subsonic_post(
            token,
            "scrobble",
            &format!("id={}&submission={submission}", encode(song_id)),
        );
    }

    /// One play in ECHO's own history (it feeds the mixes); the server validates the track.
    pub fn record_play(
        &self,
        token: &str,
        song: &Song,
        context: Option<(&str, &str, &str)>,
    ) -> Result<(), ApiError> {
        let mut body = json!({ "track": song.to_track_json() });
        if let Some((kind, id, title)) = context {
            body["context"] = json!({ "kind": kind, "id": id, "title": title });
        }
        self.send_json(Some(token), "POST", "/me/plays", &body)?;
        Ok(())
    }

    /// Songs played lately, each once, latest first (for the home shelf).
    pub fn recent(&self, token: &str) -> Result<Vec<Song>, ApiError> {
        let r = self.get(token, "/me/plays/recent?limit=30")?;
        Ok(list(&r["tracks"])
            .iter()
            .map(|t| Song {
                id: text(&t["id"]),
                title: text(&t["title"]),
                artist: text(&t["artist"]),
                artist_id: t["artistId"].as_str().map(String::from),
                album: text(&t["album"]),
                album_id: t["albumId"].as_str().map(String::from),
                cover_art: t["cover"].as_str().and_then(crate::model::cover_id_pub),
                duration_ms: t["durationMs"].as_u64().unwrap_or(0),
                starred: false,
                track_no: 0,
                isrc: None,
            })
            .collect())
    }

    /// The saved queue and where in its song this device left off.
    pub fn load_queue(&self, token: &str) -> Result<(Option<QueueState>, u64, i64), ApiError> {
        let r = self.get(token, "/me/queue")?;
        let updated_at = r["updatedAt"].as_i64().unwrap_or(0);
        let position_ms = r["positionMs"].as_u64().unwrap_or(0);
        let queue = match &r["queue"] {
            Value::Null => None,
            q => Some(QueueState::from_json(q)),
        };
        Ok((queue, position_ms, updated_at))
    }

    /// Save the queue, compare-and-set on what this device last saw. A conflict comes back
    /// carrying the newer queue (ApiError::Conflict) so the caller can adopt it.
    pub fn save_queue(
        &self,
        token: &str,
        queue: &QueueState,
        position_ms: u64,
        base_updated_at: i64,
    ) -> Result<i64, ApiError> {
        let body = json!({
            "queue": queue.to_json(),
            "positionMs": position_ms,
            "baseUpdatedAt": base_updated_at,
        });
        let r = self.send_json(Some(token), "PUT", "/me/queue", &body)?;
        Ok(r["updatedAt"].as_i64().unwrap_or(base_updated_at))
    }

    /// The shared Wanted list (one list for everyone on the server).
    pub fn wanted(&self, token: &str) -> Result<Vec<WantedItem>, ApiError> {
        let r = self.get(token, "/wanted")?;
        Ok(list(&r).iter().map(wanted_of).collect())
    }

    pub fn add_wanted(&self, token: &str, text: &str) -> Result<WantedItem, ApiError> {
        let r = self.send_json(Some(token), "POST", "/wanted", &json!({ "text": text }))?;
        Ok(wanted_of(&r))
    }

    pub fn remove_wanted(&self, token: &str, id: i64) -> Result<(), ApiError> {
        self.send_json(Some(token), "DELETE", &format!("/wanted/{id}"), &json!({}))?;
        Ok(())
    }

    /// This song's lyrics (cache first on the server, then the sources). A 404 is a miss with
    /// the sources tried attached, not a failure: it comes back as Ok(None) via Lyrics::default.
    pub fn lyrics(&self, token: &str, song: &Song) -> Result<Option<Lyrics>, ApiError> {
        let q = format!(
            "trackKey={}&title={}&artist={}&album={}&durationMs={}",
            encode(&song.key()),
            encode(&song.title),
            encode(&song.artist),
            encode(&song.album),
            song.duration_ms,
        );
        match self.get(token, &format!("/lyrics?{q}")) {
            Ok(r) => Ok(if r["doc"].is_object() {
                let mut l = lyrics_of(&r["doc"]);
                // The user's own timing offset rides next to the doc (loader.ts Answer).
                l.offset_ms += r["override"]["offsetMs"].as_i64().unwrap_or(0);
                Some(l)
            } else {
                None
            }),
            Err(ApiError::Failed(code)) if code.starts_with("HTTP 404") => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The user's timing offset for a track ([ ] in the web client), ±50 ms a nudge.
    pub fn set_lyric_offset(&self, token: &str, song: &Song, offset_ms: i64) {
        let _ = self.send_json(
            Some(token),
            "PUT",
            &format!("/me/tracks/{}/override", encode(&song.key())),
            &json!({ "offsetMs": offset_ms }),
        );
    }
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn artist_of(a: &Value) -> Artist {
    Artist {
        id: text(&a["id"]),
        name: text(&a["name"]),
        album_count: a["albumCount"].as_u64().unwrap_or(0) as u32,
    }
}

fn wanted_of(w: &Value) -> WantedItem {
    WantedItem {
        id: w["id"].as_i64().unwrap_or(0),
        text: text(&w["text"]),
        status: text(&w["status"]),
        by: text(&w["by"]),
    }
}

fn lyrics_of(doc: &Value) -> Lyrics {
    Lyrics {
        sync: doc["sync"].as_str().unwrap_or("none").to_string(),
        source: doc["source"].as_str().unwrap_or("").to_string(),
        attribution: doc["attribution"]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        offset_ms: doc["offsetMs"].as_i64().unwrap_or(0),
        lines: list(&doc["lines"]).iter().map(line_of).collect(),
    }
}

fn line_of(l: &Value) -> LyricLine {
    LyricLine {
        text: text(&l["text"]),
        start_ms: l["start"].as_u64().unwrap_or(0),
        end_ms: l["end"].as_u64(),
        words: list(&l["words"])
            .iter()
            .map(|w| LyricWord {
                text: text(&w["text"]),
                start_ms: w["start"].as_u64().unwrap_or(0),
                end_ms: w["end"].as_u64().unwrap_or(0),
            })
            .collect(),
    }
}
