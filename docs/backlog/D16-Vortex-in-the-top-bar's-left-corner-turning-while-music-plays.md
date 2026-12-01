# D16 Vortex in the top bar's left corner, turning while music plays

Category: Design, decided by Coucou

Status: done 2026-11-27, in 0.5.1 (follow-up note from 2026-11-27 14:16 UTC)

- 2026-11-27 14:16 UTC (0.5.1 feedback): happy with the vortex, its speed, and the loose start/stop, though he noticed occasional chaos/jitter when it stops and suggested optionally scaling spin speed by track BPM.

Done on 2026-11-27: icon 003da ([../concept/17-vortex-icon-003da.webp](../concept/17-vortex-icon-003da.webp), baked as `ui/vortex-003da.webp`) stands in the top bar's left corner before the lenses (which keep their place); it turns at 25 frames a second while music plays, eases down to a stop in about two seconds on pause, and speeds up smoothly again. Standing still it draws nothing, and while playing its frames land with the player bar's with no measurable added processor cost.

Where: ui/index.html (Top bar study, Vortex tab)

## His words

- 05:48 (27 Nov): "ahah i love the vortex in the corner"
- 10:04, Top bar study, when should the vortex move: "While music plays: It turns while music plays and slows to a stop on pause."
- 10:04, which corner: "Left: Before the lenses."
- 10:04, anything else about the vortex: "Love this!"

## What to do

Put his animated vortex in the app's top bar, in the left corner before the lenses. It turns while music plays and slows smoothly to a stop on pause. The animation follows the icon he picks (003da in his Top bar answers, see Q07).
