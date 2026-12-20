//! ECHO for Linux: egui, GStreamer and libsecret. Sign in with a device token kept in the
//! Secret Service, browse and search the Navidrome library, playlists and starred songs, play
//! with a queue that follows the user between devices, synced lyrics, scrobbling, the Wanted
//! list, and MPRIS for the desktop's media keys (README.md).

mod api;
mod model;
mod mpris;
mod secrets;

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use api::{Api, ApiError, SearchResults};
use eframe::egui;
use gio::glib::object::ObjectExt;
use model::{Album, Artist, Lyrics, Playlist, QueueState, Song, WantedItem};

const APP_NAME: &str = "ECHO";

#[derive(Clone, Copy, PartialEq)]
enum Repeat {
    Off,
    All,
    One,
}

#[derive(Clone)]
#[allow(dead_code)] // the id on Artist is carried for the page's next open
enum Page {
    Albums,
    Album(String, String), // id, name
    Playlists,
    Playlist(String, String),
    Artists,
    Artist(String, String),
    Starred,
    Search,
    Recent,
    Queue,
    Lyrics,
    Wanted,
}

enum PlayEvent {
    Ended,
    Failed(String),
}

enum Msg {
    SavedToken(Option<String>),
    SignIn(Result<String, ApiError>),
    Albums(u64, Result<Vec<Album>, ApiError>),
    AlbumSongs(u64, String, Result<Vec<Song>, ApiError>),
    Playlists(u64, Result<Vec<Playlist>, ApiError>),
    PlaylistSongs(u64, String, Result<Vec<Song>, ApiError>),
    Starred(u64, Result<SearchResults, ApiError>),
    Recent(u64, Result<Vec<Song>, ApiError>),
    ArtistsList(u64, Result<Vec<Artist>, ApiError>),
    ArtistAlbums(u64, Result<Vec<Album>, ApiError>),
    Search(u64, Result<SearchResults, ApiError>),
    StreamUrl(String, u64, Result<String, ApiError>),
    Cover(String, Result<Vec<u8>, ApiError>),
    Lyrics(String, Option<Lyrics>),
    QueueLoaded(Result<(Option<QueueState>, u64, i64), ApiError>),
    QueueSaved(Result<i64, ApiError>),
    QueueConflict(Value),
    WantedList(u64, Result<Vec<WantedItem>, ApiError>),
    WantedAdded(Result<WantedItem, ApiError>),
    Ignored,
}

use serde_json::Value;

struct App {
    ctx: egui::Context,
    api: Api,
    server_input: String,
    token: Option<String>,
    username: String,
    password: String,
    totp: String,
    signin_msg: String,
    signing_in: bool,

    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    page: Page,
    status: String,
    albums_gen: u64,
    songs_gen: u64,
    playlists_gen: u64,
    starred_gen: u64,
    recent_gen: u64,
    artists_gen: u64,
    search_gen: u64,
    wanted_gen: u64,

    albums: Vec<Album>,
    artist_albums: Vec<Album>,
    pending_play: Option<(String, String, String)>, // album id, kind, title: play on arrival
    album_filter: String,
    current_songs: Vec<Song>,
    playlists: Vec<Playlist>,
    starred: SearchResults,
    artists: Vec<Artist>,
    search_query: String,
    search_results: SearchResults,
    search_ran: bool,
    recent: Vec<Song>,
    wanted: Vec<WantedItem>,
    wanted_input: String,

    covers: HashMap<String, egui::TextureHandle>,
    cover_pending: HashSet<String>,

    play: gst_play::Play,
    _signals: gst_play::PlaySignalAdapter,
    play_rx: Receiver<PlayEvent>,
    loaded_id: Option<String>,
    pending_seek_s: Option<f64>,

    now: Option<Song>,
    next_up: Vec<Song>,
    context_rest: Vec<Song>,
    history: Vec<Song>,
    source_list: Vec<Song>,
    context_info: Option<(String, String, String)>,
    playing: bool,
    loading: bool,
    position_s: f64,
    duration_s: f64,
    seek_s: f64,
    seeking: bool,
    volume: f64,
    repeat: Repeat,
    shuffle: bool,
    shuffle_saved: Option<Vec<Song>>,
    play_seq: u64,
    scrobble_stage: u8, // 0 nothing sent, 1 now-playing sent, 2 submission sent

    queue_base: i64,
    queue_dirty: bool,
    queue_dirty_since: Instant,
    queue_saving: bool,
    queue_notice: String,
    last_save: Instant,

    lyrics: Option<Lyrics>,
    lyrics_for: Option<String>,
    lyrics_loading: bool,
    lyric_user_offset_ms: i64,
    last_lyric_line: Option<usize>,

