//! ECHO's shared shapes (src/shared/types.ts) as this client keeps them: a Navidrome song as a
//! `Track` (so a saved queue is one the web and Android clients can restore), plus the album,
//! playlist and lyric views over the same songs.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub album_id: Option<String>,
    pub cover_art: Option<String>,
    pub duration_ms: u64,
    pub starred: bool,
    pub track_no: u32,
    pub isrc: Option<String>,
}

impl Song {
    pub fn seconds(&self) -> u64 {
        self.duration_ms / 1000
    }

    pub fn key(&self) -> String {
        format!("navidrome:{}", self.id)
    }

    /// The web client's `Track` for this song (library-navidrome.ts trackOf), for `/me/plays`
    /// and the saved queue: a cover keeps only the proxy path the server accepts.
    pub fn to_track_json(&self) -> Value {
        let mut track = json!({
            "key": self.key(),
            "provider": "navidrome",
            "id": self.id,
            "title": self.title,
            "artists": [{ "name": self.artist }],
            "album": { "title": self.album, "key": format!("navidrome:{}", self.album_id.as_deref().unwrap_or(&self.id)) },
            "durationMs": self.duration_ms,
            "artwork": [],
        });
        if let Some(a) = &self.artist_id {
            track["artists"][0]["id"] = json!(a);
        }
        if let Some(a) = &self.album_id {
            track["album"]["id"] = json!(a);
        }
        if let Some(isrc) = &self.isrc {
            track["isrc"] = json!(isrc);
        }
        if let Some(cover) = &self.cover_art {
            track["artwork"] =
                json!([{ "url": format!("/api/v1/navidrome/cover/{cover}?size=600") }]);
        }
        track
    }

    /// A `Track` the way another client saved it (queueSync.ts savedQueue): the fields this
    /// client needs, the rest left behind.
    pub fn from_track_json(t: &Value) -> Option<Song> {
        let id = t["id"].as_str()?.to_string();
        let title = t["title"].as_str().unwrap_or_default().to_string();
        let artist = t["artists"][0]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let artist_id = t["artists"][0]["id"].as_str().map(String::from);
        let album = t["album"]["title"].as_str().unwrap_or_default().to_string();
        let album_id = t["album"]["id"].as_str().map(String::from);
        let cover_art = cover_id_of(t["artwork"][0]["url"].as_str().unwrap_or_default());
        Some(Song {
            id,
            title,
            artist,
            artist_id,
            album,
            album_id,
            cover_art,
            duration_ms: t["durationMs"].as_u64().unwrap_or(0),
            starred: false,
            track_no: 0,
            isrc: t["isrc"].as_str().map(String::from),
        })
    }
}

pub fn cover_id_pub(url: &str) -> Option<String> {
    cover_id_of(url)
}

/// The cover id inside `/api/v1/navidrome/cover/<id>?size=600`, nothing for any other URL.
fn cover_id_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("/api/v1/navidrome/cover/")?;
    let id = rest.split('?').next()?;
    if id.is_empty() || id.contains('/') {
        return None;
    }
    Some(decode(id))
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)] // kept from the Subsonic row; the queue/conversion uses the rest
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub cover_art: Option<String>,
    pub song_count: u32,
    pub duration_s: u64,
    pub starred: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub song_count: u32,
    pub cover_art: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub album_count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct WantedItem {
    pub id: i64,
    pub text: String,
    pub status: String,
    pub by: String,
}

/// One lyric line timed, word-timed where the source has words (docs/api/openapi.yaml /lyrics).
#[derive(Clone, Debug)]
#[allow(dead_code)] // line end, used when a line has no words
pub struct LyricLine {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub words: Vec<LyricWord>,
}

#[derive(Clone, Debug)]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Clone, Debug)]
pub struct Lyrics {
    pub sync: String, // word | line | none
    pub source: String,
    pub attribution: String,
    pub offset_ms: i64,
    pub lines: Vec<LyricLine>,
}

/// The saved queue (shared/types.ts QueueState) as `/me/queue` keeps it. Fields another
/// client omits are read as empty (queueSync.ts savedQueue).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QueueState {
    pub provider: String,
    pub now: Option<Value>,
    pub next_up: Vec<Value>,
    pub context: Vec<Value>,
    #[serde(default)]
    pub context_source: Option<Value>,
    pub history: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shuffle_order: Option<Vec<usize>>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, Value>,
}

impl QueueState {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn from_json(v: &Value) -> QueueState {
        let mut q = QueueState {
            provider: v["provider"].as_str().unwrap_or("navidrome").to_string(),
            now: match &v["now"] {
                Value::Null => None,
                other => Some(other.clone()),
            },
            next_up: track_list(&v["nextUp"]),
            context: track_list(&v["context"]),
            context_source: match &v["contextSource"] {
                Value::Null => None,
                other => Some(other.clone()),
            },
            history: track_list(&v["history"]),
            shuffle_order: None,
            extra: Default::default(),
        };
        if let Some(order) = v["shuffleOrder"].as_array() {
            q.shuffle_order = Some(
                order
                    .iter()
                    .filter_map(Value::as_u64)
                    .map(|n| n as usize)
                    .collect(),
            );
        }
        q
    }
}

