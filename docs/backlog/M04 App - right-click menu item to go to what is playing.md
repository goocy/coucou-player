# M04 App: right-click menu item to go to what is playing

Category: Feature, app (small)

Status: done 2026-11-27, in 0.4.1

Done on 2026-11-27: the app had no right-click menu; a right click in the browser now offers "Go to what's playing", which selects the playing album and its song and brings them into view in every lens (a hiding search or filter is taken off, Groups gives way to Art, People opens the artist). Checked in 0.4.1 in nine situations with real clicks.

Where: ui/index.html

## His words

- 22:01 (26 Nov): "ah another feature i'd like is an option to quickly go to the song/album you listen while browsing something else, so i think a link in the mouse right click menu would be nice ?"

## What to do

Add "Go to what's playing" to the browser's right-click menu: it brings the playing album into view and selects it (and the playing song in the album panel), in every lens. Check whether the app already has a context menu there; if not, add one in the app's style.
