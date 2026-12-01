# B02 Starfield study: scroll wheel unreliable at album level

Category: Bug, study

Status: done in the Starfield study (2026-11-27)

Done on 2026-11-27: at album level the album panel, the breadcrumbs, and the ruler lie over the view and swallowed the wheel (24% of the view at 1920x1080); the wheel now zooms from any point of the view, and Firefox's line deltas count like pixels. The album panel's text then scrolls only by its scroll bar.

Where: Starfield study

## His words

- 07:11: "i also really like browsing with scroll wheel but it gets kinda unreliable when you reach album view, where if your mouse pointer gets in a bad place or something it kinda fails"
- 07:11: "not sure if that's really this, but feels like that"

## What to do

Find out what the wheel does at album level depending on where the pointer is (between albums, over a label or line, at the edge) and make zooming in and out by wheel work from any pointer position.
