# B03 App: turning on grid captions scrolls the selected album out of view

Category: Bug, app

Status: done 2026-11-27, in 0.4.1

Done on 2026-11-27: switching the captions now keeps the selected album (or the first row in view, when it is out of view) at the same place in the grid's view; checked in 0.4.1 with a large test library.

Where: ui/index.html

## His words

- Found by our own test of 0.4.0 on 2026-11-26, not reported by Coucou.

## What to do

Keep the selected album in view (same place on screen where possible) when captions are switched on or off.
