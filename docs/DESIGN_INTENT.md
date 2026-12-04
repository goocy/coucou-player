# Design intent and concept archive

This document preserves Coucou's original design concept, sketches, and creative direction from the first week of collaboration (2026-11-21 to 2026-11-28) so anyone working on the player can build directly on top of it.

## Core vision: iTunes, Blender, and Discogs

Coucou summed up the starting idea in one sentence: *"kind of mix between itunes, blender and discogs"*, built around a workspace *"that would work like blender"*.

| Ingredient | What it contributes |
|---|---|
| **iTunes** | Browsing a personal collection as a physical shelf of covers, an opened album with its track list, a queue column, and a transport bar. |
| **Blender** | A window made of resizable, splittable areas where any area has a corner menu to switch what view it shows. |
| **Discogs** | Music organized as a graph of releases, people, roles, labels, and pressings, with track-level credits and featured guests. |

The visual foundation comes from four initial images:

- [Rough sketch](concept/01-rough-sketch.webp) — Nested workspace layout, the five lens concepts (*people*, *art*, *time*, *groups*, *lists*), and the prism-and-rainbow motif connecting a selected cover to the panels below.
- [Sketch 1](concept/02-sketch-1.webp) — Refined panel hierarchy with Blender-style area header buttons.
- [Sketch 2](concept/03-sketch-2.webp) — Violet/aubergine/lime-green/magenta palette, the cover shelf over a galaxy backdrop, the right-edge ruler, and Discogs-style credits and versions panels.
- [Moodboard](concept/04-moodboard.webp) — Old iTunes and Cover Flow references, Discogs release pages, Blender's area model, knowledge panels, genre/music maps, network graphs, and a circuit-board player skin.

## Foundational design choices (2026-11-22)

- **The rainbow pointer belongs to the album panel:** Rising from the album panel's top edge toward the selected cover (*"small detail but kinda important"*), showing that selection flows from the shelf down into the album, credits, and versions panels.
- **Scrollable middle column and artwork-driven colour:** The central column scrolls as one page, and each album's cover artwork drives the interface palette (with the playing album colouring the overall chrome, the viewed album colouring its own panel, and a settings option to lock colours).
- **Personal collection first, Explore separate:** The main shelf shows only what you own (*"an important part of having your own collection is the curation part"*), while a separate Explore mode dims unowned Discogs releases for discovery.
- **Two browsing axes:** Sideways across records (Cover Flow) and into depth through time (a Time Machine-style decade stack, newest decade nearest by default with a direction toggle in settings).
- **Explorer and person-focus mockups:**
  - [Genre map explorer](concept/05-explorer-genre-map.webp) — Genres branching across time from classical, folk, and world roots, highlighting influences on selection.
  - [Tile expand A](concept/06-explorer-expand-a.webp), [Tile expand B](concept/07-explorer-expand-b.webp), and [Person focus](concept/08-explorer-person-focus.webp) — Clicking a person opens their temporal discography with closest credits nearest and closest collaborators around the edges.
  - [Decade perspective 3a](concept/09-explorer-decades-3a.webp), [Selected album callout 3b](concept/10-explorer-callout-3b.webp), and [Grid zoom](concept/11-explorer-grid-zoom.webp) — Perspective rows receding toward the galaxy, a golden callout for the focused album, and zooming into dense cover walls.

## Cover flow, grid, and browsing deliberations (2026-11-24 to 2026-11-27)

- **Cover flow vs cover wall:** Coucou wants a fast, readable middle ground between Cover Flow (fun and tactile, fewer covers visible at once) and a flat grid (fast to scan, less playful), explored in [Cover flow hybrid](concept/12-coverflow-hybrid.webp) and [Cover flow curve](concept/13-coverflow-curve.webp). Sharp covers are preferred over blurred peripheral covers, and grid captions showing album and artist under each cover are marked as important.
- **Browser controls and pointer ideas:** Corner icons for grid size, grid/cover-flow toggle, and fullscreen come from [Corner icons sketch](concept/14-coverflow-corner-icons.webp), while [Cover pointer](concept/15-cover-pointer.webp) and [Cover pointer moved](concept/16-cover-pointer-moved.webp) explore inspecting an album in the lower panel without losing your place in the grid.
- **Sort, group, filters, and settings:**
  - [Sort and group dropdown](concept/21-sort-group-dropdown.webp) — A dedicated browser dropdown for sorting and grouping by Album, Artist, Year, or Date Added, ascending or descending.
  - [Filter system proposal](concept/25-filter-system-proposal.webp) — An outlined filter toggle button that opens a side filter panel alongside a filter breadcrumb sentence, letting you clear all filters to browse the entire library freely or optionally inspect browsing history behind a stopwatch button.
  - **Sliding settings ("car hood"):** Settings slide down from under the top bar and push the workspace and player bar downward, with a drop shadow on the settings zone itself like opening a car hood.
