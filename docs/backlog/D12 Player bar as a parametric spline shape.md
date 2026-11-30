# D12 Player bar as a parametric spline shape

Category: Design, larger feature

Status: in progress

- 2026-11-27: worked on in the Vortex surface study: the player bar ("panel", Coucou's 3D case) becomes a fully parametric shape built from splines, so it can follow any window width and any button layout. Coucou's model files arrived at 10:56 for it.
- 2026-11-27: Bezier curves fitted to his Blender model: outlines within 0.2 mm, depth profiles within about 0.1 mm. The study's player bar is now drawn from them: the curves keep his shape in the centre and at both ends and only the plain stretch follows the window width, the bar is baked on the graphics card once per layout (a few ms), and a frame costs 1 to 5 ms at 2x oversampling. Compared with his renders of 25 November, the case's whole top edge now takes his plate's rolled edge; his buttons stay as flat as the Blender model, while his renders show rounder glass domes.
- 2026-11-27: paused here until Coucou sends a curve-based model (the renders show "a single, continuous and smoothly rounded shape", the fitted prototype "an overlay of two or three different shapes"). In the study, the shaded material is now only on the player panel and the main background: the panel and its buttons in the album's contrast colour, the progress slot and the background in its main colour; every bevel without a model behind it is gone, and all other panels are flat in the same two colours.
- 2026-11-27: one more pass from his latest renders (the depth views of 27 Nov 10:42 and 10:45 supersede those of 25 Nov): the case and the plate are now one continuous panel. In this pass the plate is the upper body (its top 5 to 6 mm above the case's), so the panel is drawn as one column profile, the top and bottom of both outlines joined and smoothed along x, which makes the plate's ends step down to the case in one S-curve as at 10:42; the top edge rolls back in one piece into the hump, the buttons sit in cups with his cup profile, and the slot is one groove. The forward swell around the play button (2.5 mm) is a reading of the 10:45 render, not a measurement. Still waiting for his curve-based model.
- 2026-11-30 (from chat 2026-11-27 13:15 to 20:52 UTC): Coucou worked further on a spline case and sent an updated 3D model, noting boolean shading artifacts and asking whether that breaks JavaScript conversion.

Where: Vortex surface study; Materials study (tabs A and C); depth reference [../concept/19-player-case-depth-blender.webp](../concept/19-player-case-depth-blender.webp).

## The exchange (27 Nov)

- 10:38, maintainer: "oh before you go, could you give me the heightmap of the UI panel?"
- 10:38, maintainer: "it's not in the .blend file"
- 10:39: "hmm, not sure how i can export that ? or what that would look like actually"
- 10:39: "oh like z-depth of the thing?"
- 10:39: "hmm i think i see"
- 10:40, maintainer: "yeah you might have hand-painted that?" and "I'm not  sure"
- 10:40: "like for the case?"
- 10:41: "i think you want to see the depth of polygonal modeling i made"
- 10:42: "like this?" with a Blender render of the case: the play button in a round recess, a smaller next button, a round area at the left, and a red line he drew across it marked "depth" to show the profile ([../concept/19-player-case-depth-blender.webp](../concept/19-player-case-depth-blender.webp)).
- 10:43: "this one is kinda flat"
- 10:43: noted that his earlier 3D version had a better upper part, though without side buttons
- 10:45: shared a wireframe of that earlier 3D model: the upper edge swells up around the play button, which sits in a ring with a diamond-shaped play sign.
- 10:45: "so not sure which one you'd prefer"
- 10:46: "if thats what you want"
- 10:53, maintainer: "oh you have a polygonal model! nevermind my question then"
- 10:54: "ah but would that be better to have a heightmap ?"
- 10:54, maintainer: "no no polygonal is better"
- 10:55, maintainer: "I think I want to move towards splines"
- 10:55: offered his 3D model files; maintainer: "yesss"
- 10:55: "ah yeah procedural would be better i think"
- 10:56: "i think those are the latest", sending the updated 3D model files
- 10:57: "maybe i could look more into blender's geometry nodes"
- 10:57: "there would probably be some learning curve tho"
- 10:58: "i fiddled a bit with those in other projects"

## His Materials answers about the shell (09:33, 27 Nov)

- Button shapes (tab A, no option ticked): "I' think i'd really like play/pause in a circle but backward/forward in slightly incurved ovals following the circle play pause direction one." The page was set to "In ovals" when he copied.
- Narrow windows (tab C): "Nine-slice: one exported image, cut into pieces (ends and centre piece stay as rendered, only the plain parts stretch)", comment: "One issue i see though is the album panel popping up a bit ungraviously behind the buttons."
- Anything else: "the aliasing on the buttons feels a bit too crispy imho but not sure how much smoothing is possible/wanted."

## What to do

Build the shell from splines with parameters for width, height, the upper edge's swell and the button recesses. He finds the upper part better in his earlier 3D model, and only the Blender model has the side buttons, so the two together are the starting point. Give play and pause a circle, and back and forward ovals that curve slightly around it. For narrow windows he chose nine-slice; a parametric shape gives the same result (ends and button area kept, only the plain parts stretch), so check his worry with it: the album panel must not pop up behind the buttons. Smooth the edges of the buttons so they are less crisp. His offer to learn Blender's geometry nodes would let him shape the bar himself with the same kind of parameters; tell him whether that helps once the spline version stands. The surface's material is in D13.
