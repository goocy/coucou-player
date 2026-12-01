# B01 Starfield study crashes in the Time tunnel

Category: Bug, study

Status: open again since 10:26 on 2026-11-27 (a crash in the Tilted map); initial crash fixes applied 2026-11-27

Done on 2026-11-27 in the Starfield study: the cause was a negative time step in the frame loop when a wheel turn woke it at the library level (the browser stamps the frame before the wheel handler runs), which pushed the zoom level below 0 and asked for a keyframe of level -1; it could strike in every variant. The step is now never negative and the level is asserted to lie within the path; checked by forcing the timing in Chromium and Firefox (the old page gave his exact Firefox message), random walks, and every zoom path of every variant.

- 2026-11-27 (follow-up in the Starfield study): the Tilted map crash was not reproduced as such, since his message has no error text, but testing (random walks of every input in Chromium and Firefox at real, early-stamped, slow, very fast, and paused frame timing and changing window sizes, plus targeted sequences and a drag sweep) found two more ways to crash, in every variant: a click on the ruler or breadcrumb of the level you are at a moment after a wheel turn, or while the level rests or passes within a thousandth above a whole level, left the level outside the path ("Assertion failed: level 2.02… lies within the path"), fixed at its cause in `goTo()`; and in a very wide and short view (1546x250 in the tests), turning the album level far with the drag swung the record behind the camera ("the record pulled forward is in front of the camera"), fixed by hiding the album panel then. Minimizing the window was ruled out. Either could be his crash, and so could an old tab still running the page from before the first fix; his error text, or whether he had reloaded, would settle it.
- 2026-11-27: reopened. At 10:11 the Time tunnel worked for him, but at 10:26 the study crashed again, now in variant A, the Tilted map. No new error text: his forwarded error message could not be read and may be the old screenshot of 05:28. Maintainer answered at 10:36 that he will follow up on it.

Where: Starfield study

## His words

- 05:28: "TypeError: can't access property "albums", MAP.bands[path[0]] is undefined" at buildKF (line 853) from kfGet, evalScene, render, frame.
- 06:48: "seems it only (but everytime) happens with the goofy time tunnel view"
- 10:10: "can i expect a fix of the time tunnel soon or that would only come after next update?"
- 10:11: "it seems to work now" and "you fixed it?"
- 10:12: "time tunnel looks kinda cool too actually"
- 10:26: "ah no it still crashed in tilted map"
- 10:27, maintainer: "I've launched the first round of bugfixes; did you already send an error screenshot?"
- 10:35: "yea?" and "this?" (forwarded attachment)
- 10:36, maintainer: "thanks, I'll follow up on it"

## What to do

Reproduce in variant B (Time tunnel) in Firefox as well as Chromium (the message format is Firefox's), find which path reaches buildKF with an index outside MAP.bands, and fix it at the cause. Check every variant's every zoom path afterwards.

Now: get the Tilted map crash's error text (by asking Coucou), reproduce it on the deployed Starfield study in variant A in Firefox and Chromium, and fix it at the cause. The earlier fix was checked in every variant, so this is either a second cause or a path the checks did not reach.
