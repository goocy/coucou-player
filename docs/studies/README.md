# Interactive design studies

Self-contained HTML design prototypes exploring layout, browsing, navigation, materials, typography, and the parametric player bar.

## Opening the studies

Serve the folder locally (required for the studies that load assets from `261126 Materials assets/`, `261126 Top bar assets/`, or `261127 Vortex surface assets/`):

```powershell
python -m http.server 8791 --bind 127.0.0.1 --directory docs/studies
```

Note that `261126-Mood-fonts.html` loads its full comparison shortlist of 29 Google Fonts online when viewing alternative typefaces, whereas the 7 chosen mood fonts in `D14` / `M08` are bundled offline in [../../ui/fonts/](../../ui/fonts/).

## Index

- `261125-Cover-curve.html` — Cover flow curvature, density-adaptive tilt, and dial experiments.
- `261125-Library-maps.html` — Early genre/artist network, starfield, and record-label shelf experiments.
- `261126-Browsing.html` — Multi-filter drawer, breadcrumbs, stopwatch history, and People lens options (`D08`, `D09`, `D10`, `M01`, `M05`–`M07`, `Q05`).
- `261126-Materials.html` — Translucent 3D case, button shapes, Vortex matcap shader, and circuit-board backdrop (`D12`, `D13`).
- `261126-Mood-fonts.html` — Seven-mood typography, shared-baseline alignment CSS, and canvas-measured x-height matching (`D14`, `M08`).
- `261126-Starfield.html` — Tilted map, Time tunnel, and spiral Galaxy 3D exploration (`B01`, `B02`, `D02`–`D05`, `D19`, `M03`, `Q02`, `Q03`).
- `261126-Top-bar.html` — Layout presets, sliding settings ("push the player down"), fullscreen behavior, and animated Vortex corner icon (`D01`, `D15`, `D16`, `M02`, `M09`, `Q07`).
- `261127-Vortex-material.html` — Real-time shader study of the Vortex material.
- `261127-Vortex-surface.html` — Parametric spline player bar fitted from Blender curves (`D12`), using `261127 Vortex surface assets/`.
- `261201-Shell-and-materials.html` — Combined Materials study look (frosted translucent album-tinted shell, green `#1d5a4a` circuit board, Vortex Shader A buttons) + Vortex Surface lighting on the procedural glTF shell (`D12`, `D13`).
