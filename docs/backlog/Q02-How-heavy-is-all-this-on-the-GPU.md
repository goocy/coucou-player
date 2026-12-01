# Q02 How heavy is all this on the GPU

Category: Question to answer (measure)

Status: partly answered

- 2026-11-27: the maintainer answered for the shader prototype at 10:36 (below). His Materials answers (09:33) carry the study's own frame line from his computer: "frame 16.7 ms (p95 16.7) · script 0.0 ms · GPU timer not offered by this browser · 3222×1735 px", so the page held 60 frames a second at that size, but his browser gave no GPU time.
- 2026-11-27: Starfield and Materials measured on RTX 3060 (Chrome 158, 1920x1080 and 3222x1735, at rest and moving) and Intel UHD 630 (Edge 158). On RTX 3060: Materials takes about 0.1 to 0.4 ms of shader time a frame and 1 to 7% of the card at 60 fps, the same at rest as moving; Starfield takes nothing at rest in A and B, otherwise about 1 to 3 ms a frame (6 to 18% at 60 fps). On Intel UHD 630: Materials takes about 3 ms (1920x1080) and 6 to 7 ms (3222x1735) of shader time a frame, holding about 56 fps with the chip 44 to 82% busy; Starfield takes 7 to 25 ms a frame while moving, dropping to 26 to 55 fps with stutter, and nothing at rest in A and B.

Where: Starfield and Materials studies; later the app

## His words

- 06:14: "Also how heavy would all that be GPU use wise ?"

## Maintainer note

- 10:36: "I have a shader prototype; GPU cost is about 1.8ms"
- 10:36: "(so 10% GPU)"

## What to do

Measurements are recorded above for both a dedicated GPU (RTX 3060) and integrated graphics (Intel UHD 630) so GPU budgets stay bounded when bringing Starfield and 3D materials into the app.