- **Rule — panel text lines up with the dropdowns (2026-12-03):** In every lens, the browser's main text info (Starfield breadcrumbs, Lists column headers, and any future header text) sits on the same row as the panel's dropdown selectors (the editor-type and sort/group buttons), vertically centred with them, never on a separate row below. Headers that label scrolling content stay pinned on that row while the content scrolls underneath (e.g. the Lists column headers, so a column can be re-sorted at any time).
- **Rows fill their panel (2026-12-03):** Cover walls (the Related panel, the browser's grid) widen their covers so each row fills the panel edge to edge as the window is resized, instead of leaving a gap; the browser grid keeps only the room its year ruler needs on the right.

## Visual identity, Vortex icon, 3D shell, and mood fonts (2026-11-24 to 2026-11-28)

- **Working name Vortex and top-bar animation:** Coucou proposed the name **Vortex** and created [Vortex icon 003da](concept/17-vortex-icon-003da.webp) (a white double-note spiral). Because Windows taskbar icons cannot animate, the animated vortex sits in the top-bar corner and spins while music plays, coasting loosely to a stop on pause.
- **Parametric 3D player bar and GPU shaders:** [Player case 3D concept](concept/18-player-case-3d-concept.webp) and [Player case depth profile](concept/19-player-case-depth-blender.webp) show a translucent, rounded player bar with a circular play/pause button flanked by curved oval transport buttons, aimed at real-time GPU shaders driven by each album's colours over an editable blue or purple circuit-board backdrop (never ceramic).
- **Custom 3D lens icons:** Iterations in [Flat lens icons](concept/22-lens-icons-flat.webp), [3D lens icons preview](concept/23-lens-icons-3d-preview.webp), and [Groups icon preview](concept/24-lens-icons-groups-preview.webp) refine the five lens symbols while keeping the colours tied to the active album palette; for the People icon, Coucou is considering a toned-down take on classic MSN Messenger avatars.
- **Mood fonts:** [Emotion fonts sheet](concept/20-emotion-fonts.webp) and the [Mood fonts study](studies/261126-Mood-fonts.html) map seven moods from a music-emotion study (PMC3138530) to bundled free typefaces (`ui/fonts/`), applied as a display flourish with aligned baselines and x-height-matched sizes:
  - **Aggressive:** Grenze Gotisch 700
  - **Complex:** Eczar 500
  - **Inspiring:** Cinzel 400
  - **Intelligent:** IBM Plex Mono 400
  - **Relaxing:** Lato 300
  - **Romantic:** Fraunces 700
  - **Sad:** EB Garamond 400

## Starfield and Galaxy exploration vision (2026-11-25 to 2026-11-27)

- **Favourite direction:** A spiral **Galaxy** with the oldest releases near the core expanding outward toward the present, with **Time Tunnel** as an alternative and a more curved **Tilted Map** (wider toward the present where collections are denser).
- **Axes and interaction:** Genre and style run laterally, time runs into depth, and play count or ratings can map to vertical elevation; distant records glow as stars, scroll wheel zooms, and click-and-drag pans across the map rather than spinning stiffly.
- **Album and artist relations:** Coucou sketched [Starfield album cables 1](concept/26-starfield-album-cables-1.webp), [Starfield album cables 2](concept/27-starfield-album-cables-2.webp), [Tilted map artist guide](concept/28-starfield-artist-tilted-map.webp), and [Galaxy artist guide](concept/29-starfield-artist-galaxy.webp) showing album artwork integrated into the translucent info panel and perpendicular "charging cable" relation lines linking related records.
- **Lightweight galaxy backdrop:** Building cloud-like galaxy shapes from splines and circles (similar to 2D gradient meshes) to keep GPU cost low without shipping third-party space photography.

## Chronological design log (2026-11-21 to 2026-11-28)

- **2026-11-21 – 2026-11-22:** Coucou shared the original rough sketch, sketches 1 and 2, and moodboard describing a cross between iTunes, Blender, and Discogs; after the first interactive HTML prototype he clarified the rainbow pointer attachment, scrollable middle column, artwork-driven colours, curated personal shelf vs Explore, Time Machine depth axis, and Explorer/person-focus mockups.
- **2026-11-23 – 2026-11-24:** Agreed to build a Windows desktop player connected to Discogs; Coucou specified mouse-wheel behavior, double-click to play, browser corner controls, search, tighter genre-disc sizing, iTunes/MusicBee XML stats import, and deliberated on Cover Flow curves, label/genre maps, and the **Vortex** name and animated icon.
- **2026-11-25 – 2026-11-26:** Tested early desktop builds, requested layout presets, breadcrumbs, sliding settings, grid captions, year links, track star ratings, saved playlists, and the sort/group dropdown; chose the seven mood fonts and iterated on 3D lens icons and the translucent 3D player case.
- **2026-11-27:** Tested portable builds and interactive studies; settled fullscreen album-rise behavior, sliding settings pushing the player down, People lens decade grouping and track/featured credits, `Grouping` tag (`City / Label`) for record labels, and delivered a full Starfield/Galaxy review with cable-style relation sketches and an updated spline case file.
- **2026-11-28:** Flagged artist disambiguation and side-project links (e.g. Prince's related bands), asked about matching the desktop app icon to the Vortex icon, and explored toned-down avatar styling for the People lens icon.
