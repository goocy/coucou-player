# Feedback status and roadmap

This document summarizes what has already been built through version `0.5.1` and the open bugs, UI refinements, and larger design features collected from testing and design reviews. For individual ticket notes and Coucou's exact feedback quotes, see [backlog/](backlog/).

## Already built (through v0.5.1)

- **Core library and playback:** Recursive folder scanner with background watching (`notify`), cover palette extraction in Rust, SQLite storage, gapless multi-format decoding (MP3, FLAC, Vorbis, Opus, WAV, AAC/MP4 with encoder delay/padding trimming), and Windows media key / SMTC integration.
- **Browser and lenses:** Art lens with 3D cover flow, flat cover grid, size slider, persistent captions, and sort/group dropdown (Album, Artist, Year, Date Added); Time decade stack with year link from the album panel; Groups genre circles scaled by square root of size; People view with track and featured credits, decade grouping for long careers, and compilation/unknown buckets placed at the end; Lists sortable track table.
- **Navigation and layouts:** Global top-bar search, right-hand ruler in cover flow and grid, "Go to what's playing" in the browser context menu, fullscreen browser mode with rising album panel and standalone play/pause button, four built-in layout presets (Classic, Browse, Listen, Gallery), custom saved layouts, and sliding settings panel that pushes the workspace down.
- **Playlists, stats, and Discogs:** Drag-to-reorder queue with Ctrl/Shift multi-select removal, saved SQLite playlists, read-only `.m3u`/`.m3u8` import, MusicBee / iTunes XML stats import, half-star local ratings, `LABEL` / `PUBLISHER` / `CATALOGNUMBER` tag reading, animated Vortex corner icon, portable single-executable builds, and native Discogs client with personal token rate-limiting.

## Open bugs

- **MusicBee XML import error (`InvalidIntegerString`):** Importing a MusicBee-exported `iTunes Music Library.xml` fails on some libraries with `InvalidIntegerString` in `src-tauri/src/itunes.rs`; inspect what XML values MusicBee emits for integer fields and handle or report them cleanly.
- **Fullscreen browser lag:** The browser view feels laggy when expanded to fullscreen on large collections.
- **Column scroll freeze:** Switching the browser panel to column scroll can stall the UI and nearly freeze the system.
- **Vortex stop jitter:** The top-bar Vortex icon occasionally shows uneven jitter as it decelerates to a stop on pause.

## Short-term UI and playback improvements

- **Fullscreen controls:** Make the fullscreen play/pause button larger for big monitors, add previous and next track buttons beside it, and expose the top-bar lens icons (and optionally the Vortex icon) in fullscreen mode.
- **Album panel track multi-select:** Allow Ctrl-click and Shift-click selection on tracks inside the album panel so `+ playlist` adds only the selected tracks when any are selected, or the whole album when none are.
- **Global "Go to what's playing":** Make the "Go to what's playing" right-click menu item available from any workspace panel, not only the browser.
- **Settings panel shadow:** Apply the drop shadow inside/onto the sliding settings panel ("car hood" look) instead of casting it onto the rest of the player.
- **Layout presets consistency:** Review playlist column placement across built-in presets (such as aligning left/right consistency with Browse).
- **Star rating interaction:** Decide whether star ratings should snap to 5 discrete whole stars instead of half-star positions, or adjust visual feedback so steps read clearly.
- **Record labels from `Grouping` tag:** Fall back to reading `Grouping` (`TIT1` / `GROUPING`) when standard label tags are missing, parsing `City / Label` pairs (for example `Paris / Mercury (France)`).
- **Desktop app icon and naming:** Replace the placeholder application icon in `src-tauri/icons/` with the chosen Vortex icon and finalize the app name (`Coucou player` vs `Vortex`).
- **BPM-linked Vortex speed (optional):** Optionally scale the Vortex spin rate to the playing track's BPM.

## People lens and metadata improvements

- **Artist name disambiguation:** Prevent colliding names (for example a modern rapper vs a 1970s band with the same name) from merging or cross-linking once Discogs active years or release contexts are available.
- **Artist tag variant normalization:** Handle minor spacing or casing variations (such as `Britney Spears` vs `Britneyspears`) cleanly or allow user-merged aliases.
- **Bands and side projects:** Link an artist's bands and side projects in the People view's related-artists columns when Discogs artist relationships are available.
- **Organic album flow in person focus:** Explore centering album rows and deflecting them smoothly around the artist portrait while scrolling vertically.
- **People card visuals:** Decide between artist photos (fetched via Discogs with album cover fallback) and clean initials for People cards.

## Larger design and feature directions

- **Starfield and Galaxy view:** Build a dedicated spatial exploration view (expanding Galaxy as the primary mode, with curved Tilted Map and Time Tunnel refinements), featuring click-and-drag panning, relaxed non-stretched Genre/Style/Artist zoom steps, smoother camera paths, glowing distant stars, perpendicular cable-style relation lines on the album card, and a lightweight spline/circle cloud galaxy backdrop.
- **Unified filter panel, breadcrumbs, and browsing history:** Replace single-click filter replacement with an expandable filter drawer + active filter breadcrumb trail, plus an optional stopwatch browsing history view.
- **Custom 3D lens icons:** Integrate Coucou's finished top-bar lens icons (including the avatar-inspired People icon direction) styled to match the active album palette.
- **Parametric spline player bar and GPU shaders:** Replace the flat CSS transport bar with a parametric spline 3D shell and real-time GPU materials/shaders that adapt cleanly across window widths over an editable blue/purple circuit-board backdrop.
- **Mood fonts:** Apply the seven bundled mood typefaces (Grenze Gotisch 700, Eczar 500, Cinzel 400, IBM Plex Mono 400, Lato 300, Fraunces 700, EB Garamond 400) as display flourishes with aligned baselines and x-heights.
- **Discogs library matching, Explore mode, and tag editing:** Match local albums to Discogs releases to unlock full credits, pressings, and dimmed Explore browsing; settle whether tag edits stay in the local database or write back to files with per-album undo.
- **Offline similarity recommendations and optional local feature-usage telemetry.**
