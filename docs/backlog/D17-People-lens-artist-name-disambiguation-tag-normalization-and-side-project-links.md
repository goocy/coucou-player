# D17 People lens: artist name disambiguation, tag normalization, and side-project links

Category: Design, app

Status: open

Where: App/src-tauri/src/library.rs; App/ui/index.html

## His words

- 14:16 (27 Nov): "The peoples on the side are kinda good actually - Although there's some mismatches - I noticed Tyler The Creator had Can the German 70's krautrock band when they probably have done nothing together and just have Can as another rapper name - maybe could be improved looking for data name on discogs like period of activity or if there's other related artists ? The only other problem i could see so far is Britney Spears and next artist Britneyspears cause i have her Greatest hits named her like that lol"
- 07:59 (28 Nov): "found a case where related artists could be better (Prince's other bands)"

## What to do

Avoid false artist name collisions (such as "Can") when Discogs data gives active years or release contexts, normalize whitespace differences when grouping obvious tag variants (or let users merge aliases), and link an artist's bands and side projects in the People view once Discogs artist relations are fetched.
