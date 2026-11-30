# M06 App: People side columns from track and featured artists

Category: Adjustment, app

Status: done 2026-11-27, in 0.5.0

Done on 2026-11-27: the library now reads each track's own artist and the featured artists named in its artist tag ("A feat. B", "A ft B", "A; B") or in a bracket of its title ("(feat. B)"); a person's records include those they are a track or featured artist on, and the side columns show the six people sharing the most of those records (with how many are compilations), Discogs credits included. Album artist tags are not split.

Where: src-tauri/src/library.rs and ui/index.html, People lens (a person's side columns)

## His words

- 09:11 and 09:13 (27 Nov), Browsing study, "A person’s side columns: fill them now, or leave them until Discogs?": "Fill them now from track artists and featured artists", note: "I think we should fill the side columns with whatever information we already have, then if Discogs brings more, use that." Maintainer agreed at 09:11: "oh for sure".

## What to do

Fill a person's side columns now from the track artist and featured-artist tags of the files, and add Discogs credits on top once Discogs matching exists.
