# M17 App: read record labels from Grouping tag including City slash Label format

Category: Adjustment, app

Status: open

Where: App/src-tauri/src/library.rs

## His words

- 17:37 (27 Nov, Starfield study answers Q7): "Answer: Grouping — Comment: a chunk of my old mp3s have a double setting in grouping field : City / Label (ex: Paris / Mercury (France))"

## What to do

In `App/src-tauri/src/library.rs`, fall back to the `Grouping` tag (`TIT1` / `©grp` / `GROUPING`) when standard label tags (`LABEL` / `TPUB` / `PUBLISHER` / `ORGANIZATION`) are absent, and parse `City / Label` values when present.
