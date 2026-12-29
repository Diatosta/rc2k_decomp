# Editor changes

*Category: [Modding](Modding)*

What the stage editor, the join editor (a mode of the stage editor that the mod `connected` brings) and the
connected rally's road builder can do, one line a feature, each with the place in the manual that says how.
The original game has no editor: all of it is new. What changed in play is on
[Differences from the original](Differences-from-the-original); what changed for a mod's files and programs is on
[Changes for mod makers](Mod-changes).

## Opening, views and windows

- **A stage opens on its own** with a free camera and no race, from the options' advanced page; the list opens on the stage opened last and lists the mods' stages and their editor modes: [Opening it](Stage-editor#opening-it).
- **Views along an axis** with no perspective, as Blender's keypad views, and a **second view** (F3): [Views along an axis](Stage-editor#views-along-an-axis), [The second view](Stage-editor#the-second-view).
- **The whole stage** from above (M) and a small **map window** (Shift+M): [The whole stage](Stage-editor#the-whole-stage).
- **Reference pictures** on the six sides or standing in the scene, kept on your machine and never in a mod: [Reference pictures](Stage-editor#reference-pictures).
- **A work light** (Alt+L) that lights a dark stage for the work only: [The work light](Stage-editor#the-work-light).
- **The car can be put anywhere** (P) to see the stage from it: [Placing the car](Stage-editor#placing-the-car).
- **A tool shelf** with Save, Undo and Redo always in sight and groups that fold; an **Item panel** with a pinned header, tabs for a line and the build's status at its top: [The windows](Stage-editor-windows#the-windows).
- **The Item panel's first rows stay in their places** whatever is chosen (the build status, what is chosen, what is open, the tool's action row and its own row), and what comes and goes (a junction offer, attachments, build warnings) is at its foot, so no button slips from under the mouse; a line just begun asks for its next point in the plain colour: [The item panel](Stage-editor-windows#the-item-panel).
- **Side panels keep their share of the display** (at most a third each) and their sides on another display; the steps strip is laid between them, and Stage details opens under it, whole on the display: [Where the windows stand](Stage-editor-windows#where-the-windows-stand).
- **The texture browser starts closed** at a first run, so the view's lower part is free; the tour waits for the New stage form, and the shelf's "Deleted (n)" is always in its place: [The texture browser](Stage-editor-objects-and-pictures#the-texture-browser), [The first-run tour](Stage-editor-windows#the-first-run-tour).
- **Windows that do not cover each other** and come back as they were left; **workspaces** put a whole layout on with one key; the interface can be larger, smaller or compact: [Where the windows stand](Stage-editor-windows#where-the-windows-stand), [Workspaces](Stage-editor-windows#workspaces), [Size of the interface](Stage-editor-windows#size-of-the-interface-and-compact-mode).
- **An outliner** (F4) lists everything you made: [The outliner](Stage-editor-windows#the-outliner).
- **A command palette** (Ctrl+Space) and a **right-click menu** with favourites, on the selection and on a line: [The command palette and the right-click menu](Stage-editor-windows#the-command-palette-and-the-right-click-menu).
- **A help window** (F1) with a search and every command written up; a tip on every setting: [How to](Stage-editor#how-to).
- **A first-run tour**, a **next-step strip** and a **test drive** (F9) that races the stage and comes back: [The first-run tour](Stage-editor-windows#the-first-run-tour), [The next-step strip](Stage-editor-windows#the-next-step-strip), [Test drive](Stage-editor-windows#test-drive).
- **A history of what the editor said**; a refusal shows beside the mouse: [The shelf, the status bar and the rest](Stage-editor-windows#the-shelf-the-status-bar-and-the-rest).
- **One undo timeline** for every tool: [Blender-style keys](Stage-editor-windows#blender-style-keys).
- **Undo and redo name the change of a line** ("undone: Road line 1: section started at point 6"): [Blender-style keys](Stage-editor-windows#blender-style-keys).
- **One word, Delete**, for what goes for good; Hide (H, Alt+H shows all again) for what is only not shown: [Deleting faces](Stage-editor#deleting-faces), [Every command](Stage-editor-windows#every-command).
- **A gamepad** flies the camera and picks with a cursor at the screen's centre: [Gamepad](Stage-editor#gamepad).
- **The undo history survives a test drive**, with the picks, the tool and the view: [Test drive](Stage-editor-windows#test-drive).

## Picking and changing faces

- **Faces and corners are picked** with a click, a box or Alt+click (the next face under the cursor); hidden and deleted faces are skipped; picks of any number stay through an edit: [Picking](Stage-editor#picking).
- **Faces are deleted and put back**, several at once: [Deleting faces](Stage-editor#deleting-faces).
- **Move (G), turn (R) and scale (S)** about the selection's middle, along an axis with X, Y or Z, by a typed number: [Moving](Stage-editor#moving), [Turning and scaling](Stage-editor#turning-and-scaling).
- **The knife** (Shift+K) cuts faces into the simplest pieces: [Cutting faces: the knife](Stage-editor#cutting-faces-the-knife).
- **Split faces off, extrude an edge, duplicate faces**: [Splitting, extruding and duplicating faces](Stage-editor#splitting-extruding-and-duplicating-faces).
- **New faces and walls** from clicked corners, joined to the corners they meet: [Adding faces](Stage-editor#adding-faces).
- **Corners merged**: any number at once, two rows in pairs, or a strip of faces collapsed in one step: [Merging corners](Stage-editor-windows#merging-corners), [Merging in pairs and collapsing a strip](Stage-editor-windows#merging-in-pairs-and-collapsing-a-strip).
- **Collision follows the moved geometry**: [Collision follows the moved geometry](Stage-editor#collision-follows-the-moved-geometry).

## The ground

- **A Sculpt tool** raises and lowers the ground within a circle, with a choice of curves, and adds bumps: [Sculpting the ground](Stage-editor#sculpting-the-ground).
- **Land face size** makes the land finer for sculpting, down to 1 m: [Land face size](Stage-editor-roads#land-face-size).

## Objects, painting and textures

- **New objects** from a window with a picture of every object of the game and of the mods, with a ghost where the object will stand: [New objects](Stage-editor-objects-and-pictures#new-objects).
- **Objects are picked by their drawn shape**, turned, leant and sized: [New objects](Stage-editor-objects-and-pictures#new-objects).
- **Paint mode and an eyedropper**, with a brush from 1 cm to 100 m, or the face under the mouse alone: [Painting and the eyedropper](Stage-editor-objects-and-pictures#painting-and-the-eyedropper).
- **A texture browser** docked under the view, with lists for grass and trees, the stage's name beside its number, and what a texture's draw kind does: [The texture browser](Stage-editor-objects-and-pictures#the-texture-browser).
- **The picture on a face** is laid, turned, repeated and laid from above; a **second picture over a face's own** has an opacity at each corner: [The picture on a face](Stage-editor-objects-and-pictures#the-picture-on-a-face).
- **Light shafts** and the light at a face's corners: [Light shafts](Stage-editor-objects-and-pictures#light-shafts).
- **More than 256 textures** on a stage, and pictures brought from other stages and from mods: [More than 256 textures](Stage-editor-objects-and-pictures#more-than-256-textures).
- **Animated textures move** in the editor as in the race: [The texture browser](Stage-editor-objects-and-pictures#the-texture-browser).

## Lines: walls, fences, poles and streams

- **The Lines tool** lays a line of points; Apply builds along it, replaces what the line made before and keeps hand work: [Lines](Stage-editor-lines#lines).
- **Walls, fences, stands and tree walls**, thin or thick, with separate side and top pictures; a thick wall stops the car at its faces: [Lines](Stage-editor-lines#lines).
- **Wall looks chosen by picture**: presets, the walls of every stage of the game read from your install (each look once), and the whole wall as one picture whose columns and layers are clicked and changed: [Lines](Stage-editor-lines#lines).
- **A wall snaps to the ground's corners**, for the whole line or point by point, and follows the ground's edges without cutting the ground: [Lines](Stage-editor-lines#lines).
- **A tied line is cut only where its side is open**, runs once round its road's own square corners, and stops where a junction's corner begins to turn, or **goes round the corners**, meeting the line tied to the other road in the corner's middle: [Along the road](Stage-editor-lines#along-the-road).
- **A wall or a row of poles tied to a road**, on one side or both, for a stretch or the whole road; its start, end and distance are dragged by the green circles with their metres shown (or the line's own points near an end, or G), a Go to button for each end, Start/End the line here on the right-click menu: [Lines](Stage-editor-lines#lines).
- **A wall's end is attached to another wall's end**, a tied one's at a junction's opening too, and stays on it with no gap whatever moves that line: [Attaching a wall's end to another wall](Stage-editor-lines#attaching-a-walls-end-to-another-wall).
- **A wall line made from picked faces**, and a wall copied: [Lines](Stage-editor-lines#lines).
- **Rows of objects** (poles) along a line: [Lines](Stage-editor-lines#lines).
- **Streams**: a bed, banks and water with pictures of their own, passing under a road as a small bridge: [The stream line](Stage-editor-lines#the-stream-line).
- **Presets a mod ships** for walls, roads and streams: [Presets a mod ships](Stage-editor-lines#presets-a-mod-ships).
- **Lines are grabbed (G), joined and reversed**, and a right-click menu is the line's own: [Lines](Stage-editor-lines#lines).
- **New line buttons** (Road, Wall, Poles, Stream) start a line at the next click, wherever it lands: [Laying and editing a line](Stage-editor-lines#laying-and-editing-a-line).
- **A new wall snaps on new land**: its reach is the size of the land's faces, and a point with no corner in reach is laid where it is: [Solid walls and the ground under them](Stage-editor-lines#solid-walls-and-the-ground-under-them).
- **Deleting a wall or stream line puts back the ground it cut**, in whatever order lines are deleted; a cut face with a piece edited by hand stays away with its pieces: [Solid walls and the ground under them](Stage-editor-lines#solid-walls-and-the-ground-under-them).
- **Lines keep to the land**: a wall's or a line's foot never stands on a block's top (a thick wall's, a closed road's bar), so a hedge meeting a barrier stays on the ground: [the foot follows the ground](Stage-editor-lines#solid-walls-and-the-ground-under-them).

## Roads

- **A road line lays a new stage's road**: the road, its verges and ground, the route, the gates, the replay cameras and the map: [The road line](Stage-editor-roads#the-road-line).
- **The road ends where you drew it**; the start and the finish can be placed by hand, and the race direction reversed: [The road line](Stage-editor-roads#the-road-line).
- **Bends with a radius**: [Bends: the bend radius](Stage-editor-roads#bends-the-bend-radius).
- **Heights**: a road climbs and dips between points with fixed heights, as a bump or a slope, shown at the height it will be built at: [Heights](Stage-editor-roads#heights).
- **The land beside the roads** is one surface with them, set for each section and each side: following the road, or set to a height for cuttings and embankments: [The land beside the roads](Stage-editor-roads#the-land-beside-the-roads), [A side set to a height](Stage-editor-roads#a-side-set-to-a-height).
- **Roads as narrow as 1 m**, for paths and tracks; a main road under 4 m is built with a warning: [Narrow roads](Stage-editor-roads#settings-and-limits-of-a-road-line).
- **Sections**: the road's width, looks, sidewalks and kerbs change along the line; sidewalks differ by side: [Sections](Stage-editor-roads#sections-the-road-changing-along-the-line), [Sides differ](Stage-editor-roads#sides-differ).
- **A change of picture can blend** over a length each section sets: [Blending a change of picture](Stage-editor-roads#blending-a-change-of-picture).
- **A run of pictures along the road**, and **road presets**, with the road looks of every stage of the game: [A run of pictures along the road](Stage-editor-roads#a-run-of-pictures-along-the-road-the-road-run-band), [Road presets](Stage-editor-roads#road-presets).
- **Pictures lie along the road** and can be turned; a picture over the road, the verge, the sidewalk and the ground fades: [Picture turn](Stage-editor-roads#how-the-pictures-lie-against-the-road-picture-turn), [A picture over the road](Stage-editor-roads#a-picture-over-the-road-the-verge-the-sidewalk-and-the-ground-and-how-it-fades).
- **Fords**: the road dips under water: [Fords](Stage-editor-roads#fords-the-road-dipping-under-water).
- **A preview** of the road before Apply; a road that cannot be made says where, and a road with a flaw is built with the flaw ringed: [The preview](Stage-editor-roads#the-preview), [Where a refusal is](Stage-editor-roads#where-a-refusal-is), [Warnings](Stage-editor-roads#warnings-a-build-with-a-flaw-is-built-and-told-where).
- **Apply keeps hand work**, can be undone, and builds the other lines again in the same step; the stage can be laid again from its lines: [Hand work kept by Apply](Stage-editor-roads#hand-work-kept-by-apply), [Lay the stage again from the lines](Stage-editor-roads#lay-the-stage-again-from-the-lines).
- **Apply makes the whole new stage beside the editor**: no long frame, the step shown, Escape stops any of it: [What Apply does, and undo](Stage-editor-roads#what-apply-does-and-undo).
- **A point's numbers in a box beside it** (F2): [The box at the chosen point](Stage-editor-roads#the-box-at-the-chosen-point).

## Junctions

- **Secondary roads** start from a point of a road; a stage has one main road and any number of others: [A side road from a point](Stage-editor-junctions#a-side-road-from-a-point), [Secondary roads and junctions](Stage-editor-junctions#secondary-roads-and-junctions).
- **T junctions, forks, crossroads and square corners** from a palette, on straight and curved roads, close together, at any height and on a slope: [The Junctions palette](Stage-editor-junctions#the-junctions-palette), [Junctions close together](Stage-editor-junctions#junctions-close-together), [A junction on a slope](Stage-editor-junctions#a-junction-on-a-slope).
- **Every junction is one middle piece the roads end at**, of the surface and picture most of its roads have, with no step or seam: [How a junction is laid](Stage-editor-junctions#how-a-junction-is-laid).
- **Grass, dirt or a line drawn along a road picture's sides** goes round a junction's corners instead of across a side road's mouth: [Roads with an edge drawn in their picture](Stage-editor-junctions#roads-with-an-edge-drawn-in-their-picture).
- **Kerbs and sidewalks turn the corner** by a kerb radius each end sets: [Kerb radius and junction blend](Stage-editor-junctions#kerb-radius-and-junction-blend-per-end).
- **Two lines are joined**, and a road's end is attached to another road and follows it: [Joining two lines](Stage-editor-junctions#joining-two-lines), [Attaching a road's end to another road](Stage-editor-junctions#attaching-a-roads-end-to-another-road).
- **Which road runs through a junction** can be chosen: [Which road runs through a junction](Stage-editor-junctions#which-road-runs-through-a-junction).
- **A road closed to cars**: the game's Road Closed barrier across a side road near where it meets another (one straight bar from wall to wall with one board), made with the road at every Apply, stopping cars without cutting the road: [A road closed to cars](Stage-editor-junctions#a-road-closed-to-cars).
- **A new road started beside another** is offered that road's junction (T, Fork, Crossroads): [A new road started beside another](Stage-editor-junctions#a-new-road-started-beside-another).
- **Evenly shaped faces** round a junction, and no picture drawn out over a sliver: [How a junction is laid](Junction-laying).

## Saving, new stages, maps, sections, pace notes

- **A stage of a refused mod can be opened to be repaired**, from the mod's page or the stage list ("repair ..."): a window names each fault and goes to it, until the mod is right: [Repairing a stage of a refused mod](Stage-editor-stages#repairing-a-stage-of-a-refused-mod).
- **Save writes into a mod**: an edit list for a stage of the game, the whole course for a mod's stage; it says which mod it went into and asks before writing into one you did not make: [Saving](Stage-editor-stages#saving).
- **A mod stage is saved in the background**, the editor usable meanwhile, and the undo history is kept through every save: [Saving](Stage-editor-stages#saving).
- **A save says what it wrote**: a stage written whose sections or pace notes failed names that part as not saved, and only it stays unsaved; a refused save leaves no empty folder: [Saving](Stage-editor-stages#saving).
- **Typed Stage details count as unsaved**, with the mark and the question on closing: [Stage details](Stage-editor-stages#stage-details).
- **A test drive saves only a stage with something unsaved**: [Test drive](Stage-editor-windows#test-drive).
- **The game's own course format** unless something needs the extended one; a Format line says which and why: [Saving](Stage-editor-stages#saving).
- **New stages**: flat ground with a straight road, or a copy of a stage, with a form that lists the mods; **New mod...** makes the mod: [New stages](Stage-editor-stages#new-stages).
- **Stage details**: the stage's description, figures, computer drivers' times and arcade clock; **Time the stage** has the game's own driver drive it: [Stage details](Stage-editor-stages#stage-details).
- **Time the stage tells a class slower than the next** and where the driver lost the time, and fills nothing until you keep the times: [Time the stage](Stage-editor-stages#time-the-stage).
- **The stage's map** is made from the stage, one map for the stage page and the race: [The stage's map](Stage-editor-stages#the-stages-map).
- **Sections**: look and weather along a stage, shown live: [Sections](Stage-editor-stages#sections-look-and-weather-along-a-stage).
- **Pace notes**: a window that lists, places and plays the co-driver's calls, and suggests them from the road: [Pace notes](Stage-editor-stages#pace-notes).
- **Delete the notes before the start**, together and as one undo step, when the start line was moved: [Pace notes](Stage-editor-stages#pace-notes).
- **A Rallies window** puts a stage in a rally and sets its arcade level's clock: [Rallies](Stage-editor-windows#rallies).

## Checking the stage

- **Gaps in red**, slits included: [Gaps](Stage-editor-windows#gaps).
- **Faces lying on each other**: [Overlaps](Stage-editor-windows#overlaps).
- **The road network** overlay: [Road network](Stage-editor-windows#road-network).
- **Corners at one place**: [Corners at one place](Stage-editor-windows#corners-at-one-place).

## Mod modes and the join editor

- **A mod's program can add a mode** to the editor, opened on a course its program builds, with its own tool, commands, panel section and overlays: [Editor modes](Program-editor-modes).
- **The join editor** is such a mode: it changes a connected drive's joins and keeps each change as an entry of a document (it merges up to 12 places at once): [The connected rally's join editor](Connected-join-editor).
- **The join editor's "... here" commands say where the entry went**: with nothing picked they work from where the camera is: [The connected rally's join editor](Connected-join-editor).
- **The editor's own tools work in a mode**: picking, moving, the knife, paint, the Lines tool, new objects, light shafts: [The connected rally's join editor](Connected-join-editor#the-connected-rallys-join-editor).
- **Changes the course is not built with yet are counted** over the view, and the course is built again on request: [Editor modes](Program-editor-modes).
- **A race on a mod's built course drives the edits** of its editor mode: [Editor modes](Program-editor-modes).
- **A mode's places**: a mode lists places to go to (the join editor its joins) in the Item panel and on the map, and PageDown and PageUp go through them: [A mode's places](Stage-editor#a-modes-places).

## The connected rally's road builder

- **Roads between the stages** take the grade, the pictures and the walls of the stages they leave and arrive at: [The connected rally's builder](Connected-rally-internals#the-connected-rallys-builder).
- **The roadside**: land, tree walls and their shade in the stage's own pictures, meeting the stage's own land: [The road's walls are the stage's own rows too](Connected-rally-internals#the-roads-walls-are-the-stages-own-rows-too).
- **Replay cameras** along the joining roads, and the stages' lamp light carried onto them: [The connected rally's builder](Connected-rally-internals#the-connected-rallys-builder).

## Blender

- **One Blender extension** exports and imports cars and asset packs; the sample mods have Blender files to start from: [Making a car](Making-a-car), [Asset packs](Adding-models-and-pictures).
