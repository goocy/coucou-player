# D15 Fullscreen browser: the album rises, a play button stays

Category: Design, decided by Coucou

Status: done 2026-11-27, in 0.5.0 (follow-up wishes from 0.5.1 noted)

- 2026-11-27 13:31 to 14:16 UTC (0.5.1 feedback): confirmed fullscreen works nicely and 3s timing feels good; asked for a larger play/pause button (small on a 27" monitor) with previous/next buttons added to the right of it, plus the top-bar lens icons (and possibly the vortex) visible in fullscreen.

Done on 2026-11-27: in the fullscreen browser, picking a record raises the album panel over the covers and it sinks again 3.2 s later (longer while the pointer rests on it); a lone round play/pause button stays in the bottom left corner; up and down move one row in the grid (in and out of fullscreen); the album panel has no fullscreen button any more.

Where: ui/index.html (from Top bar study Fullscreen)

## His words

- 10:04 (27 Nov), Top bar study, the browser in fullscreen: "The album rises: The album panel slides up over the covers when you pick one, and slides away again after a few seconds."
- 10:04, the player bar in fullscreen: "Keep it: Play and pause stay one click away, as Blender’s Ctrl+Space keeps its header."
- 10:04, up and down arrows in the grid: "Move one row: Up and down go to the cover above or below."
- 10:04, anything else: "Not sure about keeping the player in the full screen view but i think it's nice to have at least a play pause button. Maybe we could only have the button show up (no case). I really like the timed album rising feature. And then we could remove full screen option for album panel imho."
- He left the album panel in fullscreen and the grid-size slider unanswered.

## What to do

In the app's fullscreen browser: picking a cover slides the album panel up over the covers, and it slides away again after a few seconds. Keep a play and pause button on screen, alone, without the player's case. Up and down move one row in the grid. Drop fullscreen for the album panel itself, since the rising album replaces it.
