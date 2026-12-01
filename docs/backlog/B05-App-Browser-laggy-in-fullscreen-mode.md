# B05 App: browser laggy in fullscreen mode

Category: Bug, app

Status: open

Where: App/ui/index.html

## His words

- 21:28 (27 Nov): "browser also seems kinda laggy in fullscreen mode"

## What to do

Profile fullscreen browser rendering in `App/ui/index.html` (cover flow and grid at fullscreen window size) and reduce compositor/layout cost so scrolling and animation stay responsive.
