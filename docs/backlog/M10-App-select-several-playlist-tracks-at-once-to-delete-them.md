# M10 App: select several playlist tracks at once to delete them

Category: Feature, app (small)

Status: done 2026-11-27, in 0.5.0

Done on 2026-11-27: Ctrl-click and Shift-click select playlist entries; the Delete key and "Remove" in a right-click menu on an entry take them out; a double click still plays, ✕ and dragging still work. The playlist keeps at least one entry (with every entry selected, the current one stays), and removing the playing entry plays on with the next.

Where: ui/index.html, the playlist

## His words

- 10:47 (27 Nov): "(would also be nice to be able to select multiple tracks at once (to delete) in the playlist)"

## What to do

Let the playlist hold a selection of several tracks: Ctrl-click adds or removes one track, Shift-click selects a range. The Delete key removes the selected tracks. Since he prefers the mouse (09:16, D08), also offer "Remove" in a right-click menu on the selection. Whatever starts playback in the playlist today keeps working.
