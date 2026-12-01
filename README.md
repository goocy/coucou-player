# Coucou player

A Windows desktop music player built with Tauri 2, Rust, SQLite, and vanilla HTML, CSS, and JavaScript. It reads your local music folders without ever changing your audio files: it never renames, moves, deletes, or re-tags anything on disk.

## Features

- **Library scanning and watching:** Add one or more music folders from the top bar or settings (`⚙`). The app scans tags and embedded covers in the background, extracts cover colour palettes in Rust, watches folders for changes, and picks up where it left off if interrupted.
- **Five views (lenses):** Browse by **Art** (a 3D cover flow or a flat cover grid with a size slider, optional captions, and a sort/group menu for album, artist, year, or date added), **Time** (a decade stack), **Groups** (genre circles scaled by collection size), **People** (artists and featured/track credits, with long careers grouped by decade and compilation/unknown buckets set apart at the end), and **Lists** (a sortable track table with plays and star ratings).
- **Search and navigation:** Filter any view by album, artist, track title, or genre from the top-bar search box, jump to a group or year using the right-hand ruler, right-click in the browser for "Go to what's playing", or click an album's year to open its decade in Time.
- **Fullscreen browser:** Expand the browser to fill the window (`Esc` or the corner button returns); picking an album raises the album panel temporarily, and a play/pause button stays in the bottom-left corner.
- **Layouts:** Drag panels to rearrange the workspace, switch between four built-in layouts (Classic, Browse, Listen, Gallery) in settings, save custom layouts, or reset the layout from the top bar.
- **Gapless playback and playlists:** Decodes MP3, FLAC, Vorbis, Opus, WAV, and AAC/MP4 (trimming MP4 encoder delay and padding from `iTunSMPB` or edit lists) into a continuous sample stream with resampling where needed. Drag tracks to reorder the queue, use Ctrl-click or Shift-click to select multiple entries, save and load playlists in SQLite, or import `.m3u` and `.m3u8` playlists read-only.
- **Ratings, MusicBee/iTunes import, and Windows media controls:** Rate tracks with half-star precision in the track table or album panel (stored only in the local database). Import play counts, skip counts, ratings, and dates from an `iTunes Library.xml` (or MusicBee's iTunes-format XML export under *Edit → Edit Preferences → Library → export the library as an iTunes formatted XML file*). Control playback with keyboard media keys and the Windows media overlay.
- **Discogs lookup:** Search Discogs and load cover art from the `+ Discogs` panel using your own personal token.

## Building and running on Windows

Prerequisites:

- Rust (installed with `rustup`, MSVC toolchain)
- Visual Studio Build Tools with the C++ x64 desktop libraries
- CMake on `PATH` (needed to build `libopus` from source)

Build and run the release binary:

```powershell
.\cargo.ps1 build --release
& "$env:LOCALAPPDATA\CoucouPlayer\build\target\release\coucou-player.exe"
```

`msvc-env.ps1` locates Rust and Visual Studio's x64 C++ environment and places Cargo build artifacts in `%LOCALAPPDATA%\CoucouPlayer\build\target` (override by setting `CARGO_TARGET_DIR`) so compiled files stay out of the source tree. Pass `--design-study` when launching the app to open the standalone interface prototype (`ui/prototype.html`) in the same window.

To build a standalone portable executable and a `.zip` beside it into `dist/` (requires the Tauri CLI: `cargo install tauri-cli --version "^2" --locked`):

```powershell
.\release.ps1
```

You can also pass a custom output folder with `.\release.ps1 -OutDir <path>`.

### App data and logs

The app stores its SQLite database (library metadata, cover palettes, folder list, settings, ratings, and saved playlists), extracted cover cache, and log files (`coucou-player.log` and `coucou-player.old.log`) in `%LOCALAPPDATA%\local.coucou.player\`. A portable build uses that same folder so different builds share your library.

## Discogs API setup

All Discogs requests go through the native Rust client (`src-tauri/src/discogs.rs`), which attaches your personal token, sets the `CoucouPlayer/<version>` User-Agent, proxies Discogs images over `dgimg://` so the UI can sample colours, and keeps API and image requests together under 55 per minute.

To use Discogs search, create a personal access token in your Discogs account (*Settings → Developers → Generate new token*) and paste it into the `+ Discogs` panel inside the app. Your token stays in local WebView storage in `%LOCALAPPDATA%\local.coucou.player\` and is never written to synced files or logs.

## Project layout

- `ui/` — Frontend (`index.html`, the unmodified `prototype.html`, `fonts.css`, bundled web fonts in `fonts/`, and the top-bar vortex sprite `vortex-003da.webp`).
- `src-tauri/src/` — Rust backend: `library.rs` (SQLite schema, folder walker, tag reader, palette extraction), `scanner.rs` (background scanner and file watcher), `decode.rs` and `mp4.rs` (Symphonia + Opus decoding and MP4 gapless trimming), `player.rs` (gapless audio thread, resampling, `cpal` output), `playlists.rs` (saved playlists and `.m3u`/`.m3u8` import), `itunes.rs` (iTunes/MusicBee XML import), `discogs.rs` (Discogs API and image client), `media.rs` (Windows SMTC integration), `spectrum.rs` (audio FFT spectrum), `applog.rs`, and `lib.rs` / `main.rs`.
- `src-tauri/examples/probe.rs` — Command-line harness for decoding checks, scan timing, iTunes/M3U imports, and Discogs requests (`.\cargo.ps1 build --release --examples`).
- `tools/` — Python and PowerShell test helpers, synthetic audio/library generators (`make_test_audio.py`, `make_test_library.py`, `make_mp3_oddities.py`, `make_itunes_xml.py`), and WebView2 DevTools automation (`cdp.py` and UI check scripts).
- `docs/` — [DESIGN_INTENT.md](docs/DESIGN_INTENT.md) (original vision, creative choices, and design log), [FEEDBACK_AND_ROADMAP.md](docs/FEEDBACK_AND_ROADMAP.md) (open bugs, improvements, and larger roadmap), [docs/backlog/](docs/backlog/) (46 individual bug, adjustment, design, and question tickets), [docs/studies/](docs/studies/) (9 interactive HTML design studies and assets), and [docs/concept/](docs/concept/) (29 curated sketches and mockups).

## Design and roadmap

See [docs/DESIGN_INTENT.md](docs/DESIGN_INTENT.md) for the design vision, visual references in [docs/concept/](docs/concept/), and creative decisions, [docs/studies/](docs/studies/) for the interactive HTML prototypes, [docs/FEEDBACK_AND_ROADMAP.md](docs/FEEDBACK_AND_ROADMAP.md) for the high-level summary, and [docs/backlog/](docs/backlog/) for the 46 individual backlog tickets.

## Testing and development tools

Run the Rust unit tests:

```powershell
.\cargo.ps1 test --release --lib
```

To drive or inspect the running UI through WebView2's Chrome DevTools Protocol, launch the app with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` and run the scripts in `tools/` (for example `python tools\browse_check.py 9333` or `python tools\wave4_check.py 9333`).

## Known limits

- Playing music with the 3D cover flow on screen uses noticeable CPU (roughly half a desktop core) because every player-bar redraw makes the compositor repaint the 3D covers; pausing stops this work, and minimising reduces it to roughly 3%.
- Opening a person with hundreds of albums draws every record row at once (redraws can take around 20 ms for 500+ albums).
- Local albums carry no full Discogs credit roles yet, so the People lens shows track and featured artists alongside album artists; album artist tags containing "feat." are not split.
- Saved layouts cannot be renamed or deleted from the settings panel yet.
- Symlinks and folder junctions inside music folders are not followed.
- Audio with more than two channels or output devices that do not accept 32-bit float samples stop playback with an error message; consecutive damaged packets are played as silence and stop playback after 50 in a row; free-format MP3s (bitrate index 0) are not read by `lofty` or Symphonia and are listed as unreadable.
- Changing sample rates between consecutive tracks restarts the resampler, introducing a few milliseconds of silence at that transition.
- Two different albums with the same title in one folder merge unless their tags carry distinct MusicBrainz release IDs, and one album split across unrelated folders appears once per folder; nested library folders are refused.
- M4A files without an edit list or `iTunSMPB` play untrimmed, and removing a playlist entry within the last half second before it starts will still let it play because the decoder reads ahead.
- Tag scanning uses all CPU cores in parallel, which has not been tuned for spinning hard drives.

## Fonts

The bundled fonts in `ui/fonts/` are **Grenze Gotisch**, **Eczar**, **Cinzel**, **IBM Plex Mono**, **Lato**, **Fraunces**, and **EB Garamond** (SIL Open Font License 1.1), plus **Ubuntu** (Ubuntu Font Licence 1.0); see [ui/fonts/README.md](ui/fonts/README.md).

## License

- Source code (`src-tauri/`, `ui/index.html`, `ui/prototype.html`, `ui/fonts.css`, `tools/`, build scripts, and documentation text) is licensed under the **GNU General Public License v3.0 or later** ([LICENSE](LICENSE)).
- Original concept art, sketches, visual design assets, and custom icons created by Coucou ([docs/concept/](docs/concept/), [ui/vortex-003da.webp](ui/vortex-003da.webp), and future artwork and 3D assets) are licensed under **Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (CC BY-NC-SA 4.0)** ([LICENSE-ART](LICENSE-ART)).
- Bundled fonts in `ui/fonts/` retain their own licences (SIL Open Font License 1.1 and Ubuntu Font Licence 1.0; see [ui/fonts/README.md](ui/fonts/README.md)).
