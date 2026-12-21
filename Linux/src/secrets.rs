//! Where this client's own state lives off the server: the device token in the Secret Service
//! (GNOME Keyring, KWallet, via libsecret, the same store the GTK client used), and the chosen
//! server address in a small config file. Without a Secret Service the token lives as long as
//! the window.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const APP_ID: &str = "com.folk3s.echo";
/// The owner's server (as the other native clients'); ECHO_URL and the sign-in screen override it.
pub const DEFAULT_SERVER: &str = "https://echo.folk3s.com";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Config {
    server: Option<String>,
}

pub fn config_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME")
        && !x.is_empty()
    {
        return PathBuf::from(x).join("echo");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("echo")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// The saved server, else ECHO_URL, else the default.
pub fn initial_server() -> String {
    if let Ok(raw) = std::fs::read_to_string(config_path())
        && let Ok(cfg) = serde_json::from_str::<Config>(&raw)
        && let Some(s) = cfg.server.filter(|s| !s.trim().is_empty())
    {
        return s.trim_end_matches('/').to_string();
    }
    std::env::var("ECHO_URL").unwrap_or_else(|_| DEFAULT_SERVER.into())
}

pub fn save_server(server: &str) {
    let dir = config_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let cfg = Config {
        server: Some(server.to_string()),
    };
    if let Ok(raw) = serde_json::to_string(&cfg) {
        let _ = std::fs::write(config_path(), raw);
    }
}

fn schema() -> libsecret::Schema {
    libsecret::Schema::new(
        APP_ID,
        libsecret::SchemaFlags::NONE,
        HashMap::from([("server", libsecret::SchemaAttributeType::String)]),
    )
}

pub fn saved_token(server: &str) -> Option<String> {
    let attrs = HashMap::from([("server", server)]);
    libsecret::password_lookup_sync(Some(&schema()), attrs, gio::Cancellable::NONE)
        .ok()
        .flatten()
        .map(|s| s.to_string())
}

pub fn save_token(server: &str, token: &str) {
    let attrs = HashMap::from([("server", server)]);
    if let Err(e) = libsecret::password_store_sync(
        Some(&schema()),
        attrs,
        Some(libsecret::COLLECTION_DEFAULT),
        "ECHO device token",
        token,
        gio::Cancellable::NONE,
    ) {
        eprintln!("echo: the token is not kept between runs: {e}");
    }
}

pub fn forget_token(server: &str) {
    let attrs = HashMap::from([("server", server)]);
    let _ = libsecret::password_clear_sync(Some(&schema()), attrs, gio::Cancellable::NONE);
}

/// Store off the caller's thread: with no Secret Service provider the sync call can block
/// until D-Bus activation times out, which must never freeze the window.
pub fn save_token_async(server: String, token: String) {
    std::thread::spawn(move || save_token(&server, &token));
}

/// Clear off the caller's thread, for the same reason as save_token_async.
pub fn forget_token_async(server: String) {
    std::thread::spawn(move || forget_token(&server));
}
