# ECHO — Acceptance Criteria

> **Navidrome only since 2026-11-03.** Spotify was removed (`1ea5b0b`, `385fa38`; why:
> [reviews/2026-11-03-spotify-outage.md](reviews/2026-11-03-spotify-outage.md)). Criteria
> that only applied to Spotify keep their IDs, marked **Removed 2026-11-03**, so references to them
> still resolve.

Status: **Draft 2** (criteria unchanged; status below) · Last reviewed 2026-10-28
Every criterion is testable. **Method:** U = Vitest unit, E = Playwright E2E, V = Playwright visual
snapshot (deterministic mode), M = manual checklist, I = inspection (code/config review or a script),
P = performance trace. **MS** = the milestone that must pass it (`IMPLEMENTATION_PLAN.md`). A milestone
is not done until all of its criteria pass.

## Status at 2026-10-28

Every criterion that a test on this machine can decide, and whose code is built, has a test, and
the suites pass on the 2026-10-28 tree (after the morning's agent QA round):
- Vitest 1288.
- Playwright on the host: 375 passed, 0 failed, 91 skipped.
- Playwright in CI's own image under Xvfb (`scripts/e2e-container.sh`), the full suite before the QA
  round: 381 passed, 0 failed, 78 skipped, Firefox with WebGL included. Its visual baselines were
  re-checked there after it (23/23).
- QA measurements on the owner's real library are in `OVERNIGHT_ENGINEERING_PLAN.md` §8b.

Evidence per criterion is in `docs/reviews/M1.md` … `M9.md` and `M8-security.md`. The overnight
audit's findings and fixes are in `docs/OVERNIGHT_ENGINEERING_PLAN.md`. ECHO is deployed at
https://echo.folk3s.com. **Still open**, grouped by what they wait for:

| Waiting for | Criteria |
|---|---|
| **The owner's Cloudflare setting and a DevTools look** | SEC-19 (TLS grade B → A with minimum TLS 1.2; the cookie flags, check 4 of `reviews/M8-security.md`). DEP-03's on-box drill passed on 2026-10-24 (check 8) |
| **The owner's laptop and gaming PC** | PERF-01, the reference runs of PERF-03 and LYR-26 (measured here: 0.7 ms frame, 0.2 ms lyrics), REL-06 (8 h soak), DEP-04 under real Navidrome transcoding, VIS-03 client timing on real covers |
| **People** | A11Y-04 M (Orca), A11Y-09 M (200 % zoom by eye; E passes). DS-05 passed by three model reviews on 2026-10-28 (`reviews/M9.md`); a human five-second test is still worth doing |
| **A 10-bit capture setup** | VIS-09 M (the dither test passes; the criterion asks for a 10-bit capture, which Playwright cannot make) |
| **The owner's look in motion** (then V baselines, `reviews/M3.md`) | the V parts of LYR-02, LYR-03, LYR-05, LYR-07, LYR-08, LYR-11, LYR-20, LYR-21; M6 task 7 real-song tuning |
| **Code not built yet** (`reviews/M5.md`; QA 2026-10-28) | None since 2026-11-19: SRCH-01's keys and LIB-01's Artists list are built, and crossfade (`33e9acd`; no criterion requires it, PLAY-04 assumes 0) |
| **A hosted CI run** (no remote, by the owner's choice) | None of the criteria themselves: DS-06's baselines and VIS-07's Firefox context loss pass in CI's own image locally (`scripts/e2e-container.sh`, 2026-10-28). Only the GitHub Actions run itself is unproven |

---

## 0. Test conditions

- **Reference clients (performance):** (1) **the owner's everyday laptop**, the performance floor:
  its iGPU and native resolution, to be recorded by the owner (Q-AC-1, `reviews/M9.md`); (2) **the owner's
  gaming PC**, which must reach tier T0. Browsers: Google Chrome stable (visual baselines), Chromium
  (Arch) and Firefox stable (functional parity).
- **Reference server:** the owner's **Dell OptiPlex 7010 (i7-3770, 24 GB)** (CPU corrected in M1 from the real box) running ECHO and Navidrome
  in Docker Compose behind Caddy.
- **Viewports:** 1440×900 (primary), 2560×1440, 1024×640 (minimum full), 390×844 (compact).
- **Fixtures:** `fixtures/lyrics/*` (`LYRICS_EXPERIENCE.md` §16), the mock Subsonic server, 30 fixture
  covers (incl. greyscale, near-white, neon, bordered, text-heavy), `compose.test.yaml` (Caddy with an
  internal CA + ECHO + mock Subsonic).
- **Manual-only areas:** the real deployment over
  the internet (phone hotspot), screen readers (Orca).

## 1. Playback & transport (F5)

| ID | Criterion | Method | MS |
|---|---|---|---|
| PLAY-01 | Playing a Navidrome album track starts audio within 1.5 s on LAN and within 3 s over the internet (time from click to `playing`) | E (mock) + M | M5 |
| PLAY-02 | Play/pause, previous (restart if > 3 s), next, seek, volume, shuffle and repeat behave per `PLAYBACK_ARCHITECTURE.md` §3 | E | M5 |
| PLAY-03 | Seeking a raw stream lands within ±250 ms of the target. A transcoded stream with `transcodeOffset` lands within ±1 s. Without it, seek is disabled with the documented tooltip | E (mock) + M | M5 |
| PLAY-04 | Gapless: the gap between consecutive album tracks is < 50 ms (measured from `ended` to next `playing`) when crossfade is 0 | M (with a gapless test album) | M5 |
| PLAY-05 | ReplayGain `auto` applies album gain in album context and track gain otherwise. The peak prevents clipping | U + M | M5 |
| PLAY-06 | Scrobble: `submission=false` at start, `submission=true` at min(50%, 4 min), once per play | E (mock records calls) | M5 |
| PLAY-07 | Media Session metadata and actions work (OS media keys play/pause/next/previous) | M | M5 |
| PLAY-08 | **Removed 2026-11-03** with Spotify. | — | — |
| PLAY-09 | **Removed 2026-11-03** with Spotify. | — | — |
| PLAY-10 | The scrubber shows the lyric line at the hovered or dragged time | E | M6 |

## 2. Queue (F6)

| ID | Criterion | Method | MS |
|---|---|---|---|
| QUE-01 | Play next / Add to queue / reorder (drag and `Alt+↑/↓`) / remove / clear work for Navidrome. The UI matches `queueStore` after each operation | E | M5 |
| QUE-02 | Shuffle shuffles `context` only, preserves `nextUp` order, and toggling off restores the original context order | U | M5 |
| QUE-03 | A queue never contains tracks from two providers. Starting the other provider prompts "Replace the queue?" | E | M7 |
| QUE-04 | **Removed 2026-11-03** with Spotify. | — | — |
| QUE-05 | Queue and position persist across reload (server-side, per user) and restore paused | E | M5 |

## 3. Library & search (F7, F8)

| ID | Criterion | Method | MS |
|---|---|---|---|
| LIB-01 | Albums grid with 4 sorts, Artists (the server's own list, `getArtists`, with album counts and Retry), Playlists, Starred and Album detail render from the mock server. Grid edges land on both gutters at 1024, 1440 and 2560 widths | U (`artists.test.ts`) + E + V | M5; Artists 2026-11-19 |
| LIB-02 | A library of 5,000 albums scrolls at ≥ 55 fps (virtualised, ≤ 150 album tiles in the DOM) | P | M9 |
| LIB-03 | Covers show the cached dominant colour (or `--surface-2`) until loaded, with no layout shift (CLS 0) | E | M5 |
| SRCH-01 | `/` and `Ctrl/⌘+K` open search. Results appear ≤ 200 ms after typing stops on the mock server. Arrow keys move the highlight, `Enter` plays, `Shift+Enter` queues, `→` opens the album | U (`searchKeys.test.ts`) + E (`shell.spec.ts`) | M5; keys 2026-11-19 |
| WNT-01 | The Wanted list (Your Library → Wanted, one for everyone on the server): items added on its page or from a search that finds nothing (a toast with Open), each with who added it and when; the same words are one item; an item the server's own library has (an album, else a song, with every word in its artist and title) is marked and plays from its album, else it links to YouTube Music; anyone removes anything, with Undo while its toast is up (the server is told only then, or as the page closes); a user on another Navidrome server never marks items found; at most 200 items each | U (`wanted.test.ts`) + E (`wanted.spec.ts`) | 2026-11-03 |
| SRCH-02 | Search finds the library's tracks, albums and artists; with nothing found it offers the same search on YouTube Music, in a new tab. *Changed 2026-11-03: was the active source only (Spotify ≤ 10 per type)* | E (`pages.spec.ts`: a search with no result offers…) | 2026-11-03 |
| SRC-01 | **Removed 2026-11-03** with Spotify. | — | — |

## 4. Floating lyrics (F2), the signature

| ID | Criterion | Method | MS |
|---|---|---|---|
| LYR-01 | For every fixture and 50 sample times each, `activeIndexAt(t)`, `handoverAt` and rank assignment match the expected tables | U | M3 |
| LYR-02 | The active line's centre is at `0.40 H ± 2 px` once settled. Its centre does not move more than 2 px (beats included) while active, and the beat scale pulse stays ≤ 1.5% | U (layout) + V | M3 |
| LYR-03 | One column (2026-10-28): lines to come below the active line and sung lines above it, each one gap below the line before and on the column's edge; opacity falls and blur grows with distance both ways; no two lines ever overlap, while scrolling included | V + U | M3 |
| LYR-04 | ~~Gap grows with time gap~~ Retired 2026-10-28: the column's gaps are constant (`LYRICS_EXPERIENCE.md` §4.2) | — | M3 |
| LYR-05 | ~~Approach drift~~ Retired 2026-10-28: between hand-overs the column is still; at a hand-over lines below follow those above (stagger), never overlapping | U | M3 |
| LYR-06 | Hand-over has no hard cut: across a hand-over, no line's rendered position changes by more than 0.08 H between consecutive 60 Hz frames (except after a seek) | U (frame simulation) | M3 |
| LYR-07 | Word sweep: at time `t` inside word `w`, `--p` equals `(t − w.start)/(w.end − w.start)` ± 1%. Words before are fully lit and words after unlit | U + V | M3 |
| LYR-08 | Glow appears only on the sweeping word (and the previous one fading out), within the alpha and radius caps | U + V | M3 |
| LYR-09 | Emphasis triggers only for words ≥ 1000 ms with 2–7 graphemes (CJK: duration only), never for words < 150 ms, and swell ≤ 8% | U | M3 |
| LYR-10 | Sung lines stay in the column above the active line (2026-10-28); their lit colour dies into ink by `e^{−Δt/520 ms}` | U | M3 |
| LYR-11 | ~~Background field~~ Retired 2026-10-28 with the field itself (`LYRICS_EXPERIENCE.md` §8) | — | M3 |
| LYR-12 | A line entering the column scrolls in with its neighbour (no pop-in, no overlap); new lines fade in over 400 ms | U | M3 |
| LYR-13 | Line-timed fixture: no per-word sweep. The whole-line wash runs 420 ms at line start | U + V | M3 |
| LYR-14 | Untimed fixture: static sheet, scrollable by keyboard and wheel, with the "not time-synced" note and attribution | E | M3 |
| LYR-15 | Missing lyrics → Cover mode with "No lyrics found" and the sources tried | E | M6 |
| LYR-16 | Delayed response: dots appear at 600 ms (± 50), "Finding lyrics…" at 1.5 s, Cover mode at 6 s. A late arrival follows `LYRICS_EXPERIENCE.md` §9.5 | E (mock delays) | M6 |
| LYR-17 | Pause freezes `t`. The glow dims to 60% over 600 ms and the background drifts at 25%. Resume restores within 300 ms | U + E | M3 |
| LYR-18 | Scrub drag: lines follow the scrub time with no springs or stagger. After release they settle with the slow spring in ≤ 900 ms | E | M3 |
| LYR-19 | Rapid skipping (5 track changes in 3 s) never shows another track's lyrics, and the final track's lyrics appear within 1 s of its cache hit | E (mock) | M6 |
| LYR-20 | Coalescing: on the rap fixture, no line is shown active for less than 350 ms of visual dwell, and each line's words still sweep at their times | U | M3 |
| LYR-21 | Interlude dots appear for gaps ≥ 7 s (including the intro) and leave 500 ms before the next hand-over | U + V | M3 |
| LYR-22 | Resize (1440 → 1024 → 2560) re-lays out within 120 ms of the last resize event without springs, and no line overflows the stage's sides (the column runs past its top and bottom under the fade) | E + V | M3 |
| LYR-23 | Duet fixture: agents stay on their sides for the whole song. Background vocals render under their lead line at 0.62× | V | M3 |
| LYR-24 | RTL fixture sweeps right-to-left. CJK fixture sweeps per character with no tracking | V | M3 |
| LYR-25 | Timing offset `[`/`]` shifts the lyric clock by ±50 ms per press, shows a toast, persists per track, and does not shift visual features | E + U | M6 |
| LYR-26 | Lyric layer `update()` ≤ 2.5 ms per frame at T0 on the reference machine with the ballad fixture | P | M9 |
| LYR-27 | Long-line fixture: no line exceeds 3 rows at 1024×640, and the active line stays whole on the stage | V + U | M3 |

## 5. Lyrics integration (F12)

| ID | Criterion | Method | MS |
|---|---|---|---|
| LI-01 | Parsers produce valid `LyricsDoc`s for: Spicy `Syllable`/`Line`/`Static` samples, LRC, enhanced LRC, OpenSubsonic structured (with and without `cueLine`). Invalid inputs are repaired or rejected per `LYRICS_INTEGRATION.md` §5 | U | M6 |
| LI-02 | Selection picks the highest sync level, then precedence S1 > S2 > S3 > S4, and a pin overrides both | U | M6 |
| LI-03 | Match validation rejects candidates with duration off by > 3 s or title similarity < 0.85 (metadata sources) | U | M6 |
| LI-04 | Timeouts and retries per source, circuit breaker after 5 failures (10 min), `Retry-After` honoured, overall answer ≤ 4.5 s | U (fake clock) | M6 |
| LI-05 | Attribution is rendered for every source per `LYRICS_INTEGRATION.md` §8 and cannot be disabled | E + I | M6 |
| LI-06 | Spicy entries are deleted after 30 days and never served stale. Negative caching follows the TTL table | U | M6 |
| LI-07 | The Spicy key is used server-side only: no request from the browser to `api.spicylyrics.org`, and the key never appears in any client-visible response | E (network log) + I | M6 |
| LI-08 | Navidrome tracks get Spotify IDs from Navidrome's own metadata (never the request): stored per track, manual corrections win, the sweep is resumable and can be switched off (rebuilt 2026-10-24, `LYRICS_INTEGRATION.md` §4.3) | U, E2E | M7 |

## 6. Visual environment & palette (F3, F4)

| ID | Criterion | Method | MS |
|---|---|---|---|
| VIS-01 | Reverb, Ambient and Still modes render per `VISUALIZER_SPEC.md` §4. `Auto` picks Reverb when the audio can be analysed, else Ambient | V + E | M5 |
| VIS-02 | Palette roles satisfy their OKLCH boxes for all 30 fixture covers. Achromatic covers produce the Sodium fallback with no invented hue. Near-white covers produce a dark room | U | M4 |
| VIS-03 | Palette is ready ≤ 150 ms after track change when cached, ≤ 600 ms uncached (local server) | E | M4 |
| VIS-04 | Track change interpolates all roles in OKLab over 1200 ms with no frame-to-frame ΔE_ok jump > 0.02. A mid-transition retarget is continuous | U | M4 |
| VIS-05 | Lyric contrast floors (`DESIGN_SYSTEM.md` §3.4) hold for all fixture covers in every mode, at the brightest moment of the stress fixture, measured from deterministic frames | V + script | M4 |
| VIS-06 | Onsets spawn ≤ 3 rings. Bass breathing ≤ ±10% exposure. No spectrum bars, waveforms or particles anywhere | V + I | M5 |
| VIS-07 | WebGL context loss shows the CSS room and fully recovers on restore. No WebGL2 → CSS room with the notice | E | M2 |
| VIS-08 | Feature extraction ≤ 0.6 ms per frame. Silent-analyser detection switches to Ambient within 3 s | P + E | M5 |
| VIS-10 | Intensity setting: Subtle/Balanced/Expressive apply `VISUALIZER_SPEC.md` §7.4. **Expressive is the default.** The active line and transition zone behave identically at all three | U + V | M5 |
| VIS-09 | Dither is present (no visible banding in a 10-bit-captured dark gradient frame, checked on a 4× zoomed screenshot) | V + M | M2 |

## 7. Design quality (DESIGN_SYSTEM.md)

| ID | Criterion | Method | MS |
|---|---|---|---|
| DS-01 | No raw colour, size, duration or easing values in component code. Everything references tokens (`grep` script for hex/px/ms literals outside `tokens.css` and `lyricsConfig.ts`, with an allow-list) | I | M2, M9 |
| DS-02 | Shell screens: no gradients, glows, monospace, transformed capitals, emoji or icon-in-tinted-square; letter-spacing only from the M3 tracking tokens, shadows only from the M3 elevation tokens on floating surfaces. *(2026-10-25: the ≤ 3% coloured-pixel budget is retired with Material 3, whose surfaces take the album's tone by design; DESIGN_SYSTEM.md §3.2. 2026-10-28: backdrop blur is no longer banned; liquid glass is an approved effect in both zones, DESIGN_SYSTEM.md §7.11)* | I + script on the stylesheets | M2, M9 |
| DS-03 | The typeface actually renders, verified via `document.fonts` and computed style: Selawik on a machine without Segoe UI (`tests/e2e/smoke.spec.ts`). `tnum` changes digit widths (or the `system-ui` numeral fallback of `DESIGN_SYSTEM.md` §4.1 is applied). *Wording aligned with Draft 6 (2026-10-30, Fluent 2): it previously named Mona Sans, then Figtree* | E | M1 |
| DS-04 | Squint test: a 16 px Gaussian-blurred 1440×900 Listen screenshot shows exactly three dominant masses (active line, dock, room) | V + M review | M2, M9 |
| DS-05 | Five-second test: 3 of 3 people (or 3 independent model reviews of the screenshot) can say "a music player showing the song's lyrics" | M | M9 |
| DS-06 | Every component in `DESIGN_SYSTEM.md` §9 has default/hover/pressed/focus-visible/disabled states (plus loading where relevant), shown on an internal `/__ui` page and snapshotted | V | M2 |
| DS-07 | Every block has designed loading/empty/error/offline states (`DESIGN_SYSTEM.md` §10) with no layout shift between loading and ready | V | M8 |
| DS-08 | Artwork is never cropped or overlaid. Radii are 4 or 8 px only. *(2026-11-02, spring motion: covers spring in and fly, `DESIGN_SYSTEM.md` §11.2, by the owner's choice; the no-scaling rule was Spotify's, removed 2026-11-03)* | I + V | M2, M7 |
| DS-10 | Typeface decision recorded in `DESIGN_SYSTEM.md` §4.1 (Draft 6: Segoe UI where installed, Selawik shipped). `--font` names that one face and its fallbacks; no unused face is shipped. *Wording aligned with Draft 6: it previously required exactly one family* | I | M1 |
| DS-09 | Critique record: a written design critique (design-critique format + taste-skill app-screen questions) for Listen, Library and Settings, with its top 3 fixes applied | M | M9 |

## 7a. Motion (2026-11-02, `DESIGN_SYSTEM.md` §11)

The owner's spring on everything that appears, leaves, moves or changes ([spec](superpowers/specs/2026-11-02-spring-motion-design.md)).

| ID | Criterion | Method | MS |
|---|---|---|---|
| MOT-01 | Menus spring in from their trigger and play their exit before they unmount; reopening mid-exit keeps the same menu | E (`motion.spec.ts`: a menu animates out…, reopening a closing menu…) | 2026-11-02 |
| MOT-02 | Dialogs and sheets spring in and play their exit on Cancel, Esc, close and backdrop; focus returns to the trigger; an exit never waits on an endless animation inside | E (`motion.spec.ts`: a dialog closes…, a sheet closes…) | 2026-11-02 |
| MOT-03 | The right panel slides in and out and the page beside it resizes smoothly; Queue ↔ Now playing crossfades | E (`motion.spec.ts`: the right panel …) | 2026-11-02 |
| MOT-04 | Page changes rise in on the spring; a card's cover flies into its page's header and back into its card on Back | E (`motion.spec.ts`: Back flies the header cover…) | 2026-11-02 |
| MOT-05 | Queue rows glide when moved, arrive with a wash, and fade out where they were when removed | E (`motion.spec.ts`: queue changes …) | 2026-11-02 |
| MOT-06 | Presses spring; play/pause morphs; a heart pops when liked, never when a page shows it saved | E (`motion.spec.ts`: presses spring, the heart pops…, play and pause morph…) | 2026-11-02 |
| MOT-07 | Content that replaced a placeholder waves in; a page brought back as it was does not | E (`motion.spec.ts`: tiles arrive in a wave…) | 2026-11-02 |
| MOT-08 | The lyrics view grows out of the player's cover and shrinks back into it; the page under it is live at once | E (`motion.spec.ts`: the lyrics view …) | 2026-11-02 |
| MOT-09 | Toasts spring up; a switch's selection slides; a new song's cover springs in | E (`motion.spec.ts`: a toast springs up, a switch's selection slides…, the player's cover…) | 2026-11-02 |
| MOT-10 | Block states and notices spring in *(the Navidrome ↔ Spotify switch was removed 2026-11-03)* | E (`motion.spec.ts`: block states…) | 2026-11-02 |
| MOT-11 | Settings → Motion → Full wins over a reduce-motion device; less motion keeps fades only, Off stops UI motion | E (`motion.spec.ts`; `design-rules.test.ts`: no stylesheet reads prefers-reduced-motion) | 2026-11-02 |
| MOT-PERF | Opening and closing the right panel over 5,000 albums keeps ≥ 50 fps | E (`perf.spec.ts`) | 2026-11-02 |

## 8. Performance

| ID | Criterion | Method | MS |
|---|---|---|---|
| PERF-01 | Listen stage at T0, 2560×1440, reference machine: ≥ 58 fps median, p95 frame ≤ 20 ms over 60 s of the ballad fixture | P | M9 |
| PERF-02 | The governor steps down within 1.5 s of sustained overload (simulated GPU load) and never oscillates more than once per 20 s | U + P | M9 |
| PERF-03 | Stage main-thread work ≤ 4 ms per frame (lyrics ≤ 2.5, features ≤ 0.6) at T0 | P | M9 |
| PERF-04 | Hidden tab: 0 rAF callbacks and analyser polling stops. Audio continues | E | M2 |
| PERF-05 | Cold start to interactive shell ≤ 1.5 s on LAN, ≤ 3 s over the internet (cached assets: ≤ 1 s). JS bundle for the shell ≤ 350 KB gzip, three.js chunk loaded with the Stage | P + I | M9 |
| PERF-06 | No memory growth > 20 MB across 20 consecutive track changes (heap snapshot) | P | M9 |
| PERF-07 | Performance mode (Settings → Visuals, per device): motion reduced everywhere (Off stays Off), the Stage still at the minimal tier, the lyric field still moving word by word; Settings shows the choices it decides as set by it, and they come back when it is off. On a 4×-throttled Chromium at 1366×768, Listen with lyrics ≥ 55 fps and page changes ≥ 55 fps. *Measured 2026-11-04: Listen 7 → 60 fps (main thread 102% → 26% busy), page changes 40 → 57* | U (`prefs.test.ts`) + E (`settings.spec.ts`) + P | 2026-11-04 |

## 9. Accessibility

| ID | Criterion | Method | MS |
|---|---|---|---|
| A11Y-01 | Every function in `PRODUCT_SPEC.md` §7 works by keyboard alone. Shortcuts don't fire in text fields | E | M9 |
| A11Y-02 | Visible focus on every control (2 px `--focus` + offset), never obscured by the dock or sheets | V + E | M9 |
| A11Y-03 | Shell text and UI contrast per `DESIGN_SYSTEM.md` §3.1 (automated axe scan: 0 serious/critical) | E (axe) | M9 |
| A11Y-04 | Hidden lyric transcript has `aria-current` on the active line. Opt-in announcements are coalesced to ≤ 1 per 1.5 s | E + M (Orca) | M9 |
| A11Y-05 | Reduced motion: every Stage behaviour matches `LYRICS_EXPERIENCE.md` §10 and `VISUALIZER_SPEC.md` (Still). The palette still interpolates | V + E (`emulateMedia({ reducedMotion: 'reduce' })`) | M3, M9 |
| A11Y-06 | Motion = Off gives a static sheet and a frozen environment while music continues (WCAG 2.2.2) | E | M9 |
| A11Y-07 | Target sizes ≥ 24×24 everywhere, transport ≥ 40 px | I + script | M9 |
| A11Y-08 | Photosensitivity: over 10 s of the stress fixture at 30 fps, no 4×4 region's mean relative luminance changes by > 0.08 within any 333 ms window. No saturated-red flashes | Script on recorded frames | M5, M9 |
| A11Y-09 | Shell at 200% zoom: no loss of content or function at 1440×900 | M | M9 |
| A11Y-10 | Scrubber is a `role="slider"` with spoken `aria-valuetext`. Arrow, Shift+Arrow, Home and End work | E | M2 |

## 10. Security (public deployment)

| ID | Criterion | Method | MS |
|---|---|---|---|
| SEC-01 | Wrong `Host` → 421. Cookie-authenticated unsafe method without the matching `Origin` → 403. No CORS headers on any response | U (`app.request`) | M5 |
| SEC-02 | Every route outside the documented unauthenticated surface (`SETTINGS_AND_SECURITY.md` §5.5) returns 401 without a valid session or device token (route table enumerated in the test) | U | M5 |
| SEC-03 | No secret appears in any client bundle, `localStorage`/IndexedDB, any API response, the DB in plaintext (dump + grep for fixture secrets), or the repo (gitleaks clean) | I + E | M8 |
| SEC-04 | Redaction: every secret type through every log path (incl. Caddy log filter for signed URLs), with no substring present | U + I | M8 |
| SEC-05 | Subsonic proxy rejects non-allow-listed methods with 403 | U | M5 |
| SEC-06 | After each disconnect or account deletion, no row or ciphertext for that connection or user remains. Shared caches contain no user data | U + M | M8 |
| SEC-07 | **Removed 2026-11-03** with Spotify. | — | — |
| SEC-08 | Security headers and CSP as specified (`SETTINGS_AND_SECURITY.md` §5.4), with no CSP violations during the full E2E run | E + M | M8 |
| SEC-09 | Container runs non-root, read-only rootfs, `cap_drop: ALL`, `no-new-privileges`, no published ports | I (compose + `docker inspect`) | M8 |
| SEC-10 | `pnpm audit --prod` and Trivy show no high or critical findings. Install scripts restricted per `SETTINGS_AND_SECURITY.md` §12. *M1 closed on an owner-accepted, time-boxed exception for 43 unfixed HIGH base-image findings (`reviews/M1-SEC-10-exception.md`, expires at the M9 re-check). An exception lets a milestone close but is recorded as an exception, never as a pass; this criterion is unchanged* | I (CI) | M1, M9 |
| SEC-11 | **Isolation:** user B cannot read or modify user A's connections, settings, queue, overrides, sessions or streams (incl. signed URLs) through any route | U (suite) | M8 |
| SEC-12 | Login: generic errors with equal timing for unknown users. Per-IP and per-account limits and lockout behave as specified (`SETTINGS_AND_SECURITY.md` §4.4). Lockouts are audited | U | M5 |
| SEC-13 | TOTP: RFC 6238 test vectors pass. ±1 step tolerance. Replay of a used step is rejected. Admin cannot exist or log in without TOTP. Recovery codes are single-use | U + E | M5 |
| SEC-14 | Sessions and device tokens are stored hashed, expire per the table, are revocable individually and all-at-once, and a password change revokes all others | U + E | M8 |
| SEC-15 | Secrets are AES-256-GCM encrypted with AAD (a ciphertext moved to another row fails to decrypt). Server refuses to start without a valid master key. Rotation re-encrypts all values | U | M5 |
| SEC-16 | Signed stream URLs expire after 6 h, are bound to user + track, and fail when tampered with | U | M8 |
| SEC-17 | Navidrome URL SSRF rules: private, loopback, link-local and metadata targets rejected for non-admin URLs; DNS-rebinding pin works | U | M5 |
| SEC-18 | `X-Forwarded-*` trusted only from the configured proxy. Spoofed headers from elsewhere don't change the client IP used by rate limits | U | M5 |
| SEC-19 | **Pre-share security review** completed on the live deployment (`IMPLEMENTATION_PLAN.md` M8 task 11): TLS (testssl.sh grade A or better), headers, unauthenticated surface, cookie flags (`__Host-`, Secure, HttpOnly, Lax) | M (document) | M8 |

## 10a. Accounts, devices and API

| ID | Criterion | Method | MS |
|---|---|---|---|
| ACC-01 | First start prints a setup URL (30 min TTL, regenerated per restart). Setup creates the admin with mandatory TOTP and shows recovery codes. `/setup` is 404 afterwards | E | M5 |
| ACC-02 | Invites are single-use, expire after 72 h, and create a user who sees none of the admin's data | E | M8 |
| ACC-03 | Account deletion requires password + TOTP and removes the user's data. The last admin cannot delete themselves | E + U | M8 |
| ACC-04 | A web session used daily never signs out: `GET /session` (each start of the app) sets the cookie again for 30 days, as the server slides the session | U (`routes.test.ts`: the browser's expiry kept) | 2026-11-04 |
| ACC-05 | Disconnecting Navidrome clears the saved Navidrome queue (the YouTube one stays), and no save still due on the page brings it back; removing the Spicy key deletes the Spicy lyrics cached with it, and only those (`SETTINGS_AND_SECURITY.md` §10) | U (`navidrome/routes.test.ts`, `queueSync.test.ts`, `admin.test.ts`) | 2026-11-04 |
| MU-01 | The queue and position follow the user between two browsers or devices. Simultaneous play shows the "changed on another device" notice | E (two contexts) | M5 |
| API-01 | `docs/api/openapi.yaml` describes every `/api/v1` route. Contract tests validate responses against it | U | M8 |
| API-02 | A non-browser client can log in via `POST /api/v1/auth/device` (with TOTP), use the bearer token, stream via a signed URL, and be revoked | E (scripted HTTP client) | M8 |

## 10b. Deployment

| ID | Criterion | Method | MS |
|---|---|---|---|
| DEP-01 | `docker compose up -d` on the OptiPlex with the example compose and Caddyfile yields a working HTTPS instance. `isSecureContext` is true in the client | M + compose smoke | M5 |
| DEP-02 | Audio streams through Caddy without buffering (first audio byte ≤ 300 ms after Navidrome's), Range seeking works through the proxy, and transcoded seeking works via `timeOffset` | E (compose smoke) + M | M5 |
| DEP-03 | Backup and restore drill: restore DB + master key on a fresh container, and all users and connections work. Restore without the key → connections need re-entry, nothing else breaks | M | M8 |
| DEP-04 | On the OptiPlex (i7-3770): native modules load. Argon2id 150–250 ms. Palette extraction ≤ 150 ms per cover. Server RSS ≤ 300 MB with 3 concurrent listeners. 3 concurrent remote streams with Navidrome transcoding don't stutter | P + M | M1, M9 |
| DEP-05 | The nightly database backup leaves the box: `scripts/offsite-backup.sh` copies the newest to an encrypted rclone remote nightly and keeps 30 days; the master key is kept apart (a password manager) | M | open (the owner's Google Drive remote, 2026-11-04) |

## 10c. Browsers

| ID | Criterion | Method | MS |
|---|---|---|---|
| BRW-01 | The full E2E suite passes on **Chromium and Firefox** | E | M5 (and every later milestone) |
| BRW-02 | **Removed 2026-11-03** with Spotify. | — | — |

## 10d. YouTube Music mode (F15, 2026-11-03)

Tests run against the fixed catalogue (`ECHO_DEV_FIXTURES=1`, `src/server/youtube/fake.ts`) and
InnerTube answers recorded once (`catalogue.test.ts`); no test talks to YouTube.

| ID | Criterion | Method | Added |
|---|---|---|---|
| YT-01 | The switch opens YouTube Music mode and this device remembers it; flipping back to Navidrome keeps the song playing; an admin switch hides the mode for everyone | U (`routes.test.ts`: hides everything) + E (`youtube.spec.ts`) | 2026-11-03 |
| YT-02 | Today, Explore, search with suggestions and its tabs, album, artist and playlist pages; Your shelf asks to sign in when signed out, and a cookie Google rotated asks again | U (`catalogue.test.ts`, `routes.test.ts`) + E | 2026-11-03 |
| YT-03 | A tapped song plays through ECHO's player (yt-dlp on the server, never with the cookie) and starts its radio; a song that won't play is skipped; a bot check stops the queue with a message | U (`ytdlp.test.ts`, `proxy.test.ts`, `playback/navidrome.test.ts`) + E | 2026-11-03 |
| YT-04 | Like toggles and Liked music lists the song; the state shown is YouTube's own after a reload | E | 2026-11-03 |
| YT-05 | Liner notes: the masthead names the edition; Today has Now spinning and a numbered tracklist; spreads for albums; the ink strip with its words and the volume on every wide width; on phones one column, the tabs at the bottom, no sideways scroll, the player scrolls to the whole lyrics stage | E | 2026-11-03 |
| YT-06 | The full-screen player's Lyrics tab is ECHO's lyric field on paper (no room, no blur, the sheets in ink); Navidrome mode's lyrics view keeps its room. A YouTube song with an album gets Spotify ids from YouTube's own details (never the request's), a video never does, and a video's answer is remembered for a day | U (`spotifyMatch.test.ts`, `catalogue.test.ts`, lyrics `routes.test.ts`) + E | 2026-11-03 |
| YT-07 | Night edition: the moon turns the paper dark and the device keeps the choice; a dark device opens it until the switch says otherwise | U (`edition.test.ts`) + E (`youtube-motion.spec.ts`) | 2026-11-04 |
| YT-08 | Motion: pages rise, the player rises and sinks, underlines slide, lists wave in, presses spring, Like pops, a new cover springs in; with Motion Off the player closes at once | E (`youtube-motion.spec.ts`) | 2026-11-04 |
| YT-09 | A song starts at once when it was looked up ahead (a page's first six songs as it opens, an album's or playlist's tracks, a hover or focus, the queue's next), else in about 2.5 s: yt-dlp asks as visionOS first and falls back to its default clients, never twice on a bot check or a song that is gone. *Measured 2026-11-04 on the server: 2.27 s, no `available_at` wait* | U (`ytdlp.test.ts`, `radio.test.ts`, `routes.test.ts`) + E (`youtube.spec.ts`: opening a page looks up its first six songs) + M | 2026-11-04 |
| YT-10 | Thumbnails are outside the per-user API budget (a page shows up to ~90, each a request through ECHO); YouTube audio stays inside it (each new song is a yt-dlp run) | U (`account.test.ts`) | 2026-11-04 |

## 10e. Native apps (F14, 2026-11-04)

Each baseline does the same: sign in with a device token (the code in the same request when
two-factor is on), kept in the platform's secret store; the albums; an album's songs; playback from
signed stream URLs (the file as stored when the platform's player plays it, else MP3 320), going on
through the album; sign out ending the device's session on the server.

| ID | Criterion | Method | MS |
|---|---|---|---|
| NAT-01 | Android (`Android/`): the full app (`docs/ANDROID_CLIENT.md`) | U + M | 2026-10-29 |
| NAT-02 | Linux (`Linux/`, eframe/egui; was GTK 4 until 2026-12-20): a full Navidrome player, the token in the Secret Service | M (Xvfb in Docker against a test server + mock Navidrome: sign in with TOTP, albums with covers, an album playing in real time, pause via MPRIS, queue restored with its position, queue saves landing; the API calls also probe-tested end to end) | 2026-12-20 |
| NAT-03 | Windows (`Windows/`, WPF): the baseline, the token in DPAPI | I (builds without warnings) + M (`Api.cs` against a test server) | open: the window on Windows |
| NAT-04 | macOS (`macOS/`, SwiftUI): the app (APL-01 to APL-11 in §10g), the token in the Keychain | S + D on GitHub's macOS 26 runner (§10g): builds, 470 Swift tests, screenshots, apple run 68 | open: a real Mac, signed; the media keys, real audio |
| NAT-05 | iOS (`iOS/`, SwiftUI): the app (APL-01 to APL-11 in §10g), the token in the Keychain (this device only), playing on with the screen off | S + D in the iOS 26 simulator on the same runner, plus the unsigned device build (APL-12) | open: a real iPhone: sign-in against the server, audio, the camera, haptics, the lock screen, the widget |

## 10f. Animated lock-screen covers (server, 2026-11-19)

The server side of the iPhone's animated lock-screen covers (`docs/MOTION.md`); the app's side is
the Apple plan's task 5. Tests use a stand-in motion service (`src/server/motion-fake.ts`) in Vitest
and E2E, and the real renderer in `motion/test_motion.py`.

| ID | Criterion | Method | Added |
|---|---|---|---|
| MOT-01 | An album's motion cover is made on its first request from its still cover, for the caller's own Navidrome server: 202 with `Retry-After` and the covers ahead until ready (the app keeps the still cover), then the tall (1080 × 1440) or square (1080 × 1080) MP4 and its first frame as a JPEG, for a session or a device token; failed or off leaves the still cover | U (`motion.test.ts`) + U (`test_motion.py`: shapes, the still is the first frame) | 2026-11-19 |
| MOT-02 | One cover at a time: uploads first, then in the order asked for; a passing failure is tried again after 10 and 20 minutes, one the service refuses fails at once; an offline service is waited for; one user has at most 20 waiting | U (`motion.test.ts`) | 2026-11-19 |
| MOT-03 | Served with Range, `Cache-Control: private, max-age=86400` and an ETag (304 on `If-None-Match`), sandboxed, outside the API budget; a cover gone from the service's disk is made again; generated covers over `ECHO_MOTION_CACHE_MB` go, the one asked for longest ago first, uploads never | U (`motion.test.ts`) | 2026-11-19 |
| MOT-04 | Only an admin uploads or removes a video (album menu in the web app): MP4, M4V or QuickTime by type and by first bytes, at most 50 MB (Content-Length or counted as it arrives; the only route past the 64 KB limit), Origin-checked; kept in `/data/motion`, recorded, audited (`admin.motion_uploaded`, `admin.motion_removed`), converted first and served in place of the generated cover to everyone on that Navidrome server; a video the service refuses (ffprobe: over 60 s, unreadable) is shown to the admin and leaves a generated cover meanwhile | U (`motion.test.ts`) + E (`motion-cover.spec.ts`) | 2026-11-19 |
| MOT-05 | Depth for photographs, Living light for flat or text-heavy art, by the rule in `motion.py` (even areas, tonal range, hard edges, depth spread), on synthetic posters, type, text pages and photographs in colour and black and white | U (`test_motion.py`) | 2026-11-19 |
| MOT-06 | A loop has no seam: the frame after the last is the first, and in the encoded video the last frame leads into the first as any frame into the next; loop lengths 5, 8, 12 and 15 s only; HEVC tagged `hvc1` | U (`test_motion.py`) | 2026-11-19 |
| MOT-07 | The motion service is hardened like the stem service (non-root, read-only, no capabilities, internal network only), its model pinned by revision and SHA-256, its Python dependencies exact; the cost per album measured on four cores (`docs/MOTION.md`) | I (`compose.test.ts`) + P | 2026-11-19; on the OptiPlex: open |
| MOT-08 | `docs/api/openapi.yaml` documents the motion routes, off and on (contract test) | U (`contract.test.ts`) | 2026-11-19 |

## 10g. The iPhone and Mac apps (2026-11-22)

What `Apple/` builds (`iOS/README.md`, `macOS/README.md`, the plan `docs/superpowers/plans/2026-11-19-apple-apps.md`).
Two methods are added: **S** = Swift Testing (`Apple/Tests/`) on GitHub's macOS 26 runner
(`.github/workflows/apple.yml`), in the Mac build and in the iOS 26 simulator (470 tests each at apple
run 68, none skipped), against answers recorded from the server's own code (`scripts/apple-fixtures.ts`)
and fake engines, never the network or real audio; **D** = the demo screens (`-ECHODemo <screen>`, a
built-in library, no network), screenshotted on the runner into `Apple/Screenshots/` and looked at.
Nothing below has run on a real device or against the owner's server: each "open" says what only that
can decide. Not built, by the owner's choice: YouTube Music mode, iPad layouts, Material You, the admin
screens (such as Fix Spotify match). Not built yet: offline downloads (APL-13).

| ID | Criterion | Method | Status |
|---|---|---|---|
| APL-01 | Sign-in with the username, password and, with two-factor on, the code in one request; the device token in the Keychain for this device only; a refused token brings sign-in back; signing out revokes the session on the server; ECHO unreachable shows an offline banner and is asked again | S (`ApiClientTests`, `AuthFlowTests`, `ModelsTests`) + D | pass at run 68; open: the real server |
| APL-02 | Home's shelves (recently played, new, Made for you, Karaoke, playlists, artists), the Library (playlists, albums in the four sorts, artists merged with the followed, Liked Songs, Wanted with Undo), search with a top result, the album, artist, playlist and mix pages, hearts that show at once and are put back when refused; covers carry the bearer token and are cached (memory and disk, bounded, cleared on sign-out) | S (`LibraryTests`, `ImageCacheTests`) + D | pass at run 68; open: the real library |
| APL-03 | Playback: a queue (next, previous, shuffle, repeat, play next, reorder), gapless where the formats allow, signed stream URLs refreshed in time, the queue that follows the user (`/me/queue`, a 429 waited for and asked again, the conflict rule), scrobbles as the web counts them, the lock screen and Control Center, the Mac's media keys, interruptions and headphones out | S (`PlayerTests`, `QueueTests`, `QueueSyncTests`) + D | pass at run 68; open: real audio and gaplessness, the lock screen, the media keys |
| APL-04 | Word-synced lyrics as `docs/LYRICS_EXPERIENCE.md` describes (sweep, glow within the photosensitivity slew, interludes, backing vocals, emphasis, line-only and plain documents), tap a line to seek, the source credit and menu, per-track and global offsets, the output latency allowed for | S (`Lyrics*Tests`: field, layout, loader, springs, timing; the web's own lyric fixtures) + D | pass at run 68; open: sync by ear on a device, VoiceOver reading the lines |
| APL-05 | The lock screen's animated cover (task 5): asked for on an album's first play, 202 waited for, the files kept (bounded, cleared on sign-out), the still cover until it is ready and if it fails, the loop's speed a device setting | S (`MotionTests`) + D (a preview inside the app: the real lock screen cannot be captured) | pass at run 68; open: a device, the real lock screen |
| APL-06 | The home-screen widget (small and medium): cover, title, artist, the album's colours, live progress, play/pause/previous/next, nothing-playing state, full-colour, tinted and clear looks; what it shows is written to the App Group and cleared on sign-out | S (`WidgetTests`) + D (the widget's views at real sizes) | pass at run 68; open: a build signed with the App Group, a device |
| APL-07 | Scan the web sign-in page's code to sign a computer in (peek, approve or deny; a spent, used, foreign or rate-limited code each says so); scan or open a guest pass and listen as a guest (listening only); invite guests with a full-screen code, list, approve and end them | S (`GuestTests`) + D | pass at run 68; open: the camera, `echo://guest` links from another app |
| APL-08 | Settings with parity to the Android app's (`docs/superpowers/plans/apple-settings-parity.md` lists each as done, not applicable or deferred; crossfade, the equalizer and autoplay are deferred there, and the table's own summary line predates Karaoke and the themes), each taking effect, per-user ones sent one key at a time and loaded at sign-in, per-device ones kept on the device | S (`SettingsScreenTests`, `SettingsTests`) + D | pass at run 68; open: stream quality and ReplayGain by ear |
| APL-09 | 14 themes (ECHO, Liquid Glass, Apple Music, Spotify, SoundCloud, Deezer, Qobuz, Tidal, YouTube Music, Monochrome, Clay, Yarn, Paper & origami, Retro hi-fi), each with light and dark where Android has them, its lyric look, its sounds (where Android defines them) and haptics; the choice follows the user; no theme can be chosen before it is built | S (`ThemeTests`) + D | pass at run 68; open: sounds, haptics and each theme over real covers (the material themes are simpler than Android's: `iOS/README.md`) |
| APL-10 | Karaoke: the Karaoke button and Home shelf, the Vocals slider and the key (two stems mixed, time-pitch), the lyrics with it, a song and its version switching at the same position, the fallback to the original, Make karaoke version with its progress, hidden for guests | S (`KaraokeTests`) + D | pass at run 68; open: the real audio engine, the channel order of the server's 5.1 file |
| APL-11 | Listen together: join by scanning, by an `echo://together` link or a pasted link; follow the host's transport and queue with drift corrected and latency allowed for; start a session with its invite code; the personal queue is never written during a session and is put back on leaving | S (`TogetherTests`, `TogetherFollowTests`) + D | pass at run 68; open: two devices in sync, the camera |
| APL-12 | Every green apple run uploads `ECHO-ipa`: the iPhone app and its widget, Release, for a device (`-sdk iphoneos`), unsigned (for Sideloadly), only when both test runs passed | I (the run's own listing of the package's layout, architecture and platform) | pass at run 68; open: installing it |
| APL-13 | Offline downloads of albums, playlists and Liked Songs, played offline | — | open: not built (the work is parked in git history: `iOS/README.md`) |

## 11. Reliability

| ID | Criterion | Method | MS |
|---|---|---|---|
| REL-01 | Navidrome server stopped mid-song: buffered audio continues, the dock shows "unreachable" with backoff, and recovery is automatic within one backoff interval after the server returns | E (mock kill/restart) | M5 |
| REL-02 | Stream error → up to 3 reloads at position, then skip with a toast | E (mock faults) | M5 |
| REL-03 | Lyric sources failing (timeouts, 500s, 429s) never block playback or palette | E (mock) | M6 |
| REL-04 | **Removed 2026-11-03** with Spotify. | — | — |
| REL-05 | ECHO server unreachable while a client is open → the dock status with retry. Buffered audio continues. A 401 (expired session) → the login sheet returns to the same screen | E | M8 |
| REL-06 | 8 h soak test (continuous album playback at T0): no crash, no memory growth > 50 MB, no audio dropouts attributable to ECHO | M + P | M9 |
| REL-07 | After a deploy, a tab opened before it gets the new build: hashed assets are cached for good and the page is revalidated; a chunk the new image lacks reloads the tab once into the new build, and a chunk that fails while the build is unchanged (offline, a navigation cutting it off) never reloads | E (`deploy.spec.ts`) | 2026-11-04 |

## 12. Spotify compliance

> **Removed 2026-11-03** with Spotify. SP-05 still holds: no audio capture APIs anywhere in the code.

| ID | Criterion | Method | MS |
|---|---|---|---|
| SP-01 | **Removed 2026-11-03** with Spotify. | — | — |
| SP-02 | **Removed 2026-11-03** with Spotify. | — | — |
| SP-03 | **Removed 2026-11-03** with Spotify. | — | — |
| SP-04 | **Removed 2026-11-03** with Spotify. | — | — |
| SP-05 | No Audio Features/Analysis/Recommendations calls, no audio capture APIs (`getDisplayMedia`, `getUserMedia`) anywhere in the code | I (grep) | M7 |
| SP-06 | **Removed 2026-11-03** with Spotify. | — | — |