    mpris_state: mpris::Shared,
    mpris_rx: Receiver<mpris::Cmd>,
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn mmss_ms(ms: u64) -> String {
    mmss(ms as f64 / 1000.0)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let server = secrets::initial_server();
        let (tx, rx) = channel::<Msg>();
        let (mpris_tx, mpris_rx) = channel::<mpris::Cmd>();
        let mpris_state = mpris::shared();
        mpris::start(mpris_state.clone(), mpris_tx, cc.egui_ctx.clone());

        let play = gst_play::Play::new(None::<gst_play::PlayVideoRenderer>);
        if let Ok(desc) = std::env::var("ECHO_AUDIO_SINK")
            && let Ok(sink) = gst::parse::launch(&desc)
        {
            play.pipeline().set_property("audio-sink", &sink);
        }
        let signals = gst_play::PlaySignalAdapter::new(&play);
        let (ptx, prx) = channel::<PlayEvent>();
        let ended_tx = ptx.clone();
        let ended_ctx = cc.egui_ctx.clone();
        signals.connect_end_of_stream(move |_| {
            let _ = ended_tx.send(PlayEvent::Ended);
            ended_ctx.request_repaint();
        });
        let err_ctx = cc.egui_ctx.clone();
        signals.connect_error(move |_, err, _| {
            let _ = ptx.send(PlayEvent::Failed(err.to_string()));
            err_ctx.request_repaint();
        });

        let app = App {
            ctx: cc.egui_ctx.clone(),
            api: Api::new(&server),
            server_input: server.clone(),
            token: None,
            username: String::new(),
            password: String::new(),
            totp: String::new(),
            signin_msg: String::new(),
            signing_in: false,
            tx,
            rx,
            page: Page::Albums,
            status: String::new(),
            albums_gen: 0,
            songs_gen: 0,
            playlists_gen: 0,
            starred_gen: 0,
            recent_gen: 0,
            artists_gen: 0,
            search_gen: 0,
            wanted_gen: 0,
            albums: Vec::new(),
            artist_albums: Vec::new(),
            pending_play: None,
            album_filter: String::new(),
            current_songs: Vec::new(),
            playlists: Vec::new(),
            starred: SearchResults::default(),
            artists: Vec::new(),
            search_query: String::new(),
            search_results: SearchResults::default(),
            search_ran: false,
            recent: Vec::new(),
            wanted: Vec::new(),
            wanted_input: String::new(),
            covers: HashMap::new(),
            cover_pending: HashSet::new(),
            play,
            _signals: signals,
            play_rx: prx,
            loaded_id: None,
            pending_seek_s: None,
            now: None,
            next_up: Vec::new(),
            context_rest: Vec::new(),
            history: Vec::new(),
            source_list: Vec::new(),
            context_info: None,
            playing: false,
            loading: false,
            position_s: 0.0,
            duration_s: 0.0,
            seek_s: 0.0,
            seeking: false,
            volume: 1.0,
            repeat: Repeat::Off,
            shuffle: false,
            shuffle_saved: None,
            play_seq: 0,
            scrobble_stage: 0,
            queue_base: 0,
            queue_dirty: false,
            queue_dirty_since: Instant::now(),
            queue_saving: false,
            queue_notice: String::new(),
            last_save: Instant::now(),
            lyrics: None,
            lyrics_for: None,
            lyrics_loading: false,
            lyric_user_offset_ms: 0,
            last_lyric_line: None,
            mpris_state,
            mpris_rx,
        };
        // The saved device token, looked up off the window's thread: libsecret may prompt.
        let tx = app.tx.clone();
        let ctx = app.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::SavedToken(secrets::saved_token(&server)));
            ctx.request_repaint();
        });
        app
    }

    fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    fn run_bg<F>(&self, f: F)
    where
        F: FnOnce() -> Msg + Send + 'static,
    {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    fn next_gen(slot: &mut u64) -> u64 {
        *slot += 1;
        *slot
    }

    // ---- sign-in ---------------------------------------------------------------------------

    fn try_sign_in(&mut self) {
        if self.username.trim().is_empty() || self.password.is_empty() || self.signing_in {
            return;
        }
        let server = self.server_input.trim().trim_end_matches('/').to_string();
        if server.is_empty() {
            self.signin_msg = "Enter the ECHO server address.".into();
            return;
        }
        if server != self.api.base {
            self.api = Api::new(&server);
            self.token = None;
        }
        secrets::save_server(&server);
        self.signing_in = true;
        self.signin_msg = "Signing in…".into();
        let api = self.api.clone();
        let (u, p, c) = (
            self.username.clone(),
            self.password.clone(),
            self.totp.clone(),
        );
        let mut name = format!("ECHO for Linux ({})", hostname());
        name.truncate(64);
        self.run_bg(move || Msg::SignIn(api.sign_in(&u, &p, &c, &name)));
    }

    fn after_sign_in(&mut self) {
        self.signing_in = false;
        self.password.clear();
        self.totp.clear();
        self.signin_msg.clear();
        self.page = Page::Albums;
        self.load_albums();
        self.load_queue();
        self.load_recent();
    }

    fn signed_out(&mut self, why: &str) {
        secrets::forget_token_async(self.api.base.clone());
        self.token = None;
        self.play.stop();
        self.playing = false;
        self.loading = false;
        self.loaded_id = None;
        self.now = None;
        self.next_up.clear();
        self.context_rest.clear();
        self.history.clear();
        self.source_list.clear();
        self.queue_base = 0;
        self.queue_dirty = false;
        self.lyrics = None;
        self.lyrics_for = None;
        self.signin_msg = why.to_string();
        self.update_mpris();
    }

    fn sign_out_click(&mut self) {
        if let Some(token) = self.token.take() {
            let api = self.api.clone();
            std::thread::spawn(move || api.sign_out(&token));
        }
        // signed_out forgets again and stops the player; the token is already taken.
        self.play.stop();
        self.playing = false;
        self.loaded_id = None;
        self.now = None;
        self.next_up.clear();
        self.context_rest.clear();
        self.history.clear();
        self.lyrics = None;
        self.lyrics_for = None;
        self.queue_base = 0;
        self.queue_dirty = false;
        secrets::forget_token_async(self.api.base.clone());
        self.signin_msg = String::new();
        self.update_mpris();
    }

    fn failed(&mut self, e: &ApiError) {
        match e {
            ApiError::Unauthorized(_) => self.signed_out("Signed out. Sign in again."),
            ApiError::Conflict(_) => {}
            ApiError::Failed(why) => {
                self.status = format!("ECHO did not answer: {why}");
            }
        }
    }

    // ---- library loads -----------------------------------------------------------------------

    fn load_albums(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.albums_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.status = if self.albums.is_empty() {
            "Loading your albums…".into()
        } else {
            self.status.clone()
        };
        self.run_bg(move || Msg::Albums(req_id, api.albums(&token)));
    }

    fn load_playlists(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.playlists_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::Playlists(req_id, api.playlists(&token)));
    }

    fn load_starred(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.starred_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::Starred(req_id, api.starred(&token)));
    }

    fn load_recent(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.recent_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::Recent(req_id, api.recent(&token)));
    }

    fn load_artists(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.artists_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::ArtistsList(req_id, api.artists(&token)));
    }

    fn load_wanted(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.wanted_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::WantedList(req_id, api.wanted(&token)));
    }

    fn open_album(&mut self, id: String, name: String) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.songs_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.page = Page::Album(id.clone(), name);
        self.current_songs.clear();
        self.run_bg(move || Msg::AlbumSongs(req_id, id.clone(), api.album_songs(&token, &id)));
    }

    fn open_playlist(&mut self, id: String, name: String) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.songs_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.page = Page::Playlist(id.clone(), name);
        self.current_songs.clear();
        self.run_bg(move || {
            Msg::PlaylistSongs(req_id, id.clone(), api.playlist_songs(&token, &id))
        });
    }

    fn open_artist(&mut self, id: String, name: String) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.artists_gen))
        else {
            return;
        };
        let api = self.api.clone();
        self.page = Page::Artist(id.clone(), name);
        self.artist_albums.clear();
        self.run_bg(move || Msg::ArtistAlbums(req_id, api.artist_albums(&token, &id)));
    }

    fn do_search(&mut self) {
        let (Some(token), req_id) = (self.token.clone(), Self::next_gen(&mut self.search_gen))
        else {
            return;
        };
        let q = self.search_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let api = self.api.clone();
        self.page = Page::Search;
        self.search_ran = false;
        self.run_bg(move || Msg::Search(req_id, api.search(&token, &q)));
    }

    fn fetch_cover(&mut self, cover_id: &str) {
        if self.covers.contains_key(cover_id) || self.cover_pending.contains(cover_id) {
            return;
        }
        let Some(token) = self.token.clone() else {
            return;
        };
        let api = self.api.clone();
        let id = cover_id.to_string();
        self.cover_pending.insert(id.clone());
        self.run_bg(move || Msg::Cover(id.clone(), api.cover_bytes(&token, &id, 300)));
    }

    fn cover(&mut self, cover_id: Option<&str>) -> Option<egui::TextureHandle> {
        let id = cover_id?;
        if !id.is_empty() {
            self.fetch_cover(id);
        }
        self.covers.get(id).cloned()
    }

    // ---- playback ----------------------------------------------------------------------------

    fn mark_dirty(&mut self) {
        if !self.queue_dirty {
            self.queue_dirty_since = Instant::now();
        }
        self.queue_dirty = true;
    }

    fn queue_state(&self) -> QueueState {
        let mut q = QueueState {
            provider: "navidrome".into(),
            now: self.now.as_ref().map(|s| s.to_track_json()),
            next_up: self.next_up.iter().map(|s| s.to_track_json()).collect(),
            context: self
                .context_rest
                .iter()
                .map(|s| s.to_track_json())
                .collect(),
            context_source: self
                .context_info
                .as_ref()
                .map(|(k, i, t)| serde_json::json!({ "kind": k, "id": i, "title": t })),
            history: self.history.iter().map(|s| s.to_track_json()).collect(),
            shuffle_order: None,
            extra: Default::default(),
        };
        // The server refuses a body over 64 KB: shed history, then the far context (queueSync.ts).
        while serde_json::to_string(&q.to_json())
            .map(|s| s.len())
            .unwrap_or(0)
            > 60_000
        {
            if q.history.len() > 20 {
                let drop = q.history.len() - 20;
                q.history.drain(..drop);
            } else if !q.context.is_empty() {
                let keep = q.context.len() / 2;
                q.context.truncate(keep);
            } else if !q.next_up.is_empty() {
                q.next_up.pop();
            } else {
                break;
            }
        }
        q
    }

    fn maybe_save_queue(&mut self) {
        if self.queue_saving {
            return;
        }
        let playing_periodic = self.playing && self.last_save.elapsed() >= Duration::from_secs(15);
        if playing_periodic {
            self.mark_dirty();
        }
        if !self.queue_dirty || self.queue_dirty_since.elapsed() < Duration::from_secs(2) {
            return;
        }
        let Some(token) = self.token.clone() else {
            return;
        };
        let api = self.api.clone();
        let queue = self.queue_state();
        let position_ms = (self.position_s * 1000.0) as u64;
        let base = self.queue_base;
        self.queue_saving = true;
        self.queue_dirty = false;
        self.last_save = Instant::now();
        self.run_bg(
            move || match api.save_queue(&token, &queue, position_ms, base) {
                Ok(at) => Msg::QueueSaved(Ok(at)),
                Err(ApiError::Conflict(body)) => Msg::QueueConflict(body),
                Err(e) => Msg::QueueSaved(Err(e)),
            },
        );
    }

    fn load_queue(&mut self) {
        let Some(token) = self.token.clone() else {
            return;
        };
        let api = self.api.clone();
        self.run_bg(move || Msg::QueueLoaded(api.load_queue(&token)));
    }

    fn adopt_queue(
        &mut self,
        saved: &QueueState,
        position_ms: u64,
        updated_at: i64,
        playhead: bool,
    ) {
        self.queue_base = updated_at;
        // This client plays Navidrome alone: a saved YouTube track (the web client's other
        // queue slot, normally) is dropped, never offered to the player.
        let mine = |t: &Value| t["provider"].as_str() != Some("youtube");
        self.next_up = saved
            .next_up
            .iter()
            .filter(|t| mine(t))
            .filter_map(Song::from_track_json)
            .collect();
        self.context_rest = saved
            .context
            .iter()
            .filter_map(Song::from_track_json)
            .collect();
        self.history = saved
            .history
            .iter()
            .filter_map(Song::from_track_json)
            .collect();
        self.context_info = saved.context_source.as_ref().and_then(|c| {
            Some((
                c["kind"].as_str()?.to_string(),
                c["id"].as_str().unwrap_or_default().to_string(),
                c["title"].as_str().unwrap_or_default().to_string(),
            ))
        });
        self.now = saved.now.as_ref().and_then(Song::from_track_json);
        let mut all = self.history.clone();
        if let Some(n) = &self.now {
            all.push(n.clone());
        }
        all.extend(self.next_up.iter().cloned());
        all.extend(self.context_rest.iter().cloned());
        self.source_list = all;
        self.shuffle_saved = None;
        self.shuffle = false;
        self.position_s = position_ms as f64 / 1000.0;
        self.duration_s = self.now.as_ref().map(|s| s.seconds() as f64).unwrap_or(0.0);
        self.loaded_id = None;
        self.playing = false;
        if playhead && self.now.is_some() {
            self.pending_seek_s = Some(self.position_s);
        }
        self.update_mpris();
    }

    fn play_context(
        &mut self,
        songs: Vec<Song>,
        start: usize,
        ctx: Option<(String, String, String)>,
    ) {
        let Some(first) = songs.get(start).cloned() else {
            return;
        };
        self.history = songs[..start].to_vec();
        if self.history.len() > 50 {
            let drop = self.history.len() - 50;
            self.history.drain(..drop);
        }
        self.context_rest = songs[start + 1..].to_vec();
        self.next_up.clear();
        self.source_list = songs;
        self.context_info = ctx;
        self.now = Some(first);
        self.shuffle_saved = None;
        if self.shuffle {
            self.shuffle_saved = Some(self.context_rest.clone());
            shuffle_vec(&mut self.context_rest);
        }
        self.load_now();
    }

    fn load_now(&mut self) {
        let Some(song) = self.now.clone() else { return };
        let Some(token) = self.token.clone() else {
            return;
        };
        self.play_seq += 1;
        let seq = self.play_seq;
        self.loading = true;
        self.playing = false;
        self.loaded_id = None;
        self.position_s = 0.0;
        self.seek_s = 0.0;
        self.duration_s = song.seconds() as f64;
        self.scrobble_stage = 0;
        self.lyrics = None;
        self.lyrics_for = None;
        self.lyrics_loading = true;
        self.lyric_user_offset_ms = 0;
        self.last_lyric_line = None;
        self.play.stop();
        self.update_mpris();

        let api = self.api.clone();
        let id = song.id.clone();
        let token1 = token.clone();
        self.run_bg(move || Msg::StreamUrl(id.clone(), seq, api.stream_url(&token1, &id)));

        let api2 = self.api.clone();
        let song2 = song.clone();
        let token2 = token.clone();
        self.run_bg(move || {
            Msg::Lyrics(
                song2.id.clone(),
                api2.lyrics(&token2, &song2).ok().flatten(),
            )
        });
        // "Now playing" to Navidrome (submission=false); the play itself is recorded by the
        // scrobble point below, as the web client does.
        let api3 = self.api.clone();
        let id3 = song.id.clone();
        let token3 = token.clone();
        std::thread::spawn(move || api3.scrobble(&token3, &id3, false));
        self.scrobble_stage = 1;
        self.mark_dirty();
    }

    fn on_stream_ready(&mut self, seq: u64, url: String) {
        if seq != self.play_seq {
            return; // a newer tap won meanwhile
        }
        self.play.set_uri(Some(&url));
        self.play.set_volume(self.volume);
        if let Some(at) = self.pending_seek_s.take() {
            self.play.seek(gst::ClockTime::from_seconds(at as u64));
        }
        self.play.play();
        self.playing = true;
        self.loading = false;
        if let Some(n) = &self.now {
            self.loaded_id = Some(n.id.clone());
            self.duration_s = n.seconds() as f64;
        }
        self.update_mpris();
    }

    fn toggle_play(&mut self) {
        if self.now.is_none() {
            return;
        }
        if self.playing {
            self.play.pause();
            self.playing = false;
        } else if self.loaded_id.as_deref() == self.now.as_ref().map(|s| s.id.as_str()) {
            self.play.play();
            self.playing = true;
        } else {
            self.load_now();
            return;
        }
        self.position_s = self
            .play
            .position()
            .map(|t| t.seconds() as f64)
            .unwrap_or(self.position_s);
        self.mark_dirty();
        self.update_mpris();
    }

    fn seek_to(&mut self, secs: f64) {
        if self.now.is_none() {
            return;
        }
        self.position_s = secs.max(0.0);
        self.seek_s = self.position_s;
        self.play
            .seek(gst::ClockTime::from_seconds(self.position_s as u64));
        self.mark_dirty();
        self.update_mpris();
    }

    fn push_history(&mut self, song: &Song) {
        self.history.push(song.clone());
        if self.history.len() > 50 {
            let drop = self.history.len() - 50;
            self.history.drain(..drop);
        }
    }

    fn next_track(&mut self, auto: bool) {
        if self.now.is_none() {
            return;
        }
        if auto && self.repeat == Repeat::One {
            self.seek_to(0.0);
            self.scrobble_stage = 1;
            if let (Some(token), Some(song)) = (self.token.clone(), self.now.clone()) {
                let api = self.api.clone();
                std::thread::spawn(move || api.scrobble(&token, &song.id, false));
            }
            return;
        }
        let current = self.now.clone().unwrap();
        if !self.next_up.is_empty() {
            self.push_history(&current);
            self.now = Some(self.next_up.remove(0));
            self.load_now();
            return;
        }
        if !self.context_rest.is_empty() {
            self.push_history(&current);
            self.now = Some(self.context_rest.remove(0));
            self.load_now();
            return;
        }
        if self.repeat == Repeat::All && !self.source_list.is_empty() {
            let list = self.source_list.clone();
            self.play_context(list, 0, self.context_info.clone());
            return;
        }
        self.playing = false;
        self.play.stop();
        self.loaded_id = None;
        self.position_s = 0.0;
        self.mark_dirty();
        self.update_mpris();
    }

    fn prev_track(&mut self) {
        if self.now.is_none() {
            return;
        }
        if self.position_s > 3.0 {
            self.seek_to(0.0);
            return;
        }
        if let Some(prev) = self.history.pop() {
            let current = self.now.take().unwrap();
            self.context_rest.insert(0, current);
            self.now = Some(prev);
            self.load_now();
        } else {
            self.seek_to(0.0);
        }
    }

    fn enqueue(&mut self, song: Song, play_next: bool) {
        if play_next {
            self.next_up.insert(0, song);
        } else {
            self.next_up.push(song);
        }
        if self.now.is_none() {
            self.next_track(false);
            return;
        }
        self.mark_dirty();
        self.status = if play_next {
            "Will play next.".into()
        } else {
            "Added to the queue.".into()
        };
    }

    fn jump_ahead(&mut self, index: usize) {
        // index into [next_up..., context_rest...] combined ahead-list of the current song.
        let mut ahead: Vec<Song> = Vec::new();
        ahead.extend(self.next_up.iter().cloned());
        ahead.extend(self.context_rest.iter().cloned());
        let Some(target) = ahead.get(index).cloned() else {
            return;
        };
        if let Some(cur) = self.now.clone() {
            self.push_history(&cur);
        }
        for s in &ahead[..index] {
            self.push_history(s);
        }
        self.now = Some(target);
        self.next_up.clear();
        self.context_rest = ahead[index + 1..].to_vec();
        self.load_now();
    }

    fn remove_ahead(&mut self, index: usize) {
        let n_next = self.next_up.len();
        if index < n_next {
            self.next_up.remove(index);
        } else if index - n_next < self.context_rest.len() {
            self.context_rest.remove(index - n_next);
        }
        self.mark_dirty();
    }

    fn set_repeat(&mut self, r: Repeat) {
        self.repeat = r;
        let s = self.mpris_state.clone();
        let mut snap = s.lock().unwrap();
        snap.loop_status = match r {
            Repeat::Off => "None",
            Repeat::All => "Playlist",
            Repeat::One => "Track",
        }
        .into();
    }

    fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.shuffle_saved = Some(self.context_rest.clone());
            shuffle_vec(&mut self.context_rest);
        } else if let Some(saved) = self.shuffle_saved.take() {
            // Only the still-unplayed tail returns to its written order.
            let tail = self.context_rest.len();
            if saved.len() >= tail {
                let played = saved.len() - tail;
                self.context_rest = saved[played..].to_vec();
            }
        }
        self.mark_dirty();
    }

    fn set_volume(&mut self, v: f64) {
        self.volume = v.clamp(0.0, 1.0);
        self.play.set_volume(self.volume);
        self.update_mpris();
    }

    fn check_scrobble_point(&mut self) {
        if self.scrobble_stage != 1 || !self.playing {
            return;
        }
        let Some(song) = self.now.clone() else { return };
        let at_ms = self.position_s * 1000.0;
        let point = (song.duration_ms / 2).max(1);
        if at_ms >= point as f64 || at_ms >= (4 * 60_000) as f64 {
            self.scrobble_stage = 2;
            let (Some(token), api) = (self.token.clone(), self.api.clone()) else {
                return;
            };
            let song2 = song.clone();
            let ctx = self.context_info.clone();
            std::thread::spawn(move || {
                api.scrobble(&token, &song2.id, true);
                let _ = api.record_play(
                    &token,
                    &song2,
                    ctx.as_ref()
                        .map(|(k, i, t)| (k.as_str(), i.as_str(), t.as_str())),
                );
            });
        }
    }

    fn set_starred(&mut self, kind: &str, id: String, on: bool) {
        let Some(token) = self.token.clone() else {
            return;
        };
        let api = self.api.clone();
        let kind = kind.to_string();
        self.run_bg(move || {
            let _ = api.set_starred(&token, &kind, &id, on);
            Msg::Ignored // the optimistic flip already happened in the UI
        });
    }

    fn update_mpris(&mut self) {
        let mut snap = self.mpris_state.lock().unwrap();
        snap.status = if self.playing {
            "Playing".into()
        } else if self.now.is_some() {
            "Paused".into()
        } else {
            "Stopped".into()
        };
        if let Some(n) = &self.now {
            snap.title = n.title.clone();
            snap.artist = n.artist.clone();
            snap.album = n.album.clone();
            snap.track_id = n.id.clone();
            snap.length_us = (n.duration_ms * 1000) as i64;
        } else {
            snap.title.clear();
            snap.artist.clear();
            snap.album.clear();
            snap.track_id.clear();
            snap.length_us = 0;
        }
        snap.position_us = (self.position_s * 1_000_000.0) as i64;
        snap.position_at = Some(Instant::now());
        snap.loop_status = match self.repeat {
            Repeat::Off => "None",
            Repeat::All => "Playlist",
            Repeat::One => "Track",
        }
        .into();
        snap.shuffle = self.shuffle;
        snap.volume = self.volume;
    }

    fn apply_mpris(&mut self, cmd: mpris::Cmd) {
        match cmd {
            mpris::Cmd::PlayPause => self.toggle_play(),
            mpris::Cmd::Play => {
                if !self.playing {
                    self.toggle_play();
                }
            }
            mpris::Cmd::Pause => {
                if self.playing {
                    self.toggle_play();
                }
            }
            mpris::Cmd::Stop => {
                if self.playing {
                    self.toggle_play();
                }
                self.play.stop();
                self.loaded_id = None;
            }
            mpris::Cmd::Next => self.next_track(false),
            mpris::Cmd::Previous => self.prev_track(),
            mpris::Cmd::Seek(offset_us) => {
                let to = self.position_s + offset_us as f64 / 1_000_000.0;
                self.seek_to(to);
            }
            mpris::Cmd::SetPosition(pos_us) => self.seek_to(pos_us as f64 / 1_000_000.0),
            mpris::Cmd::SetLoop(s) => {
                self.set_repeat(match s.as_str() {
                    "Playlist" => Repeat::All,
                    "Track" => Repeat::One,
                    _ => Repeat::Off,
                });
                self.mark_dirty();
            }
            mpris::Cmd::SetShuffle(on) => self.set_shuffle(on),
            mpris::Cmd::SetVolume(v) => self.set_volume(v),
        }
    }

    // ---- message handling ---------------------------------------------------------------------

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::SavedToken(token) => {
                if self.token.is_none()
                    && let Some(t) = token
                {
                    self.token = Some(t);
                    self.load_albums();
                    self.load_queue();
                    self.load_recent();
                }
            }
            Msg::SignIn(r) => match r {
                Ok(token) => {
                    secrets::save_token_async(self.api.base.clone(), token.clone());
                    self.token = Some(token);
                    self.after_sign_in();
                }
                Err(ApiError::Unauthorized(Some(c))) if c == "totp_required" => {
                    self.signing_in = false;
                    self.signin_msg = "Enter the code from your authenticator app too.".into();
                }
                Err(ApiError::Unauthorized(Some(c))) if c == "bad_code" => {
                    self.signing_in = false;
                    self.signin_msg = "That code did not work. Try the next one.".into();
                }
                Err(ApiError::Unauthorized(_)) => {
                    self.signing_in = false;
                    self.signin_msg = "Username or password is incorrect.".into();
                }
                Err(ApiError::Failed(c)) if c == "rate_limited" => {
                    self.signing_in = false;
                    self.signin_msg = "Too many attempts. Wait a minute and try again.".into();
                }
                Err(e) => {
                    self.signing_in = false;
                    self.signin_msg = format!("ECHO did not answer: {e}");
                }
            },
            Msg::Albums(req_id, r) => {
                if req_id != self.albums_gen {
                    return;
                }
                match r {
                    Ok(albums) => {
                        self.status = if albums.is_empty() {
                            "No albums yet: connect Navidrome in ECHO's Settings.".into()
                        } else {
                            String::new()
                        };
                        self.albums = albums;
                    }
                    Err(e) => self.failed(&e),
                }
            }
            Msg::AlbumSongs(req_id, id, r) | Msg::PlaylistSongs(req_id, id, r) => {
                if req_id != self.songs_gen {
                    return;
                }
                match r {
                    Ok(songs) => {
                        let play = self
                            .pending_play
                            .take()
                            .filter(|(pid, _, _)| *pid == id)
                            .map(|(_, kind, title)| (kind, id.clone(), title));
                        self.current_songs = songs;
                        if let Some((kind, pid, title)) = play {
                            let list = self.current_songs.clone();
                            self.play_context(list, 0, Some((kind, pid, title)));
                        }
                    }
                    Err(e) => {
                        self.pending_play = None;
                        self.failed(&e)
                    }
                }
            }
            Msg::Playlists(req_id, r) => {
                if req_id == self.playlists_gen {
                    match r {
                        Ok(p) => self.playlists = p,
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::Starred(req_id, r) => {
                if req_id == self.starred_gen {
                    match r {
                        Ok(s) => self.starred = s,
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::Recent(req_id, r) => {
                if req_id == self.recent_gen
                    && let Ok(s) = r
                {
                    self.recent = s;
                }
            }
            Msg::ArtistsList(req_id, r) => {
                if req_id == self.artists_gen {
                    match r {
                        Ok(a) => self.artists = a,
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::ArtistAlbums(req_id, r) => {
                if req_id == self.artists_gen {
                    match r {
                        Ok(a) => self.artist_albums = a,
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::Search(req_id, r) => {
                if req_id == self.search_gen {
                    match r {
                        Ok(s) => {
                            self.search_results = s;
                            self.search_ran = true;
                        }
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::StreamUrl(id, seq, r) => match r {
                Ok(url) => {
                    if seq == self.play_seq && self.now.as_ref().is_some_and(|n| n.id == id) {
                        self.on_stream_ready(seq, url);
                    }
                }
                Err(e) => {
                    if seq == self.play_seq {
                        self.loading = false;
                        self.failed(&e);
                    }
                }
            },
            Msg::Cover(id, r) => {
                self.cover_pending.remove(&id);
                if let Ok(bytes) = r
                    && let Ok(img) = image::load_from_memory(&bytes)
                {
                    let img = img.to_rgba8();
                    let (w, h) = (img.width() as usize, img.height() as usize);
                    let image = egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw());
                    let tex = self.ctx.load_texture(
                        format!("cover-{id}"),
                        image,
                        egui::TextureOptions::default(),
                    );
                    self.covers.insert(id, tex);
                    if self.covers.len() > 300
                        && let Some(old) = self.covers.keys().next().cloned()
                    {
                        self.covers.remove(&old);
                    }
                }
            }
            Msg::Lyrics(id, doc) => {
                if self.now.as_ref().is_some_and(|n| n.id == id) {
                    self.lyrics_loading = false;
                    self.lyrics_for = Some(id);
                    self.lyrics = doc;
                    self.last_lyric_line = None;
                }
            }
            Msg::QueueLoaded(r) => match r {
                Ok((saved, position_ms, updated_at)) => {
                    self.queue_base = updated_at;
                    if let Some(q) = &saved
                        && (q.now.is_some() || !q.context.is_empty() || !q.next_up.is_empty())
                    {
                        self.adopt_queue(q, position_ms, updated_at, true);
                    }
                }
                Err(e) => self.failed(&e),
            },
            Msg::QueueSaved(Ok(at)) => {
                self.queue_saving = false;
                if at >= 0 {
                    self.queue_base = at;
                }
            }
            Msg::QueueSaved(Err(e)) => {
                self.queue_saving = false;
                self.failed(&e);
            }
            Msg::QueueConflict(body) => {
                self.queue_saving = false;
                self.queue_base = body["updatedAt"].as_i64().unwrap_or(self.queue_base);
                self.queue_notice = "Your queue changed on another device.".into();
                if !self.playing {
                    if body["queue"].is_object() {
                        let q = QueueState::from_json(&body["queue"]);
                        let pos = body["positionMs"].as_u64().unwrap_or(0);
                        let at = body["updatedAt"].as_i64().unwrap_or(0);
                        self.adopt_queue(&q, pos, at, true);
                    }
                } else {
                    // The device that is playing keeps its queue (and wins on its next save).
                    self.mark_dirty();
                }
            }
            Msg::WantedList(req_id, r) => {
                if req_id == self.wanted_gen {
                    match r {
                        Ok(w) => self.wanted = w,
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Msg::Ignored => {}
            Msg::WantedAdded(r) => match r {
                Ok(w) => {
                    if !self.wanted.iter().any(|x| x.id == w.id) {
                        self.wanted.insert(0, w);
                    }
                    self.wanted_input.clear();
                    self.load_wanted();
                }
                Err(e) => self.failed(&e),
            },
        }
    }

    fn polls(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg);
        }
        while let Ok(ev) = self.play_rx.try_recv() {
            match ev {
                PlayEvent::Ended => self.next_track(true),
                PlayEvent::Failed(why) => {
                    self.playing = false;
                    self.loading = false;
                    self.status = format!("This song could not play: {why}");
                    self.update_mpris();
                }
            }
        }
        while let Ok(cmd) = self.mpris_rx.try_recv() {
            self.apply_mpris(cmd);
        }
        if self.playing || self.loading {
            if let Some(t) = self.play.position() {
                self.position_s = t.seconds() as f64;
            }
            if let Some(t) = self.play.duration() {
                let d = t.seconds() as f64;
                if d > 0.0 {
                    self.duration_s = d;
                }
            }
            if !self.seeking {
                self.seek_s = self.position_s;
            }
            self.check_scrobble_point();
        }
        self.maybe_save_queue();
    }

    // ---- screens ------------------------------------------------------------------------------

    fn signin_screen(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.heading("Sign in to ECHO");
                ui.add_space(8.0);
                ui.label(self.server_input.clone());
            });
            egui::Grid::new("signin")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Server");
                    ui.add(egui::TextEdit::singleline(&mut self.server_input).desired_width(320.0));
                    ui.end_row();
                    ui.label("Username");
                    ui.add(egui::TextEdit::singleline(&mut self.username).desired_width(320.0));
                    ui.end_row();
                    ui.label("Password");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.password)
                            .password(true)
                            .desired_width(320.0),
                    );
                    ui.end_row();
                    ui.label("Authenticator code");
                    ui.add(egui::TextEdit::singleline(&mut self.totp).desired_width(320.0));
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(120.0);
                let go = ui.button(if self.signing_in {
                    "Signing in…"
                } else {
                    "Sign in"
                });
                if go.clicked() {
                    self.try_sign_in();
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.try_sign_in();
                }
            });
            if !self.signin_msg.is_empty() {
                ui.label(self.signin_msg.clone());
            }
            ui.label("The code is only needed when two-factor is on for your account.");
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("ECHO");
            ui.separator();
            let nav = |ui: &mut egui::Ui, app: &mut App, label: &str, page: Page, cur: &Page| {
                let selected = std::mem::discriminant(&page) == std::mem::discriminant(cur);
                if ui.selectable_label(selected, label).clicked() {
                    app.page = page;
                    app.on_page_open();
                }
            };
            nav(ui, self, "Albums", Page::Albums, &self.page.clone());
            nav(ui, self, "Artists", Page::Artists, &self.page.clone());
            nav(ui, self, "Playlists", Page::Playlists, &self.page.clone());
            nav(ui, self, "Starred", Page::Starred, &self.page.clone());
            nav(ui, self, "Recent", Page::Recent, &self.page.clone());
            nav(ui, self, "Queue", Page::Queue, &self.page.clone());
            nav(ui, self, "Wanted", Page::Wanted, &self.page.clone());
            if self.now.is_some() {
                nav(ui, self, "Lyrics", Page::Lyrics, &self.page.clone());
            }
            ui.separator();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search songs, albums, artists")
                    .desired_width(220.0),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.do_search();
            }
            if ui.button("Search").clicked() {
                self.do_search();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Sign out").clicked() {
                    self.sign_out_click();
                }
            });
        });
        if !self.status.is_empty() || !self.queue_notice.is_empty() {
            ui.horizontal(|ui| {
                if !self.status.is_empty() {
                    ui.label(self.status.clone());
                }
                if !self.queue_notice.is_empty() {
                    ui.label(self.queue_notice.clone());
                    if ui.button("Dismiss").clicked() {
                        self.queue_notice.clear();
                        self.status.clear();
                    }
                }
            });
        }
    }

    fn on_page_open(&mut self) {
        match &self.page {
            Page::Playlists => self.load_playlists(),
            Page::Starred => self.load_starred(),
            Page::Artists => self.load_artists(),
            Page::Recent => self.load_recent(),
            Page::Wanted => self.load_wanted(),
            Page::Albums if self.albums.is_empty() => {
                self.load_albums();
            }
            _ => {}
        }
    }

    fn cover_thumb(&mut self, ui: &mut egui::Ui, cover_id: Option<&str>, size: f32) {
        let tex = self.cover(cover_id);
        match tex {
            Some(t) => {
                ui.add(
                    egui::Image::from_texture(egui::load::SizedTexture::new(
                        t.id(),
                        t.resolution_vec2(),
                    ))
                    .fit_to_exact_size(egui::vec2(size, size))
                    .maintain_aspect_ratio(true),
                );
            }
            None => {
                ui.add_space(size);
            }
        }
    }

    fn song_row(&mut self, ui: &mut egui::Ui, idx: usize, song: &Song) {
        let is_now = self.now.as_ref().is_some_and(|n| n.id == song.id);
        ui.horizontal(|ui| {
            let name = if song.track_no > 0 {
                format!("{}. {}", song.track_no, song.title)
            } else {
                song.title.clone()
            };
            let label = if is_now { format!("▶ {name}") } else { name };
            let resp = ui.selectable_label(is_now, &label);
            if resp.double_clicked() {
                self.play_this_list(idx);
            }
            ui.label(&song.artist);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(mmss_ms(song.duration_ms));
            });
        });
        // Right-click and small buttons stay usable without a context menu's borrow gymnastics.
        ui.horizontal(|ui| {
            if ui.small_button("Play").clicked() {
                self.play_this_list(idx);
            }
            if ui.small_button("Play next").clicked() {
                let s = song.clone();
                self.enqueue(s, true);
            }
            if ui.small_button("Add to queue").clicked() {
                let s = song.clone();
                self.enqueue(s, false);
            }
            let star_label = if song.starred { "Unstar" } else { "Star" };
            if ui.small_button(star_label).clicked() {
                let on = !song.starred;
                self.set_starred_local(&song.id, on);
                self.set_starred("song", song.id.clone(), on);
            }
            ui.label(&song.album);
        });
    }

    fn set_starred_local(&mut self, id: &str, on: bool) {
        for s in &mut self.current_songs {
            if s.id == id {
                s.starred = on;
            }
        }
        for s in &mut self.search_results.songs {
            if s.id == id {
                s.starred = on;
            }
        }
        for s in &mut self.starred.songs {
            if s.id == id {
                s.starred = on;
            }
        }
        for s in &mut self.recent {
            if s.id == id {
                s.starred = on;
            }
        }
        if self.now.as_ref().is_some_and(|n| n.id == id) {
            self.now.as_mut().unwrap().starred = on;
        }
    }

    fn play_this_list(&mut self, idx: usize) {
        let songs = self.current_songs.clone();
        let ctx = match &self.page {
            Page::Album(id, name) => Some(("album".to_string(), id.clone(), name.clone())),
            Page::Playlist(id, name) => Some(("playlist".to_string(), id.clone(), name.clone())),
            _ => None,
        };
        self.play_context(songs, idx, ctx);
    }

    fn play_song_list(
        &mut self,
        songs: Vec<Song>,
        idx: usize,
        ctx: Option<(String, String, String)>,
    ) {
        self.play_context(songs, idx, ctx);
    }

    fn album_row(&mut self, ui: &mut egui::Ui, album: &Album) {
        ui.horizontal(|ui| {
            self.cover_thumb(ui, album.cover_art.as_deref(), 48.0);
            ui.vertical(|ui| {
                if ui.button(&album.name).clicked() {
                    let (id, name) = (album.id.clone(), album.name.clone());
                    self.open_album(id, name);
                }
                ui.label(format!("{} · {} songs", album.artist, album.song_count));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let star = if album.starred { "★" } else { "Star" };
                if ui.button(star).clicked() {
                    let on = !album.starred;
                    for a in &mut self.albums {
                        if a.id == album.id {
                            a.starred = on;
                        }
                    }
                    self.set_starred("album", album.id.clone(), on);
                }
                if ui.button("Play").clicked() {
                    let (id, name) = (album.id.clone(), album.name.clone());
                    self.pending_play = Some((id.clone(), "album".to_string(), name.clone()));
                    self.open_album(id, name);
                }
            });
        });
        ui.separator();
    }

    fn albums_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Albums");
            ui.add(
                egui::TextEdit::singleline(&mut self.album_filter)
                    .hint_text("Filter…")
                    .desired_width(240.0),
            );
        });
        let filter = self.album_filter.to_lowercase();
        let albums: Vec<Album> = self
            .albums
            .iter()
            .filter(|a| {
                filter.is_empty()
                    || a.name.to_lowercase().contains(&filter)
                    || a.artist.to_lowercase().contains(&filter)
            })
            .cloned()
            .collect();
        let mut open: Option<(String, String)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for album in &albums {
                ui.horizontal(|ui| {
                    self.cover_thumb(ui, album.cover_art.as_deref(), 48.0);
                    ui.vertical(|ui| {
                        if ui.button(&album.name).clicked() {
                            open = Some((album.id.clone(), album.name.clone()));
                        }
                        ui.label(format!("{} · {} songs", album.artist, album.song_count));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if album.starred { "★" } else { "Star" })
                            .clicked()
                        {
                            let on = !album.starred;
                            for a in &mut self.albums {
                                if a.id == album.id {
                                    a.starred = on;
                                }
                            }
                            self.set_starred("album", album.id.clone(), on);
                        }
                    });
                });
                ui.separator();
            }
        });
        if let Some((id, name)) = open {
            self.open_album(id, name);
        }
    }

    fn track_list_page(
        &mut self,
        ui: &mut egui::Ui,
        title: String,
        subtitle: String,
        cover_id: Option<String>,
    ) {
        ui.horizontal(|ui| {
            if ui.button("← Back").clicked() {
                self.page = Page::Albums;
            }
            self.cover_thumb(ui, cover_id.as_deref(), 72.0);
            ui.vertical(|ui| {
                ui.heading(&title);
                ui.label(&subtitle);
                if ui.button("Play").clicked() && !self.current_songs.is_empty() {
                    self.play_this_list(0);
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let songs = self.current_songs.clone();
            for (i, s) in songs.iter().enumerate() {
                self.song_row(ui, i, s);
                ui.separator();
            }
            if songs.is_empty() {
                ui.label("Loading…");
            }
        });
    }

    fn playlists_page(&mut self, ui: &mut egui::Ui) {
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in &self.playlists.clone() {
                ui.horizontal(|ui| {
                    self.cover_thumb(ui, p.cover_art.as_deref(), 48.0);
                    ui.vertical(|ui| {
                        if ui.button(&p.name).clicked() {
                            open = Some((p.id.clone(), p.name.clone()));
                        }
                        ui.label(format!("{} · {} songs", p.owner, p.song_count));
                    });
                });
                ui.separator();
            }
        });
        if let Some((id, name)) = open {
            self.open_playlist(id, name);
        }
    }

    fn artists_page(&mut self, ui: &mut egui::Ui) {
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for a in &self.artists.clone() {
                ui.horizontal(|ui| {
                    if ui.button(&a.name).clicked() {
                        open = Some((a.id.clone(), a.name.clone()));
                    }
                    if a.album_count > 0 {
                        ui.label(format!("{} albums", a.album_count));
                    }
                });
                ui.separator();
            }
            if self.artists.is_empty() {
                ui.label("Loading…");
            }
        });
        if let Some((id, name)) = open {
            self.open_artist(id, name);
        }
    }

    fn artist_page(&mut self, ui: &mut egui::Ui, name: String) {
        ui.horizontal(|ui| {
            if ui.button("← Back").clicked() {
                self.page = Page::Artists;
            }
            ui.heading(&name);
        });
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for album in self.artist_albums.clone() {
                ui.horizontal(|ui| {
                    self.cover_thumb(ui, album.cover_art.as_deref(), 48.0);
                    if ui.button(&album.name).clicked() {
                        open = Some((album.id.clone(), album.name.clone()));
                    }
                    ui.label(format!("{} songs", album.song_count));
                });
                ui.separator();
            }
            if self.artist_albums.is_empty() {
                ui.label("Loading…");
            }
        });
        if let Some((id, name)) = open {
            self.open_album(id, name);
        }
    }

    fn starred_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Songs");
            let songs = self.starred.songs.clone();
            for (i, s) in songs.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("Play").clicked() {
                        self.play_song_list(
                            songs.clone(),
                            i,
                            Some(("starred".into(), String::new(), "Starred".into())),
                        );
                    }
                    ui.label(&s.title);
                    ui.label(format!("{} — {}", s.artist, s.album));
                });
            }
            ui.heading("Albums");
            let albums = self.starred.albums.clone();
            for a in &albums {
                self.album_row(ui, a);
            }
            ui.heading("Artists");
            for a in self.starred.artists.clone() {
                if ui.button(&a.name).clicked() {
                    let (id, n) = (a.id.clone(), a.name.clone());
                    self.open_artist(id, n);
                }
            }
            if songs.is_empty() && albums.is_empty() {
                ui.label("Nothing starred yet.");
            }
        });
    }

    fn search_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading(format!("Results for “{}”", self.search_query));
            if !self.search_ran {
                ui.label("Run a search from the box above.");
                return;
            }
            let r = self.search_results.clone();
            if !r.songs.is_empty() {
                ui.heading("Songs");
                for (i, s) in r.songs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Play").clicked() {
                            self.play_song_list(
                                r.songs.clone(),
                                i,
                                Some(("search".into(), String::new(), self.search_query.clone())),
                            );
                        }
                        if ui.small_button("Play next").clicked() {
                            self.enqueue(s.clone(), true);
                        }
                        ui.label(&s.title);
                        ui.label(format!("{} — {}", s.artist, s.album));
                    });
                }
            }
            if !r.albums.is_empty() {
                ui.heading("Albums");
                for a in &r.albums {
                    self.album_row(ui, a);
                }
            }
            if !r.artists.is_empty() {
                ui.heading("Artists");
                for a in &r.artists {
                    if ui.button(&a.name).clicked() {
                        let (id, n) = (a.id.clone(), a.name.clone());
                        self.open_artist(id, n);
                    }
                }
            }
            if r.songs.is_empty() && r.albums.is_empty() && r.artists.is_empty() {
                ui.label("Nothing found.");
            }
        });
    }

    fn recent_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Recently played");
            let songs = self.recent.clone();
            for (i, s) in songs.iter().enumerate() {
                ui.horizontal(|ui| {
                    self.cover_thumb(ui, s.cover_art.as_deref(), 40.0);
                    if ui.small_button("Play").clicked() {
                        self.play_song_list(songs.clone(), i, None);
                    }
                    ui.vertical(|ui| {
                        ui.label(&s.title);
                        ui.label(format!("{} — {}", s.artist, s.album));
                    });
                });
                ui.separator();
            }
            if songs.is_empty() {
                ui.label("Nothing played yet: ECHO remembers a play past its scrobble point.");
            }
        });
    }

    fn queue_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Queue");
            if !self.queue_notice.is_empty() {
                ui.label(self.queue_notice.clone());
            }
            ui.label(
                "The queue follows you between devices; a device that is playing keeps its own.",
            );
            match &self.now {
                Some(n) => {
                    ui.label(format!("Now: {} — {}", n.title, n.artist));
                }
                None => {
                    ui.label("Nothing playing.");
                    return;
                }
            }
            ui.separator();
            let mut ahead: Vec<Song> = Vec::new();
            ahead.extend(self.next_up.iter().cloned());
            ahead.extend(self.context_rest.iter().cloned());
            let n_next = self.next_up.len();
            for (i, s) in ahead.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(if i < n_next {
                        "Play next: "
                    } else {
                        "Up next: "
                    });
                    if ui.selectable_label(false, &s.title).clicked() {
                        self.jump_ahead(i);
                    }
                    ui.label(&s.artist);
                    if ui.small_button("Remove").clicked() {
                        self.remove_ahead(i);
                    }
                });
            }
            if !self.history.is_empty() {
                ui.separator();
                ui.label("Played");
                for s in self.history.iter().rev().take(20) {
                    ui.label(format!("{} — {}", s.title, s.artist));
                }
            }
        });
    }

    fn lyrics_page(&mut self, ui: &mut egui::Ui) {
        let Some(now) = self.now.clone() else {
            ui.label("Play a song to see its lyrics.");
            return;
        };
        if self.lyrics_loading && self.lyrics_for.as_deref() != Some(now.id.as_str()) {
            ui.label("Looking for lyrics…");
            return;
        }
        let Some(doc) = self.lyrics.clone() else {
            ui.label(format!(
                "No lyrics found for {} — {}.",
                now.title, now.artist
            ));
            return;
        };
        let pos_ms = ((self.position_s * 1000.0) as i64 + doc.offset_ms + self.lyric_user_offset_ms)
            .max(0) as u64;
        let mut current: Option<usize> = None;
        for (i, l) in doc.lines.iter().enumerate() {
            if l.start_ms <= pos_ms {
                current = Some(i);
            } else {
                break;
            }
        }
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} — {} · {} · {}",
                now.title,
                now.artist,
                source_label(&doc.source),
                doc.attribution
            ));
            if doc.sync != "none" {
                if ui.small_button("Lyrics earlier −50 ms").clicked() {
                    self.nudge_lyrics(-50);
                }
                if ui.small_button("Lyrics later +50 ms").clicked() {
                    self.nudge_lyrics(50);
                }
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("lyrics")
            .show(ui, |ui| {
                for (i, line) in doc.lines.iter().enumerate() {
                    let is_current = current == Some(i);
                    let resp = if is_current && !line.words.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for w in &line.words {
                                let color = if pos_ms >= w.start_ms && pos_ms < w.end_ms {
                                    egui::Color32::WHITE
                                } else if pos_ms >= w.end_ms {
                                    ui.visuals().weak_text_color()
                                } else {
                                    ui.visuals().text_color()
                                };
                                let mut job = egui::text::LayoutJob::default();
                                job.append(
                                    &w.text,
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::proportional(20.0),
                                        color,
                                        ..Default::default()
                                    },
                                );
                                job.append(" ", 0.0, egui::text::TextFormat::default());
                                ui.label(job);
                            }
                        })
                        .response
                    } else {
                        let text = egui::RichText::new(&line.text)
                            .size(if is_current { 22.0 } else { 18.0 })
                            .color(if is_current {
                                egui::Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            });
                        ui.label(text)
                    };
                    if is_current && self.last_lyric_line != current {
                        self.last_lyric_line = current;
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                }
            });
        if doc.sync == "none" {
            ui.label("Untimed lyrics: shown as a sheet.");
        }
    }

    fn nudge_lyrics(&mut self, delta_ms: i64) {
        let Some(song) = self.now.clone() else { return };
        self.lyric_user_offset_ms = (self.lyric_user_offset_ms + delta_ms).clamp(-10_000, 10_000);
        let total =
            self.lyrics.as_ref().map(|d| d.offset_ms).unwrap_or(0) + self.lyric_user_offset_ms;
        self.status = if total == 0 {
            "Lyrics on time".into()
        } else {
            format!("Lyrics {total:+} ms")
        };
        let Some(token) = self.token.clone() else {
            return;
        };
        let api = self.api.clone();
        let offset = total;
        std::thread::spawn(move || api.set_lyric_offset(&token, &song, offset));
    }

    fn wanted_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.wanted_input)
                    .hint_text("Something missing from Navidrome…")
                    .desired_width(360.0),
            );
            if ui.button("Add to Wanted").clicked() {
                let text = self.wanted_input.trim().to_string();
                if !text.is_empty()
                    && let Some(token) = self.token.clone()
                {
                    let api = self.api.clone();
                    self.run_bg(move || Msg::WantedAdded(api.add_wanted(&token, &text)));
                }
            }
        });
        ui.label("One list for everyone on the server. ECHO marks what the library gets.");
        ui.separator();
        let mut remove: Option<i64> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for w in &self.wanted.clone() {
                ui.horizontal(|ui| {
                    ui.label(&w.text);
                    ui.label(format!("({})", w.status));
                    ui.label(&w.by);
                    if ui.small_button("Remove").clicked() {
                        remove = Some(w.id);
                    }
                });
            }
            if self.wanted.is_empty() {
                ui.label("Nothing wanted.");
            }
        });
        if let Some(id) = remove {
            if let Some(token) = self.token.clone() {
                let api = self.api.clone();
                self.run_bg(move || {
                    let _ = api.remove_wanted(&token, id);
                    Msg::Ignored
                });
            }
            self.wanted.retain(|w| w.id != id);
        }
    }

    fn player_bar(&mut self, ui: &mut egui::Ui) {
        let Some(now) = self.now.clone() else { return };
        ui.horizontal(|ui| {
            self.cover_thumb(ui, now.cover_art.as_deref(), 48.0);
            ui.vertical(|ui| {
                if ui.selectable_label(false, &now.title).clicked() {
                    self.page = Page::Lyrics;
                }
                ui.label(format!("{} — {}", now.artist, now.album));
            });
        });
        ui.horizontal(|ui| {
            if ui.button("Prev").clicked() {
                self.prev_track();
            }
            let play_label = if self.loading {
                "…"
            } else if self.playing {
                "Pause"
            } else {
                "Play"
            };
            if ui.button(play_label).clicked() {
                self.toggle_play();
            }
            if ui.button("Next").clicked() {
                self.next_track(false);
            }
            let dur = if self.duration_s > 0.0 {
                self.duration_s
            } else {
                now.seconds() as f64
            };
            ui.label(mmss(self.position_s));
            let resp =
                ui.add(egui::Slider::new(&mut self.seek_s, 0.0..=dur.max(1.0)).show_value(false));
            if resp.drag_started() {
                self.seeking = true;
            }
            if resp.drag_stopped() {
                self.seeking = false;
                let to = self.seek_s;
                self.seek_to(to);
            }
            ui.label(mmss(dur));
            ui.label("Volume");
            let mut vol = self.volume as f32;
            if ui
                .add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false))
                .changed()
            {
                self.set_volume(vol as f64);
            }
        });
        ui.horizontal(|ui| {
            let star = if now.starred { "★ Starred" } else { "Star" };
            if ui.selectable_label(now.starred, star).clicked() {
                let on = !now.starred;
                self.set_starred_local(&now.id, on);
                self.set_starred("song", now.id.clone(), on);
            }
            let rep = match self.repeat {
                Repeat::Off => "Repeat off",
                Repeat::All => "Repeat all",
                Repeat::One => "Repeat one",
            };
            if ui
                .selectable_label(self.repeat != Repeat::Off, rep)
                .clicked()
            {
                let next = match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                self.set_repeat(next);
                self.mark_dirty();
            }
            if ui.selectable_label(self.shuffle, "Shuffle").clicked() {
                let on = !self.shuffle;
                self.set_shuffle(on);
            }
            if ui.button("Queue").clicked() {
                self.page = Page::Queue;
            }
            if ui.button("Lyrics").clicked() {
                self.page = Page::Lyrics;
            }
        });
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        match self.page.clone() {
            Page::Albums => self.albums_page(ui),
            Page::Album(id, name) => {
                let cover = self
                    .current_songs
                    .first()
                    .and_then(|s| s.cover_art.clone())
                    .or_else(|| {
                        self.albums
                            .iter()
                            .find(|a| a.id == id)
                            .and_then(|a| a.cover_art.clone())
                    });
                let sub = self
                    .albums
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| format!("{} · {} songs", a.artist, a.song_count))
                    .unwrap_or_default();
                self.track_list_page(ui, name, sub, cover);
            }
            Page::Playlists => self.playlists_page(ui),
            Page::Playlist(id, name) => {
                let sub = self
                    .playlists
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| format!("{} · {} songs", p.owner, p.song_count))
                    .unwrap_or_default();
                self.track_list_page(ui, name, sub, None);
            }
            Page::Artists => self.artists_page(ui),
            Page::Artist(_, name) => self.artist_page(ui, name),
            Page::Starred => self.starred_page(ui),
            Page::Search => self.search_page(ui),
            Page::Recent => self.recent_page(ui),
            Page::Queue => self.queue_page(ui),
            Page::Lyrics => self.lyrics_page(ui),
            Page::Wanted => self.wanted_page(ui),
        }
    }
}

