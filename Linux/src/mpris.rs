//! The MPRIS player interface (org.mpris.MediaPlayer2.echo): the desktop's media keys and
//! player controls drive the same playback the window does. The window owns the player; this
//! side only carries commands in and a snapshot out. A poller compares the snapshot and emits
//! PropertiesChanged for the properties a shell watches (status, metadata, loop, shuffle, volume).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Debug)]
pub enum Cmd {
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    /// Relative seek, microseconds.
    Seek(i64),
    /// Absolute position, microseconds.
    SetPosition(i64),
    SetLoop(String),
    SetShuffle(bool),
    SetVolume(f64),
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub status: String, // Playing | Paused | Stopped
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_id: String,
    pub length_us: i64,
    /// Where the position is, and when that reading was taken: a shell extrapolates from it
    /// while Playing, so the window refreshes it whenever it touches the position itself.
    pub position_us: i64,
    pub position_at: Option<Instant>,
    pub loop_status: String, // None | Playlist | Track
    pub shuffle: bool,
    pub volume: f64,
}

impl Snapshot {
    pub fn position_now(&self) -> i64 {
        if self.status == "Playing"
            && let Some(at) = self.position_at
        {
            let pos = self.position_us + at.elapsed().as_micros() as i64;
            return if self.length_us > 0 {
                pos.min(self.length_us)
            } else {
                pos
            };
        }
        self.position_us
    }

    fn signature(&self) -> (String, String, String, String, bool, i64) {
        (
            self.status.clone(),
            self.track_id.clone(),
            self.title.clone(),
            self.loop_status.clone(),
            self.shuffle,
            (self.volume * 100.0) as i64,
        )
    }
}

pub type Shared = Arc<Mutex<Snapshot>>;

pub fn shared() -> Shared {
    Arc::new(Mutex::new(Snapshot {
        status: "Stopped".into(),
        loop_status: "None".into(),
        volume: 1.0,
        ..Default::default()
    }))
}

type ConnSlot = Arc<Mutex<Option<zbus::Connection>>>;

/// Run the MPRIS server on its own thread; commands go out on `tx`. Losing D-Bus (no session
/// bus, a headless test) just means no media keys, never a dead app.
pub fn start(state: Shared, tx: std::sync::mpsc::Sender<Cmd>, ctx: eframe::egui::Context) {
    let slot: ConnSlot = Arc::new(Mutex::new(None));
    let thread_slot = slot.clone();
    let thread_state = state.clone();
    std::thread::spawn(move || {
        let _ = zbus::block_on(async move {
            let conn = zbus::Connection::session().await?;
            conn.request_name("org.mpris.MediaPlayer2.echo").await?;
            let server = conn.object_server();
            server
                .at(
                    "/org/mpris/MediaPlayer2",
                    PlayerIface {
                        state: thread_state,
                        tx,
                        ctx,
                    },
                )
                .await?;
            server.at("/org/mpris/MediaPlayer2", RootIface).await?;
            *thread_slot.lock().unwrap() = Some(conn);
            std::future::pending::<()>().await;
            Ok::<(), zbus::Error>(())
        });
    });
    let poll_state = state;
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(400));
            poll(&poll_state, &slot);
        }
    });
}

fn poll(state: &Shared, slot: &ConnSlot) {
    type PollSig = (String, String, String, String, bool, i64);
    static LAST: std::sync::Mutex<Option<PollSig>> = std::sync::Mutex::new(None);
    let (sig, changed) = {
        let snap = state.lock().unwrap().clone();
        let mut last = LAST.lock().unwrap();
        let changed = last.as_ref() != Some(&snap.signature());
        *last = Some(snap.signature());
        (snap, changed)
    };
    if !changed {
        return;
    }
    let Some(conn) = slot.lock().unwrap().clone() else {
        return;
    };
    let mut map: HashMap<&str, zbus::Variant> = HashMap::new();
    map.insert(
        "PlaybackStatus",
        zbus::Variant::new(sig.status.clone()) as zbus::Variant<'static>,
    );
    map.insert("LoopStatus", zbus::Variant::new(sig.loop_status.clone()));
    map.insert("Shuffle", zbus::Variant::new(sig.shuffle));
    map.insert("Volume", zbus::Variant::new(sig.volume));
    map.insert("Metadata", zbus::Variant::new(metadata_of(&sig)));
    let _ = zbus::block_on(conn.emit_signal(
        None::<&str>,
        "/org/mpris/MediaPlayer2",
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        &("org.mpris.MediaPlayer2.Player", map, Vec::<String>::new()),
    ));
}

