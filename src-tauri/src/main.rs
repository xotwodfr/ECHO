//! Tauri backend for ECHO. The React frontend is served by Tauri and talks to
//! the ECHO Node.js server over HTTP. This Rust side adds native window
//! management and IPC commands for features a browser can't provide.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{Builder, State, command};

#[derive(Default)]
pub struct AppState {
  pub volume: Mutex<f64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueState {
  pub provider: String,
  pub now: Option<serde_json::Value>,
  pub next_up: Vec<serde_json::Value>,
  pub context: Vec<serde_json::Value>,
  pub history: Vec<serde_json::Value>,
}

#[command]
fn save_queue(_state: State<'_, AppState>, _queue: QueueState) -> Result<String, String> {
  Ok("saved".into())
}

#[command]
fn load_queue(_state: State<'_, AppState>) -> Result<Option<QueueState>, String> {
  Ok(None)
}

#[command]
fn scrobble(_song_id: String, _submission: bool) -> Result<(), String> {
  Ok(())
}

#[command]
fn record_play(_song_id: String, _context: Option<String>) -> Result<(), String> {
  Ok(())
}

#[command]
fn set_volume(_volume: f64) -> Result<(), String> {
  Ok(())
}

#[command]
fn get_volume() -> Result<f64, String> {
  Ok(1.0)
}

#[command]
fn show_notification(_title: String, _body: Option<String>) -> Result<(), String> {
  Ok(())
}

fn main() {
  Builder::default()
    .manage(AppState::default())
    .invoke_handler(tauri::generate_handler![
      save_queue,
      load_queue,
      scrobble,
      record_play,
      set_volume,
      get_volume,
      show_notification,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
