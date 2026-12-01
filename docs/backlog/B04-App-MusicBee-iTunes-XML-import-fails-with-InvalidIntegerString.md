# B04 App: MusicBee iTunes XML import fails with InvalidIntegerString

Category: Bug, app

Status: open

Where: App/src-tauri/src/itunes.rs

## His words

- 21:05 (27 Nov): "also tried to export an xml from MusicBee and then import it but got the following error : > The import failed: read <library-dir>\iTunes Music Library.xml: InvalidIntegerString (offset 28890)"

## What to do

Inspect what `plist` fails to parse as an integer in MusicBee-exported iTunes XML files (for example empty `<integer/>` tags, floats, negative values, or non-numeric strings in integer keys) and handle or report the failing element cleanly.
