# M09 Top bar study: settings push the player down instead of covering it

Category: Adjustment, study (then the app)

Status: done 2026-11-27, in 0.5.1 (and way D in the Top bar study)

Built in the app as way D: the settings slide down from under the top bar across the window, and the areas and the player bar slide down by the panel's height in the same 0.6 s, so the panel's bottom edge is always where the player begins (measured within 0.02 px in every frame); closing slides everything back up. The gear, the panel's ✕, Esc, and a press outside close it, as the app did before; the content is grouped as in the study and scrolls when taller than the window leaves room for.

Where: ui/index.html (from Top bar study Settings)

## His words

- 10:04 (27 Nov), Top bar study, which way should the settings open: "A · Slide down: A panel slides down from under the top bar over the top of the window."
- 10:04, anything to change in the settings: "I'd like something that looks like the settings slide down but instead making the player move down, i think it's simpler and more elegant."

## What to do

Add this way to the study's Settings tab: the settings panel opens at the top, and the whole player slides down below it to make room, instead of the panel covering the top of the window. Closing slides the player back up. Then build it that way in the app.