fn track_path(id: &str) -> String {
    let clean: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("/org/mpris/MediaPlayer2/Track/{clean}")
}

fn metadata_of(s: &Snapshot) -> HashMap<String, zbus::Variant<'static>> {
    let mut m: HashMap<String, zbus::Variant<'static>> = HashMap::new();
    if s.track_id.is_empty() {
        return m;
    }
    if let Ok(path) = zbus::OwnedObjectPath::try_from(track_path(&s.track_id)) {
        m.insert("mpris:trackid".into(), zbus::Variant::new(path));
    }
    if s.length_us > 0 {
        m.insert("mpris:length".into(), zbus::Variant::new(s.length_us));
    }
    m.insert("xesam:title".into(), zbus::Variant::new(s.title.clone()));
    m.insert(
        "xesam:artist".into(),
        zbus::Variant::new(vec![s.artist.clone()]),
    );
    m.insert("xesam:album".into(), zbus::Variant::new(s.album.clone()));
    m
}

struct RootIface;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl RootIface {
    fn raise(&self) {}
    fn quit(&self) {}

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_set_fullscreen(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn fullscreen(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> String {
        "ECHO".into()
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> String {
        "echo-egui".into()
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct PlayerIface {
    state: Shared,
    tx: std::sync::mpsc::Sender<Cmd>,
    ctx: eframe::egui::Context,
}

impl PlayerIface {
    fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
        // The window polls this channel once per frame; wake it so the command lands now,
        // not on the next mouse move (the same reason the API workers request repaints).
        self.ctx.request_repaint();
    }

    fn snap(&self) -> Snapshot {
        self.state.lock().unwrap().clone()
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerIface {
    fn play_pause(&self) {
        self.send(Cmd::PlayPause);
    }

    fn play(&self) {
        self.send(Cmd::Play);
    }

    fn pause(&self) {
        self.send(Cmd::Pause);
    }

    fn stop(&self) {
        self.send(Cmd::Stop);
    }

    fn next(&self) {
        self.send(Cmd::Next);
    }

    fn previous(&self) {
        self.send(Cmd::Previous);
    }

    fn seek(&self, offset: i64) {
        self.send(Cmd::Seek(offset));
    }

    fn set_position(&self, _track_id: zbus::ObjectPath<'_>, position: i64) {
        self.send(Cmd::SetPosition(position));
    }

    fn open_uri(&self, _uri: String) {}

    #[zbus(property)]
    fn playback_status(&self) -> String {
        self.snap().status
    }

    #[zbus(property)]
    fn loop_status(&self) -> String {
        let s = self.snap().loop_status;
        if s.is_empty() { "None".into() } else { s }
    }

    #[zbus(property)]
    fn set_loop_status(&self, value: String) {
        self.state.lock().unwrap().loop_status = value.clone();
        self.send(Cmd::SetLoop(value));
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.snap().shuffle
    }

    #[zbus(property)]
    fn set_shuffle(&self, value: bool) {
        self.state.lock().unwrap().shuffle = value;
        self.send(Cmd::SetShuffle(value));
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, zbus::Variant<'static>> {
        let snap = self.snap();
        metadata_of(&snap)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.snap().volume
    }

    #[zbus(property)]
    fn set_volume(&self, value: f64) {
        self.state.lock().unwrap().volume = value;
        self.send(Cmd::SetVolume(value));
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        self.snap().position_now()
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        !self.snap().track_id.is_empty()
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        !self.snap().track_id.is_empty()
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        !self.snap().track_id.is_empty()
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        !self.snap().track_id.is_empty()
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        !self.snap().track_id.is_empty()
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}
