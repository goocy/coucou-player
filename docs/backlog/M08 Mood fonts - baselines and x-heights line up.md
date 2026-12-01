# M08 Mood fonts: baselines and x-heights line up

Category: Adjustment, study and app

Status: open for the app; Mood fonts study updated 2026-11-27 (shared baseline and x-height matching implemented in [../studies/261126 Mood fonts.html](../studies/261126%20Mood%20fonts.html))

Where: [../studies/261126 Mood fonts.html](../studies/261126%20Mood%20fonts.html) (reference implementation); `ui/index.html` (target in the app); `ui/fonts/` and `ui/fonts.css` (all seven chosen mood fonts bundled offline)

## His words

- 09:37 (27 Nov), about option C: "it doesn't help that they don't align on their base and sometimes get really badly unaligned with buttons"
- 09:56, Mood fonts study, anything else: "i think fonts alignment on the baseline is very important, with each others, and with panel selector button bottom too, as for now they don't and it makes the whole thing look amateur. I also think keeping font visual x-heights similar between each other is quite important too."

## Maintainer note

- 09:52: "oh we can fix that"

## Working reference and CSS baseline technique

The complete working reference is in [../studies/261126 Mood fonts.html](../studies/261126%20Mood%20fonts.html) (CSS lines 36–42, 74–96, 123–142; x-height table and `matchSize()` at lines 346–381).

Why baselines jumped before: a standard flex row with `align-items: baseline` aligns the text runs with each other, but the row's shared baseline still shifts up and down whenever a font's ascent/descent metrics change (by up to 11–17 px between moods), and buttons (`align-self: center`) sit independent of that baseline.

The CSS fix tested in both Chromium and Firefox (0.00 px drift across all moods, needing no per-font ascent/descent table):

- Make the row a baseline flex container (`display: flex; align-items: baseline; gap: var(--gap)`) and set `--lb` (how many px below the row's top the baseline sits) and `--gap`.
- Prepend an empty `::before` pseudo-element with `content: ""; align-self: baseline; flex: none; width: 0; height: var(--lb); margin-right: calc(-1 * var(--gap));` — an empty inline/flex box has its baseline at its bottom edge, pinning the line's baseline to `--lb`.
- Give every text element on the row `align-self: baseline; line-height: 0;` so no line-box height pushes the baseline lower than `--lb`, and use `overflow-x: clip; overflow-y: visible;` where needed so tall ascenders or descenders are not clipped vertically while titles still truncate horizontally.
- Align every `24 px` panel button (`.edbtn`) flush onto that same baseline with `align-self: flex-start; height: 24px; margin-top: calc(var(--lb) - 24px);`.

## Measured x-heights and matching sizes

Every font and weight in the study was measured via canvas `measureText` on lowercase `x` (reference: `Grenze Gotisch` Bold `700` at `30 px`, whose x-height is `0.4670 * 30 px = 14.01 px`, corresponding to `100%`). The CSS `ex` unit is unreliable across display fonts (`0.156` for UnifrakturCook and `0.500` for Cinzel vs `0.600` true ink height), so scale sizes explicitly using `Math.round(100 * 0.4670 / xHeightFraction) / 100`:

| Mood | Font and weight | Measured x-height fraction | Matching size | Resulting x-height at 30 px |
|---|---|---|---|---|
| Aggressive | `Grenze Gotisch` `700` | `0.4670` | `100%` | `14.01 px` |
| Complex | `Eczar` `500` | `0.4720` | `99%` | `14.02 px` |
| Inspiring | `Cinzel` `400` | `0.6000` | `78%` | `14.04 px` |
| Intelligent | `IBM Plex Mono` `400` | `0.5160` | `91%` | `14.09 px` |
| Relaxing | `Lato` `300` | `0.4975` | `94%` | `14.03 px` |
| Romantic | `Fraunces` `700` | `0.4770` | `98%` | `14.02 px` |
| Sad | `EB Garamond` `400` | `0.4050` | `115%` | `13.97 px` |

## Targets in `ui/index.html` and scope with `D14`

- **Bundled fonts ready:** All seven chosen mood fonts above (plus `Ubuntu`) are already bundled offline in `ui/fonts/` and declared in `ui/fonts.css`.
- **Elements to align in `ui/index.html`:** Top bar (`#top` and `#modename` aligned to the bottom of the 34 px `.mode` lens icons), panel headers (`.head`, `.head .ttl`, and `.edbtn`), album header (`.area.ed-album .head` with `.ttl`, `.art`, `.qadd`, and `.yr`), cover-flow label (`.covlabel`), and grid group headings (`.ghead`).
- **How `M08` relates to `D14`:** `M08` can implement the shared-baseline layout in `ui/index.html` immediately (fixing `.edbtn`, `.ttl`, `.art`, `.qadd`, `.yr`, and `#modename` alignment today) and add the x-height scale mapping/CSS variables so mood-font rendering (`D14`) slots straight in without baseline jumps or size mismatches.