fn source_label(source: &str) -> String {
    match source {
        "navidrome" => "Lyrics in your files".into(),
        "spicy" => "Spicy Lyrics".into(),
        "netease" => "NetEase".into(),
        "lrclib" => "LRCLIB".into(),
        "navidrome-plain" => "Plain lyrics".into(),
        other => other.to_string(),
    }
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "this computer".into())
}

fn shuffle_vec<T>(v: &mut [T]) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    for i in (1..v.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let j = (seed % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ctx = ui.ctx().clone();
        self.polls();
        if self.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        if !self.signed_in() {
            self.signin_screen(ui);
            return;
        }
        egui::Panel::top("top").show(ui, |ui| {
            self.top_bar(ui);
        });
        let has_now = self.now.is_some();
        if has_now {
            egui::Panel::bottom("player")
                .show_separator_line(true)
                .show(ui, |ui| {
                    self.player_bar(ui);
                });
        }
        egui::CentralPanel::default().show(ui, |ui| {
            self.central(ui);
        });
    }
}

fn main() -> eframe::Result<()> {
    gst::init().expect("GStreamer could not start");
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1040.0, 720.0])
        .with_min_inner_size([760.0, 520.0]);
    if let Ok(img) = image::load_from_memory(include_bytes!("../echo-egui.png")) {
        let img = img.to_rgba8();
        let (w, h) = (img.width(), img.height());
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba: img.into_raw(),
            width: w,
            height: h,
        }));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
