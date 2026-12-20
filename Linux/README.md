# ECHO for Linux

A native egui client for an ECHO server: Rust, egui (eframe, glow), GStreamer for audio and
libsecret for the device token. Server: `https://echo.folk3s.com` by default, the saved address
or `ECHO_URL` otherwise (the sign-in screen edits it too).

## What it does

- **Sign in** with username, password and, with two-factor on, the authenticator code, in one
  request (`POST /api/v1/auth/device`). The device token is kept in the Secret Service (GNOME
  Keyring, KWallet). Without one it lives as long as the window. **Sign out** ends this device's
  session on the server too. A token the server refuses (revoked, idle 60 days) brings the
  sign-in back.
- **Browse**: albums A–Z with covers and a filter, artists and their albums, playlists,
  starred songs/albums/artists, recently played, and search (songs, albums, artists).
  Star/unstar a song or album from its row.
- **Play**: a song from a signed stream URL (`/navidrome/stream-url/:id`, 6 h, this song only),
  as the file is (GStreamer plays every format). Play an album, playlist, starred list, search
  result or recent song and the rest follows. Prev/next, seek, volume, shuffle and repeat
  (off/all/one), **Play next** and **Add to queue** from a song row, and a Queue page that
  shows what is next and what has played.
- **The queue follows you** (`/me/queue`): changes save a moment later and every 15 s while
  playing, restored on the next sign-in (paused, where you left off). Another device's newer
  queue is offered instead of silently winning; the device that is playing keeps its own.
- **Lyrics**: the Liner-note sheet for the song now playing — word-timed where the source has
  words, line-timed otherwise, untimed as a static sheet — with `[`-style ±50 ms nudges saved
  per track and the source's attribution shown.
- **Plays and scrobbles**: Navidrome is told now-playing at the start, and a play at the
  scrobble point (half the song or four minutes) is submitted and recorded in ECHO's history
  (it feeds the mixes).
- **Wanted**: the shared server list — add what Navidrome is missing, remove what is there.
- **Media keys**: an MPRIS player (`org.mpris.MediaPlayer2.echo`) for the desktop's controls:
  play/pause, next/previous, seek, volume, loop and shuffle, with the current song as metadata.

YouTube Music mode is the web client's: this client plays Navidrome, like Android.

## Build and run

Needs GStreamer with its good plugins (`souphttpsrc`), the `libgstplay` library in the bad
plugins, the decoders for your files, and libsecret. On Arch the package below pulls all of
it in.

## Arch package

```sh
makepkg -si
```

builds the crate in this tree and installs `/usr/bin/echo-egui` with its `.desktop` entry and
icon. (`PKGBUILD` builds in-tree; for the AUR, point its `source` at the git remote instead.)

Without the package (other distros, hacking):

```sh
cargo run --release
```

| Variable | Meaning |
|---|---|
| `ECHO_URL` | Another ECHO server, e.g. `http://localhost:3077` for a local one (a saved address in the app wins over it) |
| `ECHO_AUDIO_SINK` | A GStreamer sink description instead of the speakers, e.g. `"fakesink sync=true"` on a machine without a sound card |

State: the server address in `~/.config/echo/config.json`; the device token only in the
Secret Service.

## Not yet

The Stage visuals, mixes and Wrapped pages, YouTube Music mode, and gapless preload of the
next song. The queue save is trimmed to the server's 64 KB body cap (history first, then the
far end of the context), as the web client does.