fn track_list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The shared percent-encoding for a path or query segment (ids need not be plain).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(n) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(n);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A Subsonic song object, with its album's title/id as fallback (getAlbum rows carry both).
pub fn song_of(s: &Value, album: Option<&Value>) -> Song {
    let mut album_id = s["albumId"].as_str().map(String::from);
    let mut album_title = s["album"].as_str().map(String::from);
    let mut cover = s["coverArt"].as_str().map(String::from);
    if let Some(a) = album {
        album_id.get_or_insert_with(|| text(&a["id"]));
        if album_title.is_none() {
            album_title = a["name"].as_str().map(String::from);
        }
        cover.get_or_insert_with(|| text(&a["coverArt"]));
    }
    let isrc = match &s["isrc"] {
        Value::String(v) => Some(v.clone()),
        Value::Array(a) => a.first().and_then(Value::as_str).map(String::from),
        _ => None,
    };
    Song {
        id: text(&s["id"]),
        title: text(&s["title"]),
        artist: s["artist"].as_str().map(String::from).unwrap_or_default(),
        artist_id: s["artistId"].as_str().map(String::from),
        album: album_title.unwrap_or_default(),
        album_id,
        cover_art: cover.filter(|c| !c.is_empty()),
        duration_ms: s["duration"].as_u64().unwrap_or(0) * 1000,
        starred: !s["starred"].is_null(),
        track_no: s["track"].as_u64().unwrap_or(0) as u32,
        isrc,
    }
}

pub fn album_of(a: &Value) -> Album {
    Album {
        id: text(&a["id"]),
        name: text(&a["name"]),
        artist: text(&a["artist"]),
        artist_id: a["artistId"].as_str().map(String::from),
        cover_art: a["coverArt"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from),
        song_count: a["songCount"].as_u64().unwrap_or(0) as u32,
        duration_s: a["duration"].as_u64().unwrap_or(0),
        starred: !a["starred"].is_null(),
    }
}

pub fn playlist_of(p: &Value) -> Playlist {
    Playlist {
        id: text(&p["id"]),
        name: text(&p["name"]),
        owner: text(&p["owner"]),
        song_count: p["songCount"].as_u64().unwrap_or(0) as u32,
        cover_art: p["coverArt"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn song() -> Song {
        Song {
            id: "al-1-t1".into(),
            title: "Copper Rain".into(),
            artist: "Lowfield".into(),
            artist_id: Some("ar-1".into()),
            album: "First Light".into(),
            album_id: Some("al-1".into()),
            cover_art: Some("al-1".into()),
            duration_ms: 213_000,
            starred: true,
            track_no: 1,
            isrc: Some("GBXXX2600001".into()),
        }
    }

    #[test]
    fn track_json_matches_the_shared_track_shape() {
        let t = song().to_track_json();
        assert_eq!(t["key"], "navidrome:al-1-t1");
        assert_eq!(t["provider"], "navidrome");
        assert_eq!(t["artists"][0]["name"], "Lowfield");
        assert_eq!(t["artists"][0]["id"], "ar-1");
        assert_eq!(t["album"]["id"], "al-1");
        assert_eq!(t["album"]["title"], "First Light");
        assert_eq!(t["album"]["key"], "navidrome:al-1");
        assert_eq!(
            t["artwork"][0]["url"],
            "/api/v1/navidrome/cover/al-1?size=600"
        );
        assert_eq!(t["durationMs"], 213_000);
    }

    #[test]
    fn track_json_roundtrips_through_from_track_json() {
        let back = Song::from_track_json(&song().to_track_json()).unwrap();
        assert_eq!(back.id, "al-1-t1");
        assert_eq!(back.cover_art.as_deref(), Some("al-1"));
        assert_eq!(back.duration_ms, 213_000);
        // A cover that is not ECHO's proxy path is not ours to fetch.
        let foreign = json!({ "id": "x", "title": "t", "artists": [{"name": "a"}],
            "album": {"title": "al"}, "durationMs": 1,
            "artwork": [{ "url": "https://example.com/c.jpg" }] });
        assert_eq!(Song::from_track_json(&foreign).unwrap().cover_art, None);
    }

    #[test]
    fn song_of_takes_the_album_cover_and_title_as_fallbacks() {
        let row = json!({ "id": "t1", "title": "One", "artist": "A", "duration": 200,
                         "starred": "2026-01-01T00:00:00Z" });
        let album = json!({ "id": "al-9", "name": "Nine", "coverArt": "cov-9" });
        let s = song_of(&row, Some(&album));
        assert_eq!(s.album_id.as_deref(), Some("al-9"));
        assert_eq!(s.album, "Nine");
        assert_eq!(s.cover_art.as_deref(), Some("cov-9"));
        assert!(s.starred);
        assert_eq!(s.duration_ms, 200_000);
    }

    #[test]
    fn saved_queue_reads_missing_fields_as_empty() {
        // Another client omits what is empty or default (queueSync.ts savedQueue).
        let q = QueueState::from_json(&json!({ "now": song().to_track_json() }));
        assert_eq!(q.provider, "navidrome");
        assert!(q.next_up.is_empty() && q.context.is_empty() && q.history.is_empty());
        assert!(q.now.is_some());
    }

    #[test]
    fn encode_keeps_unreserved_and_escapes_the_rest() {
        assert_eq!(encode("a b/c:d"), "a%20b%2Fc%3Ad");
        assert_eq!(encode("navidrome:al-1"), "navidrome%3Aal-1");
    }
}
