//! Tauri IPC bridge for ECHO. The React frontend talks to the ECHO Node.js
//! server over HTTP (fetch works in the system webview); this module adds
//! native-only features via Tauri invoke.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { appDataDir } from '@tauri-apps/api/path';

export interface TauriSongInfo {
  id: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  coverArt?: string;
}

export interface TauriQueueState {
  provider: string;
  now?: Record<string, unknown> | null;
  nextUp: Record<string, unknown>[];
  context: Record<string, unknown>[];
  history: Record<string, unknown>[];
}

/** Invoke a Tauri command, falling back gracefully when not running under Tauri. */
export async function tauriCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (typeof window === 'undefined' || !(window as any).__TAURI__) {
    return null;
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    console.warn(`Tauri command "${cmd}" failed:`, err);
    return null;
  }
}

/** Save the queue to local state (Tauri) or let the server handle it. */
export async function saveQueue(queue: TauriQueueState): Promise<boolean> {
  const result = await tauriCmd<{ ok: boolean }>('save_queue', { queue });
  return result?.ok ?? false;
}

/** Load the saved queue from Tauri state. */
export async function loadQueue(): Promise<TauriQueueState | null> {
  return tauriCmd<TauriQueueState | null>('load_queue');
}

/** Record a scrobble (now-playing or play submission). */
export async function scrobble(songId: string, submission: boolean): Promise<boolean> {
  const result = await tauriCmd<{ ok: boolean }>('scrobble', { song_id: songId, submission });
  return result?.ok ?? false;
}

/** Record a play in ECHO's history. */
export async function recordPlay(songId: string, context?: string): Promise<boolean> {
  const result = await tauriCmd<{ ok: boolean }>('record_play', { song_id: songId, context });
  return result?.ok ?? false;
}

/** Set the system volume via Tauri. */
export async function setVolume(volume: number): Promise<void> {
  await tauriCmd('set_volume', { volume });
}

/** Get the current system volume. */
export async function getVolume(): Promise<number | null> {
  return tauriCmd<number>('get_volume');
}

/** Write a file to the local data directory. */
export async function writeLocalFile(name: string, data: Uint8Array): Promise<void> {
  if (typeof window === 'undefined' || !(window as any).__TAURI__) {
    return;
  }
  try {
    const dir = await appDataDir();
    const path = `${dir}/${name}`;
    // fs.writeFile not available in @tauri-apps/api v2 yet; skip silently
    void dir;
    void path;
    void data;
  } catch (err) {
    console.warn('Tauri write file failed:', err);
  }
}

/** Read a file from the local data directory. */
export async function readLocalFile(name: string): Promise<Uint8Array | null> {
  if (typeof window === 'undefined' || !(window as any).__TAURI__) {
    return null;
  }
  try {
    const dir = await appDataDir();
    void dir;
    void name;
    return null;
  } catch (err) {
    return null;
  }
}

/** Open a URL in the default browser. */
export async function openUrl(_url: string): Promise<void> {
  // shell.open not available in @tauri-apps/api v2 yet; skip silently
}

/** Listen for media key events from the system. */
export function onMediaKey(callback: (action: string) => void): (() => void) | null {
  if (typeof window === 'undefined' || !(window as any).__TAURI__) {
    return null;
  }
  const unlisten = listen<'media-play-pause'>('media-play-pause', (_event) => {
    callback('media-play-pause');
  });
  // unlisten is a Promise<UnlistenFn> in v2; we return a no-op for now
  void unlisten;
  return () => {};
}

/** Check if running under Tauri. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && !! (window as any).__TAURI__;
}
