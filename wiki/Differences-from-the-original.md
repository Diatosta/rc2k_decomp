# Differences from the original

*Category: [About](About)*

The game is meant to feel like the 1999 program: the same menus, physics, stages, replays and
save files. This page lists everything that is different for the player, grouped by what you
meet, with where to find it and what it is set to at first. Mistakes of the original that were
put right (a sound that stuck on, a bat that never moved, ...) are on [Fixed bugs](Fixed-bugs)
and are not repeated here, except where they also changed what you do.

Where a setting is kept, the page [Options files](Options-files) has its key in `var/rc2k.toml`;
the switches of the command line are on [Running and options](Running-and-options).

## Highlights

- **Stage editor: a fork's centre without needle fans, and no ground lying on ground**: where a road laid by claims (a fork, a T) is cut by the road it meets, the pieces of its surface are laid again as well-shaped triangles with the picture turned along the road, not a fan of long needles, and the ground and verge of two faces that would lie on each other (at a tight bend, a corner's outer wedge, or a junction's own ground) are cut so the Overlaps view shows none: [Stage editor](Stage-editor#the-junctions-palette).
- **Stage editor: Join these lines**: two lines of one kind in the Lines tool (two road lines, two wall lines, two pole lines or two streams) whose ends meet become one line, with the meeting points welded, each point keeping its settings, and a section at the weld when a road's looks or widths differ so that nothing changes on the ground; the main road stays the main road and keeps its direction; a command in the palette and buttons in the Item panel ("Join with Road line N"), one undo step, refused with the reason when the lines cannot be joined (see [Stage editor](Stage-editor)).
- **Stage editor: streams as a kind of line**: the Lines tool has a new kind beside walls, poles and the road, a **stream**: a channel cut into the ground along the line and laid with the stage's water picture over flat water, a wet, dimly lit bed for the wheels and banks up to the ground, ending in the ground at its ends and passing a road only at its ford (a road with no ford at the crossing refuses the stream, naming the place); there are no ponds. See [The stream line](Stage-editor#the-stream-line).
- **Stage editor: one control for each number, a slider or drag box that also takes typed values**: the reference pictures' figures, the road point's box and the bend radius were a typed field with a slider beside or under it; each is now one control showing its unit ("3500.00 m"): drag it, or Ctrl+click it and type: [Stage editor](Stage-editor#reference-pictures).
- **Stage editor: tabs for a line in the Item panel, windows that do not cover each other, an Objects window, and a shelf with the stage's menu first**: a line being edited has tabs under the Apply row (a road: Point, Section, Line, Ford, the section and ford tabs only where the chosen point has one; a wall: Point, Look, Wall, Along the road) and the tab chosen is kept; the Junctions palette is a fold-out row of the Point tab, not a window; the panels are opaque and the windows open where none covers another (the Outliner at the top left of the view, Sections, Stage details and Rallies centred in the view), with a **Reset the windows** command (the Interface group, the command palette); the point box's folded label lets clicks through to the road; objects are chosen in an **Objects window** like the Textures window (a filter, the tabs This stage's, All, Trees, Buildings, Signs, People, Others; the objects the game's files cannot give are named once in the Messages window); and the Tools shelf lists Stage and mod first, with the camera's numbers and the reference pictures folded: [Stage editor](Stage-editor#the-shelf-the-status-bar-and-the-rest).
- **Stage editor: Measure with the game's driver**: the Stage details window's button drives the stage once with the game's own computer driver (off screen, on a clock of its own, so the same stage always gives the same times; a bar and a Cancel while it runs) and fills all the stage's times from what the driver took: the class times (in the proportion the game's stages have between the driver and the classes), the fastest rival's times at each timed place and the gap, and the arcade clock (each leg's time with 30 per cent over). The measure is kept in the stage's manifest so it is not run again; until a stage is measured the window says its times are estimates. See [Stage editor](Stage-editor).
- **Stage editor: a next-step strip, a test drive, and a new stage that needs less typing**: a stage of a mod has a strip along the top of the view (1 Road, 2 Details, 3 Map, 4 Rally, 5 Mod on, 6 Test drive) whose buttons open the right tool and tick when the job is done; **Test drive** (F9) saves and races the stage as a time trial from the checkpoint nearest the camera, and Escape comes back to the editor at the same camera and tool; a mod the editor makes is switched on when the editor is closed; a new rally starts with the stage being edited in slot 1 and **Make and save the rally** is one step; "new stage" is the first row of the stage list, "(a new mod...)" the first entry of the Mod list until the editor has made a mod, and the list opens on the stage opened last; the new-stage form has one **Name** field (the folder name follows it until typed) and the description starts empty: [Stage editor](Stage-editor#the-next-step-strip).
- **A mod's program can add an entry to the rally modes and show pages of its own**: the "start rally" menu (the one with the single rally, the simulations, the arcade and the time trial) shows up to three entries of the mods' programs as more objects of its carousel after the game's own, and an entry opens the program's pages on a list screen in the menu's own style, with the mod's name always on it, ten rows to a screen, worked with the keys or the pad; what a race comes to can be shown on the page when the player is back from it, instead of a message over the next race: [Interface programs](Program-interface#pages), [Sample: career test](Sample-career-test).
- **Stage editor: a road line's Apply counts as unsaved, the point box's Tab keeps what was typed, the views from high up draw the stage, and the editor's smaller faults are mended**: after a road line's Apply Save shows `*` and closing the editor asks first (it did not); Tab in the point box goes from field to field and no longer writes the slider's old value back; a free camera or the Top view above about 250 m shows the stage as far as the game's highest draw distance reaches, not a white disc; the point box stands across the road from the point and clear of the panels; a refusal is told once (status line, ring in the view, the Item panel) and its box at the mouse is only for one with no place; the Stage details times are labelled and read as `m:ss.cc` as well as hundredths; the next click on a stage with no road starts the road; a new rally starts with the stage being edited; the stage list's highlight skips the empty rows; a new stage no longer shows the base stage's reference pictures; the Lines tool's wall looks show before the first click; a new fence snaps within 5 m and a fence tied to a road does not snap; a point put between two bump points keeps the stretch's height; the command palette has the windows, Make the map, Apply and what the next click starts; stale texts and the builder's words in messages are plainer.
- **Stage editor: forks, and junctions on bent roads**: a side road that leaves a road at 5 to 40 degrees is laid as a fork (a shared widening carriageway, a gore with a rounded nose; the Junctions window has a **Fork** button), and a side road on a road that curves gets rounded corners with kerb arcs tangent to the road's curved edge (a hub on a gentle bend, the corner arcs fitted to a bend's arc otherwise); a kerb radius that cannot fit is refused with the largest that does.
- **Stage editor: roads that do not meet no longer have their ground lying on each other**: where two road lines (or a road and another road's end) pass near each other without a junction, their verges and ground meet along the line halfway between the two roads, with no face on another and no gap, instead of both laying their full width across; two roads whose road surfaces would touch are refused with the place. See the Apply section of [Stage editor](Stage-editor).
- **Stage editor: the new-stage form lists the mods**: its Mod field is a list of the mods of the mods folder (the editor's own first, the others marked as not made by it, each with its name beside the id), opening on the mod the last stage was made in, with "(a new mod...)" to type the id of a new one; a mod the editor did not make is still asked about, and a stage name the mod has already is refused: [Stage editor](Stage-editor#new-stages).
- **Stage editor: a refused road line says where**: the reason names the line, how far along it and the points either side, a red ring and a red stretch mark the place in every view (the preview's road at fault is red, not the whole road), and **Show the problem** (button, Shift+P, a click on the message, or the button in the Messages window) puts the camera there: [Stage editor](Stage-editor#the-road-line).
- **A mod stage's page shows its own length, total time and road surfaces**: a stage that sets no `length_m` is as long as its route (not the base stage's), and the page's total (and so the finish time) is no longer the base stage's: a stage's `stage.toml` may set `duration` (`"0:25"` or minutes), and left out it is made from the stage's class times the way the game's totals follow theirs. The four road surface shares, when `surfaces` is not set, are the shares of the stage's own route on tarmac, gravel, mud and snow, worked out from its faces. The stage editor's Stage details has a Total time box and a **Fill from the road** button ([Mod stages](Mod-stages), [Stage editor](Stage-editor#stage-details)).
- **Stage editor: a road line places the game's posts at the start, the splits and the finish, and a mod stage has an arcade clock that fits it**: Apply of the main road stands the game's own pair of posts at the start line, each split and the finish line (the road line's own objects, laid again by every Apply; one you move stays as hand work; a **Gates** checkbox turns them off), and a stage of a mod's arcade time is its own `[arcade]` numbers (start time and one extension for each split, shown and set in Stage details) or its base stage's pace over each leg of its own route, where it was the base stage's line, which fits neither its length nor its splits. The game's own stages are unchanged: [Stage editor](Stage-editor#the-road-line), [Mod stages](Mod-stages#the-arcade-clock-arcade).
- **A mod's program has a store of its own**: an interface program keeps keys and values (at most 64 KB) in `var/mods/<mod id>/program.rc2m`, written whole or not at all and refused with its reason if damaged, so a mod can keep progress between sessions (a sample, [Sample: career test](Sample-career-test), is a small career); a numbered instance has its own. The file names the mod that wrote it, and if a mod of another name but the same id opens it the game says so once: [Interface programs](Program-interface#the-programs-own-store).
- **A mod's program is told only of the races it started**: its `race.started`, `stage.finished` and `race.finished` events come for the races it asked for with `StartRace`, not for the menus' races, another mod's or a championship's, unless it registers for all races: [Interface programs](Program-interface#race-events).
- **A mod's program has a store of its own**: an interface program keeps keys and values (at most 64 KB) in `var/mods/<mod id>/program.rc2m`, written whole or not at all and refused with its reason if damaged, so a mod can keep progress between sessions (a sample, [Sample: career test](Sample-career-test), is a small career); a numbered instance has its own: [Interface programs](Program-interface#the-programs-own-store).
- **Stage editor: height refusals offer the fix, the slope switch is renamed and the road's height is shown side-on, and a wall beside a road asks whether to follow it**: a road refused for a climb that is too steep or for a junction where it is not level shows a window with the words in plain language and the buttons **Set it** (the reach that mends it) and **Level the road here** (lets go the heights that reach the place); "Slope to the next" is now "Part of the road's long slope" (off: a bump here only); the Item panel's point block has a side-on strip of the road's height with the fixed points as handles to drag; a wall or pole line whose first two points lie beside a road asks "Along Road line 1? Yes / No", and "Tie along the road" is at the top of its panel: [Stage editor](Stage-editor#lines).
- **Stage editor: a road line's fixed height is a bump or a slope**: a newly fixed height (typed, dragged with Alt or Ctrl, or lifted with G and Y) is a local **bump** that eases back to the road's own height over a reach of 30 m each side (a stretch of points lifted together is raised and flat on top), so one lifted point no longer lifts the road from the start to the end; the checkbox **Slope to the next** gives a point the earlier behaviour. See [Stage editor](Stage-editor) (Heights).
- **Stage editor: a new editor version no longer turns a stage's own faces into hand work**: a road line's Apply keeps a record of what the roads laid (`lines.laid`), so only what you changed afterwards is carried to the new stage; the hand work that could not be placed is a count with an expandable list and a **Forget these** button, and a junction that cannot be a curved hub says where and why: [Stage editor](Stage-editor#the-road-line).
- **The info menu's best times and best scores show the mods' rallies**: the Best times screen's rally counter goes on past the game's six rallies to each rally of the mods in force (with its stages, both stage sets and the time trial and alternative tables as for the game's), and the Best scores screen has a page after the game's eleven for each of them with its ten best arcade scores, named by the rally; a mod's rallies appear only while the mod is in force, the game's own pages and their order are as they were: [Mods in play](Mods-in-play#records).
- **Stage editor: a road line's strips can have a picture over them that fades, and a kerb leans**: the road, the verge, the sidewalk's top and the ground of a road line (and of each section) take a *picture over* their own with an opacity near the road and far from it, so the grass blends into a sidewalk and a verge as Port Soderick's town has it (a new sidewalk starts with that grass and its measured fade; the line's "Take the looks from the stage" takes the stage's verge picture over too); a section's *Kerb angle* (90 upright .. 180 flat, 127 as Port Soderick's kerbs measure) leans the kerb's face out so the sidewalk's top begins further from the road: [Stage editor](Stage-editor#the-road-line).
- **The arcade's level choice holds every level the mods make, and the mods' rallies go the other way round in the arcade**: the level choice shows the mods' levels six at a time on pages (Up and Down on one of them, or Page Up and Page Down, turn the page; the names end with "(2/3)"; `--level 7` on counts through the pages, up to 96 levels), where it showed only the first six. A rally of a mod's own stages is now driven in the arcade (and in the second stage set of the single rally and the time trial) the other way from its file, a forward stage backwards and a reverse one forwards, as the game drives its own stages; the first stage set goes as the file says. The game's own six levels are as they were: [Mods in play](Mods-in-play#where-a-mods-rallies-show).
- **Stage editor: pictures at a junction lie along the road, and a stretch of road can turn its pictures**: the faces of a junction (the rings round its rounded corners, the ground fanned beyond them, the pieces cut from a road's verge and ground) were laid from above, so their pictures ran the world's way whatever the road did; they are now laid by their corners like the strips, each with its picture's edge on the nearest piece of the road's edge, and a new **Picture turn** (along, across, along mirrored, across mirrored) for the verge, the sidewalk and the ground separately is set at a road point (the Item panel's section, the point's box) or as a line's default, holding to the next section that sets one, junctions in the stretch included: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: a new road line's ground is the stage's own grass**: the ground a new stage and a new road line start with is the commonest ground picture away from the road whichever way it is turned (Port Soderick's grass, not its sand); lines already saved keep their pictures: [Stage editor](Stage-editor#new-stages).
- **Stage editor: a Grass texture list, and stage names beside stage numbers**: the texture browser has a built-in "Grass" list (the pictures the game's texture info marks as grass), and wherever the editor names a game stage by its number it adds the menu name (`21 Port Soderick`): [Stage editor](Stage-editor#the-texture-browser).
- **Stage editor: the made map is green, has contour lines and smooth edges, and a mod stage's page shows its own name**: "Make the map" colours the land as the game's minimaps do (pale green grass, buff gravel, brown mud, white snow, blue water, grey town ground, softly blended), draws thin brown contour lines from the stage's heights (continued smoothly where the stage has no ground), and draws every line anti-aliased; the stage page's heading and the results lines show a stage of a mod by its `stage.toml` `name` instead of its base stage's: [Stage editor](Stage-editor#the-stages-map), [Mod stages](Mod-stages#the-stage-folder).
- **Stage editor: one map of the stage for the stage page and the race's minimap**: "Make the map" in Stage details draws the stage from above as the game draws its maps (paper land, water, side roads yellow with a black casing, the route red with a glow), shows it, and writes it into the mod as `map.sq` (the minimap) and `menu.png` (the same map fitted to the stage page with a fading edge); the stage page shows a stage's `menu.png` in place of its base stage's picture. Nothing is drawn unless asked; stages without the files look as before: [Stage editor](Stage-editor#the-stages-map), [Mod stages](Mod-stages#menupng-the-stages-picture-on-the-stage-page).

- **Stage editor: a new road line's ground is the stage's own grass, and a one-road stage has no page bands**: the ground a new stage and a new road line start with is the commonest ground picture away from the road whichever way it is turned (Port Soderick's grass, not its sand), and a road line lays its ground and verge from above on a stage with one road too, so a picture that is a part of its texture page repeats inside its place; lines already saved keep their pictures: [Stage editor](Stage-editor#new-stages).
- **Stage editor: ground at a bend of a very wide road, kerb angle that eases, class and rival times checked, warnings**: the ground of the two legs of a bend still meets along the halving line where a section is wider than 44 m from the centre (road, verge, sidewalk and ground); a section's kerb angle eases with its other measures; the four class times of a mod stage must rise, and the rivals' finishes may not fall from one rival to the next (a refused stage names the pair); a gate with no heading, and a split mark on a secondary road, are refused with their place; a junction laid by claims is a warning in the Lines panel, the status line and the Messages window; a face with no fourth corner carried on an Apply is named in the list of what could not be placed.
- **A mod rally sets its arcade level's rivals**: an optional `[arcade]` table in the rally's file gives the number of computer drivers (1 to 89) and the pace of the first and last on the grid (0.6 to 1.0); left out, the game's level of the first stage's rally as before. The Rallies window of the stage editor has the fields: [Mod rallies](Mod-rallies-and-cars#arcade-the-rivals-of-the-arcade-level).
- **A mod stage's computer drivers' times fit its length, and splits can be placed**: the four class times of a stage of a mod are its base stage's scaled by its length over the base's (so the single rally's and the time trial's made-up best times fit a 1657 m stage instead of a long game stage's), and a stage's `stage.toml` may set the class times, the fastest rival's time at each timed place with a step between rivals, and single rivals' own times (`[times]`; its first ten rows are the stage's ten best times, with their times at each place). In the stage editor a point of the main road may be a **split** of its own (Split here), kept besides the spaced ones. The game's own stages are unchanged: [Mod stages](Mod-stages#the-computer-drivers-times-times), [Stage editor](Stage-editor).
- **Stage editor: the verge, the sidewalk and the ground beside a road lie along it**: their pictures are laid by each face's corners with the picture's edge on the road's side (the turn the game's own stages use for their verge, mirrored on the far side), so a picture runs along the road (and round its bends) instead of on the world's axes the same everywhere; the faces of a junction lie along the road too (below): [Stage editor](Stage-editor#new-stages).
- **Stage editor: a new road line's ground is the stage's own grass, and a one-road stage has no page bands**: the ground a new stage and a new road line start with is the commonest ground picture away from the road whichever way it is turned (Port Soderick's grass, not its sand); lines already saved keep their pictures: [Stage editor](Stage-editor#new-stages).
- **Stage editor: a Rallies window puts a stage in a rally**: the shelf's Rallies button lists the rallies of the mod being saved into, makes a new one (name and id), and shows the six slots of an open one by the stages' names (`21 Port Soderick`, `line-stage: Line Stage`); the stage being edited is added with a button, other stages are picked from a filtered list of the game's stages and the stages of the mods in force, slots are reordered by dragging or up and down, each slot's direction is set, and Save writes `rallies/<id>.toml` after the game's own rally reader has accepted it (the reader's reason is shown otherwise). See [Stage editor](Stage-editor#rallies).
- **A mod's rally may have 1 to 6 stages**: a rally file of a mod's own stages lists one to six `[[stage]]`s (it needed exactly six); the menus, the end of the rally, its results, the arcade level and its records follow its length. The game's own rallies are as they were: [Rallies and cars](Mod-rallies-and-cars#examples), [Mods in play](Mods-in-play#a-rally-of-one-to-six-stages).
- **Stage editor: a second view (F3) and a first-run tour**: F3 shows a small second picture of the scene in a corner of the view, perspective while the main view is orthographic and the other way round, looking at the chosen road point or the selection, so a road's heights and a wall's look are seen while the points are drawn in the Top view; drag it to turn it, the wheel moves it, its header takes it to another corner, its free corner resizes it, Shift+F3 swaps it with the main view.. The first time an editor opens three short notes point at the controls to fly, pick and save with, and "Don't show again" is kept in `var/rc2k_editor_ui.toml`; help brings them back (see [Stage editor](Stage-editor#the-second-view))
- **Stage editor: one outliner (F4) lists everything you made**: lines, objects, sections, reference pictures, faces taken away and a mod mode's entries (the Wales joins' 300 and more, grouped by the kind that made them), each group counted and foldable, with a filter box; a click selects a thing and takes the camera to it, an eye hides or shows it. It replaces the Lines tool's list, the Entries list and the "Taken away (n)" list, which are now buttons that open it. F4 is a key the editor keeps (a mod may not take it): [Stage editor](Stage-editor#the-outliner).
- **Stage editor: a command palette (Ctrl+Space) and a right-click menu on the selection**: one table of commands (label, key, why it is greyed) is read by the shelf, the panels, the help and the palette; type "mirr" and Enter, or right-click a face (without dragging) for Delete, Hide, Copy picture, Lay from above, Light +/-, Wall line from these faces, Frame, and the open mod mode's commands; the right button held and moved still turns the camera. Ctrl+0 is now a key the editor keeps from mods: [Stage editor](Stage-editor#the-command-palette-and-the-right-click-menu).
- **Stage editor: the windows come back as they were left, and the road point's box is a tab with sliders**: the editor remembers which windows are open and which shelf groups are unfolded (in `var/rc2k_editor_ui.toml`); the box at the chosen road point starts as a small tab (click or F2 opens it, remembered) and has a slider under each field.
- **Stage editor: a road point's numbers are in a box beside it, and junctions are placed from a palette**: choosing a road point opens a box next to it in the view with its height, bend or kerb radius and road width (Tab, Enter, Escape, F2), and a Junctions palette places a T, a crossroads, a square corner or a bend on it in one step, with the side roads started and the refusals written at the point: [Stage editor](Stage-editor#the-box-at-the-chosen-point).
- **Stage editor: the interface can be larger or smaller, and compact; workspaces put a whole layout on with one key**: the shelf's Interface group has a Size slider (also Ctrl+plus, Ctrl+minus, Ctrl+0), "Follow the window's height" and a Compact mode (tighter spacing, help notes as a hoverable mark), kept in `var/rc2k_editor_ui.toml`; the Workspaces group (and F5 to F8: Dress, Road, Check, and your own saved layouts of the tool, view, overlays, windows and reference picture) is kept in `var/rc2k_editor_workspaces.toml`. F5 to F8 are now keys the editor keeps (a mod's tool or command may not take them): [Stage editor](Stage-editor#size-of-the-interface-and-compact-mode).
- **Stage editor: the tool shelf is a short bar with Save, Undo and Redo always in sight, and folding groups**: the tools, Save, Undo, Redo, Help and Close never scroll away; the rest is in groups (Mod modes, Edit, View, Camera, Reference pictures, Stage and mod), taking away and hiding are only in the Item panel, and labels that do not fit show their key on hover: [Stage editor](Stage-editor#the-shelf-the-status-bar-and-the-rest).
- **Stage editor: the Item panel has a pinned header and action row**: what is open and what is selected, and the tool's buttons (Take away and Hide; Make the face; Apply and Take the line away) stay at the top while the sections under them scroll in a fixed order, so Apply is never scrolled out of reach: [Stage editor](Stage-editor#the-item-panel).
- **Stage editor: the texture browser is a window docked under the view, and a line's pictures are picked with "Pick..."**: one wide strip of thumbnails (K shows and hides it) instead of a list at the bottom of the Item panel, so there is one scroll; the Lines tool's "Use the chosen texture" buttons are "Pick..." buttons that arm the browser for the next click (Escape gives up): [Stage editor](Stage-editor#the-texture-browser).
- **Any mod can make a connected rally of its own**: the connected rally's road builder joins any list of 2 to 64 stages, of the game and of mods, in any order, as a rally file lists them (`[course]` with `program = "connected:course_builder"`, or the stages of a `[[drive]]`); a drive's join document is named from the drive (`document` in its `[course]`, else made of its mod, rally and place), not from the stages in it, so the six connected drives keep `wales_fwd` ... `jimclark_back` and your saved joins are unchanged, and the join editor opens any such drive on its automatic joins. The mod's page lists the documents of every drive the builder builds, as "Joins: <rally>: <drive>, forwards" (it said "Joins: Wales, forwards"). A stage may be in a drive more than once (not straight after itself) and each stage of a drive may go its own way (`reversed = true`), for example Wales 41 forwards, 42 forwards, 41 backwards, 42 forwards; a join is named by its stage and end (`41 finish -> 42 start`), and the same join coming again is one join, with one set of hand work. A worked example: [Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **Stage editor: faces taken away are not picked by a click**: the faint outlines of the faces taken away no longer block picking the face behind them; they are picked from the "Taken away" list of the Tools panel (see [Stage editor](Stage-editor)).
- **Stage editor: wall looks chosen by picture, the new-stage form in a window, mod modes in the stage list**: a wall's panel opens on pictures of the ready-made and your own looks (the last one chosen starts the next wall line) with the by-hand settings under "Customise the wall"; "New stage..." on the shelf opens the form in a window of its own with its labels whole, and after Create the camera stands behind the car with the Lines tool up; the stage list also lists the targets of the mods' editor modes (the connected rally's join editor); the New object tool has a -15 turn button and a one-line notice for unreadable objects. See [Stage editor](Stage-editor).
- **Stage editor: a history of what the editor said, refusals beside the mouse**: the status bar keeps what a step said (the scene being made again no longer replaces it), a click on it opens the last 60 messages with their times, hovering a cut line shows it whole, undo and redo say what they undid, and a refusal also shows beside the mouse for four seconds (an Apply that is refused rings the line's points). See [Stage editor](Stage-editor).
- **Stage editor: a wall that snaps to the ground's corners always follows the ground's edges and never cuts the ground**: with "Snap to the ground's corners" on, the wall goes from corner to corner over the edges that keep nearest to the line drawn, inside a corridor of the reach each side of it, and Apply leaves every ground face as it is (before, a stretch across faces cut them into thin triangles along the wall's foot); where no edges lie in the corridor it is widened step by step, up to half the stretch's length, and the nearest way then is taken and shown in the preview (corners that stand at one place, such as the copies a mod's builder makes for the faces it fills a gap with, count as one corner); only where no way over the ground's edges joins the two corners at all is that stretch ringed in red and Apply refused (add a point between them or turn Snap off); with Snap off the wall still cuts the ground: [Stage editor](Stage-editor#lines).
- **Stage editor: paint mode and the eyedropper**: hold X and sweep the left button over the course to give every face the brush touches the chosen picture, a taken look, a step more or less light or a set light value, as one undo step; hold I and click a face to take its whole look (picture with its repeat and mirror, how it lies, light, switches) and click faces to give it. Ctrl+T is the eyedropper with only the picture ticked. The key I is now one the editor keeps (a mod's command may not take it). See [Stage editor](Stage-editor#painting-and-the-eyedropper).
- **Stage editor: one undo timeline**: Ctrl+Z and Ctrl+Y step back and forward through every edit in the order it was made (the stage's edits, the Sections window, an object kind's properties, a mod mode's document, the road line's Apply), whichever window has the focus, and the status line says what was undone. Before, the Sections window had its own undo that worked only while it had the focus. See [Stage editor](Stage-editor).
- **A mod's program is never told that a file it cannot read is missing**: when a file a program asks for is there and cannot be read (your saved joins of the connected rally, a link or an oversized file in the mod's `programs/` folder, a damaged zip entry or packed file), the call ends and the race (or the page) says why: `... was stopped: <file> could not be read: <reason>`. Before, the program was answered "not found" and the race was driven on the course without your edits, with its records and replays those of that other course: [Mod refusals](Mod-refusals).
- **The stage editor's reference pictures are kept on your machine, never in a mod**: a picture you trace from may hold personal things, so the editor keeps its lists and copies of the pictures in `var/editor/reference/<mod>/<place>/` and a mod holds nothing of them (a mod that carries a `views.toml` is refused, with a reason naming the new place). Take such a file out of the mod's folder by hand: [Stage editor](Stage-editor#reference-pictures), [Mod stages](Mod-stages).
- **Reference pictures in the stage editor leave a mod's records and replays alone**: the editor's lists of reference pictures (kept in `var`, never in the mod) are in no fingerprint of a mod, so adding one neither starts the mod's rally records afresh nor refuses its replays: [Mods in play](Mods-in-play).
- **Stage editor: junctions close together on a road**: two junctions on one road no longer need about 70 m between them; when their hubs would overlap, the builder lays both again with less ground beside them and then smaller kerbs, so side roads of an 8 m road with a 4 m verge are laid from about 21 m apart (on either side of it); side roads nearer than that (down to where their road surfaces meet) are laid with their kerb arcs shared between them, with no refusal; only crossroads and square corners too close to another junction are refused, naming the two places along the road and how many metres one must move: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: junctions on curved roads**: a side road may meet a road that bends there. The legs of the junction are made straight for about 12 m and blended into the curve as it was drawn, the ground keeps its full width round the bends, and a point of the line too near the junction for that is refused, naming the point and how many metres further away it must be: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: a wall line snaps to every corner of the ground and keeps to the line drawn**: with "Snap to the ground's corners" on, a point goes to the nearest corner of any ground face within the reach, the corners at the foot of a wall that stands there included (a new wall meets it exactly). Between two points the wall follows the ground's edges only where they keep close to the straight line; where they do not it runs straight, with posts only where the ground bends under it, never a detour. The chosen point's height on the ground is shown, and the lines not being edited are drawn light blue with a dark edge: [Stage editor](Stage-editor#lines).
- **Stage editor: a map window** (Shift+M): the whole stage, or the whole built connected course, from above in a window beside the 3D view, with the camera's wedge, the selection, the lines and the top reference picture's outline; the wheel zooms, a drag pans, a click moves the camera there and a double click frames the spot: [Stage editor](Stage-editor#the-map-window).
- **A mod's course program builds the stages as they will be raced, and the game says which mods' edits are in the build**: a course builder (the connected rally) used to read the game's stages without the edit lists of the mods in force; it now reads them with those lists applied, the stage page (under the description and in the "being built" panel) and the stage editor's Item panel and status line say `Built with the edits of: <mod> (stages 41, 43)` (nothing when there are none), and switching such a mod on or off, or changing its list, builds the course again: [Course builders](Program-course-builders#the-stages-as-they-will-be-raced).
- **Stage editor: wall presets and columns of pictures along a wall**: the Lines tool's wall panel has ready-made looks taken from the game's own stages (fences, hedges, pine and spruce tree walls, a stone wall block), your own looks saved by name (from the wall line or from picked faces; renamed and deleted in the panel; kept in `var/rc2k_wall_presets.toml`) and a pattern of 1 to 4 columns of pictures that repeats along the wall with each picture's order. A picture the stage lacks is added to the stage, never replaced by another. See [Stage editor](Stage-editor#lines).
- **A mod's course program that fails to give its plan, or gives one the game refuses, is refused with the reason**: the race (or the stage page's map) says "The course of <rally> could not be built: ..." instead of the game quietly building the course in one go: [Course builders](Program-course-builders#a-builder-and-the-stage-editor).
- **A mod's picture the PC cannot hold names its mod**: when the memory for a mod's big picture cannot be had, or the picture is bigger than the graphics card's textures, the game draws its own copy and shows a notice once with the mod, the picture and the reason, so that the mod can be switched off ([Adding models and pictures](Adding-models-and-pictures)).
- **A mod's rally keeps its records when only looks change**: the best times of a mod's rally are kept under a hash of the files that decide the race (courses, data, car and scenery models, course programs) and not of every file, so changing a picture, sound, text or menu leaves them; they start fresh only when the race itself changed: [Mods in play](Mods-in-play#a-mods-rallies).
- **Stage editor: a wall line made from picked faces runs on the picked corners and its foot follows the ground**: "Wall line from the picked faces' corners" now makes straight corners with Snap off (it no longer wanders along the ground's edges round other corners), a wall's foot also gets a post where the ground bends under it, and a place within 3 mm of a ground face's edge counts as on the ground (a wall along a cut edge no longer fails with "no ground under the line"): [Stage editor](Stage-editor#lines).
- **Stage editor: Lay from above, Repeat x2 and Shift work on any picture**: a picture that is a part of a texture page repeats inside its own place (a window the texture carries, wrapped by the GPU, GL ES and software renderers) instead of showing its neighbours on the page (white edges, tree tops); its **Mirror across** and **Mirror up/down** tick boxes flip each repeated copy against its neighbour along u or v (each alone, or both), so a picture that does not tile shows no seam and trees stay upright; [Stage editor](Stage-editor#the-item-panel).
- **Stage editor: Save tells which mod it went into, asks before writing into a mod it did not make, and takes you to the new-stage form**: Save (or Ctrl+S) on a new stage that is not made yet opens the Item panel's form and says what to fill in (the form has the Mod field too); saving into a mod folder the editor did not make (a sample or downloaded mod) asks first (save anyway, choose another name, cancel); the line after a save names the mod's folder and name and says when it is off and how to switch it on.
- **The connected rally's backdrop of trees keeps its tree-top strip beside a fence**: where a stage ends in a fence, the road's second wall of trees behind it had only its trunk picture for the stretch beside the fence (no tree-top strip over it), and its top ended in a step against the stage's own wall; it now has its strip all along, as the wall in front of it has: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **Stage editor: a square junction corner makes a T**: a point of a road line may be a *square junction corner* (a checkbox beside the bend radius): the road runs straight to it and its outer edge turns at a sharp corner, so a side road starting there makes a real T instead of a curve (the route takes a small arc of its own); a *kerb radius* rounds the corner's inside, and on a side road's first point it rounds the corners at its mouth; the junction (a corner, a T, a crossroads of two side roads at one point, or of a road drawn across another) is laid as one hub of clean faces between the roads' mouths: [Stage editor](Stage-editor#the-road-line).
- **The connected rally's backdrop of trees is the stage's dense layer, and nothing is made behind it**: the road's second wall of trees behind its wall was laid in the same pictures as the wall in front, the see-through foliage of the stage's tree wall, so the land behind it showed through (on Wales and on other stages whose tree wall has a see-through front). The game's tree walls have a dense layer behind that foliage (tall one-sided faces, not the two-sided see-through ones); the builder now measures it at each stage's end (the build's log says which picture it took, or that it found none) and the backdrop is stacked of its faces, with the pictures the layer varies between, as tall as before. Where the backdrop is tall enough to close the view no ground, hills or second wall are made beyond it, which also saves faces; a stage end with no dense layer found keeps the backdrop in the wall's pictures and the land behind it as before: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's tree walls lay their pictures in columns**: a tree wall's rows (trunks below, tree tops above) each drew their variant of the stage's picture on their own, so the tops sat shifted against the trunks beneath them along the wall; a column of faces now takes the same variant in every row, and the two pictures continue each other. The columns take their variants in turn along the wall (the stage's own picture, then its variants in order) instead of by chance, so that neighbouring columns never repeat one another.
- **The connected rally's land beyond the tree walls keeps the ground's picture size**: the hills and the strip behind the backdrop of trees are large faces whose picture was stretched over the whole face, hugely. Their picture now repeats over them at the size of the ordinary ground (8 m to a picture), each copy mirrored against its neighbour so no seam shows. Only these faces change; the road, its verges and walls are as before (the course is built again with the next build of the rally).
- **The connected rally's tree wall ends upright at its full height where it meets a fence**: the road's tree wall used to grow from the stage's fence height over the whole meeting, so its end slanted down into the fence and its top looked cut; now the fence keeps its own height, the tree wall begins upright at its full height where the fence closes on it, and the two share their foot only: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's builder lays no face twice**: the strips that stitch the road's land to a stage's were laid again in each of up to three passes where they covered no edge, and welded points could leave two faces with the same corners; the faces lay on each other (the Overlaps overlay found 26 pairs on Wales forwards) and a Delete entry could not take one of two. The builder now leaves no two drawn faces of its own with the same corners ([Mod programs](Mod-programs)); the stages' own doubled faces are the original's data and stay.
- **Stage editor: walls are made with the Lines tool, and a wall can be tied to the road**: the New wall tool is gone (the keys are now 1 Move, 2 New face, 3 New object, 4 Lines, 5 Sculpt); a wall is a Lines tool line made as a Fence (thin), a Wall (a thick block), Stands (a tall thick block to one side) or a Tree wall (layers of the Trees list), with the same height, spacing, Thickness, Stands, Sides and Top, layers and snapping; "Wall line from the picked faces' corners" starts a wall line through the corners of the faces selected and "Take the layers from the picked wall" copies a wall of the stage (thin); in a stage made with New stage a wall or a row of poles can be tied to a road line (a side of the road, a stretch of it, a distance from its edge or its sidewalk's outer edge), with green handles on the road to drag, and it is laid along the road again when the road is applied again, cut where a junction or a ford is (it stops short and goes on beyond); a wall line changed in Thickness, Stands, Top or its layers now shows "(not applied)" until applied: [Stage editor](Stage-editor#lines).
- **Stage editor: copying a wall, choosing any line, a side road from a point**: a wall line made from a picked wall's faces follows its foot and takes its look (picture, height, layers) at once; a click on any line's point or curve, or its name in the list, chooses that line; a road point has "Start a side road here"; the new-stage form asks for the starting road's length in metres: [Stage editor](Stage-editor#lines).
- **Stage editor: road lines with a bend radius and street corners, clean ground inside tight bends, a ground width per section**: a point of a road line may have a *bend radius* (the road is straight, then an arc of that radius, then straight: a street corner); the ground inside a bend, and where two parts of the road face each other, ends where the grounds meet, with no face on another (a tight corner used to fold the ground over itself); a bend may be as tight as the road's half width plus 1 m (a 90 degree corner like the game's own stages), with a slider beside the radius field; a side road that starts at such a point starts on the bend's arc ("Start a side road here" on a point begins one); a section sets the width of the flat ground each side (0 to 48 m; 0 is none): [Stage editor](Stage-editor#the-road-line).
- **Stage editor: a sidewalk has a kerb picture of its own, new sidewalks start with Port Soderick's pictures, and the road preview stays when the road cannot be made**: a section's sidewalk has a *sidewalk picture* (the top) and a *kerb picture* (the upright side, the sidewalk's own until one is chosen); a new sidewalk gets picture 542 in the kerb-face and the sidewalk-top kinds of Port Soderick's town (added to the stage's texture list when it lacks them); when a road line cannot be made as it is the preview shows the last road that could be, with the reason in the Item panel, instead of going away: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: fords on new stages' road lines**: a point of a road line may make a *ford* (depth 0.2 to 2 m, bottom length, bank width, a water picture): the road's bed dips under flat water laid at the road's level over the road, the verges and a banked edge, the faces under the water are wet for the wheels exactly as the game's own ford beds are (its splash, sound and slowing follow by its own rules), the route follows the bed, and a ford is refused where it is too deep, too steep, on a junction, beside a sidewalk or too near the road's end; a line with no ford is made as it always was: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: secondary roads and junctions on new stages**: a stage made with New stage has one *main road* (the route, timed places, cameras, map and the computer drivers' line) and any number of *secondary roads* with no route, laid beside it with their own sections and sidewalks; where a secondary road meets, ends on or crosses the main road (or another secondary road) a junction is made with the road faces sharing their corner points (no step, no seam), the main road's route unchanged, and kerbs coming down at the mouth: [Stage editor](Stage-editor#the-road-line).
- **Stage editor: the wall's snap lands on the corner clicked, a Trees list in the texture browser, plain words for walls**: a click on a corner of the ground in view lands on it (the corner the line of sight passes nearest, and not one behind or under the ground, where before it was the nearest on the plan of the point the click met, which could be a corner of another height); the status line names the points taken; "Take the layers from the picked wall" sets Thickness to 0; the texture browser's own lists have "Trees" (the pictures of the stages' tree walls); the walls' panel says what Thickness does in plain words (no "mitred") and calls a wall's stack of pictures layers, not bands: [Stage editor](Stage-editor).
- **Stage editor: thick walls and fences say what Thickness makes, stand beside their line and have separate Sides and Top pictures**: Thickness is in metres (0 one thin face, above 0 a solid block with a top and ends); walls and fences can be layers piled up, each with its own height and picture, copied in one click from a wall of the stage (a tree wall of the game); a new "Stands" choice puts the block centred on the line, to its left or to its right (its inner face on the line, where the ground's wall bits are, so the car meets the face), automatically away from the road when a wall runs along a road's edge; the Sides and Top textures are two pickers (thumbnail, "Use the chosen texture", number field), and clicking a texture no longer changes a thick wall's sides when the top is meant: [Stage editor](Stage-editor).
- **Stage editor: a road line changes along its length, with sidewalks, and shows a preview; the status bar tells the height under the mouse**: a point of the road line may start a *section* with its own road and verge looks, half width, verge width and sidewalks (none, left, right or both, with a kerb height, width and picture like Port Soderick's: an upright kerb, a flat top, then the verge); the widths ease over a short run, the pictures change in one cut, a kerb starts and ends with a ramp (round a junction's corner it keeps its height and follows the arc into the other road's edge), and a line with no section is made as it always was. While a road line is edited a see-through preview of what Apply will make is drawn over the stage (a switch in the Lines panel), and in every tool the status bar tells the x, z and height in metres of the place under the mouse (with a road point chosen, its height and the road's width): [Stage editor](Stage-editor#the-road-line), [Stage editor](Stage-editor#the-windows).
- **A road line's Apply keeps the stage's hand work and can be undone**: objects put by hand, faces and walls made by hand, changed pictures, opacity and light, and faces taken away are laid on the new stage (objects and corners standing on the ground on the new ground; edits that fall where the new road runs are listed in red in the Lines panel), and Ctrl+Z gives back the stage as it was before the Apply.
- **Stage editor: the road line's undo history keeps 256 MB and says when the oldest steps go**: each Apply of a road line keeps the whole stage as it was, so that Ctrl+Z gives it back. The editor keeps up to 256 MB of these stages; past that the oldest go, and the message of the Apply, undo or redo that let them go says how many Applies can no longer be taken back (the road line's panel keeps the count). The Apply just made can always be taken back.
- **The connected rally's tree walls always shade the ground at their foot**: the road's land, the floor behind a wall and the land at the joins that stood lit at the foot of a wall (the second rows' too) are shaded there as the stages' land is, dark at the foot and fading to the open land's light over 4 m (a band, not a line), and land faces are cut along the foot and along the line 4 m from it so the shade has corners to sit on: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The stage editor lays a face's picture and picks a row**: the Item panel's Picture section turns (left, right) and flips (along, across) the picture of the selected faces, lays it along the face's longest edge, lays it from above (world-mapped, seamless across faces) and repeats or shifts it (a stage of a mod: the faces get a texture of their own for it); Ctrl+click picks the row of faces (or corners) between the one picked and the one clicked, Shift+Ctrl+click adds it; the same Picture section works in the connected rally's join editor, and a texture of the game that the rally's table lacks can be chosen there too (it is added to the table by an entry of the document): [Stage editor](Stage-editor#the-picture-on-a-face).
- **The stage editor's New wall follows the ground's edges and can be thick; panels show only what applies**: the (then) New wall tool snapped to the ground's corners (reach in metres, on at first) and ran along the ground's edges between clicks, as the Lines tool's fences do, so a wall clicked along a road's edge stands on the edge's corners and follows its heights; a thickness above 0 makes the wall a block (two sides, a top with a texture of its own if chosen, two ends, mitred bends), also for the Lines tool's fences; a texture clicked in the list is now always the texture new faces and walls get, also on a stage whose table lacks it (before, with no face selected, nothing was chosen and New wall said "choose a texture first"); the Face and Light sections are hidden with the New face and New wall tools until faces are selected, and with the Lines, New object and Sculpt tools: [Stage editor](Stage-editor).
- **A road line can climb and dip**: in the stage editor's Lines tool, a point of the road line can fix a height (typed in the Item panel, or Alt or Ctrl and drag it up or down); the road follows the heights smoothly, level at each crest and dip, the verge keeps the road's height and the ground eases to the flat skirt, the route, cameras and map follow, and a grade over 20% is refused naming the place; sculpting is kept when it is applied again: [Stage editor](Stage-editor#the-road-line).
- **The stage editor's Lines tool, turning objects and models a mod adds work in a mod's mode (the join editor)**: a line's Apply is made entries of the mode's document (a long fence too; the line is kept in the mod's `programs/lines/` file to edit and apply again later), objects are turned and moved there with the scene shown in place, and models and pictures a mod adds are kept in the document as ids: [Stage editor](Stage-editor#lines), [Mod programs](Mod-programs).
- **The Sections window starts new sections in a new mod**: on a stage of the game its list of mods is always shown, with a name field, "Start from the stage's own (a new mod)" (one plain section in the stage's own look) and "Copy into a new mod" (the sections being edited); Ctrl+S makes the mod and saves into it: [Stage editor](Stage-editor#sections-look-and-weather-along-a-stage).
- **The stage editor shows faces lying on top of each other**: the B key (or the "Overlaps" box in the Tools window) outlines in magenta the pairs of faces that are nearly in one plane and share more than a sliver, which flicker in the game; it counts them, jumps the camera from pair to pair (comma and period) and picks the upper face of each pair so that Delete cleans them in one step: [Stage editor](Stage-editor#overlaps).
- **The stage editor has a Sculpt tool for the ground**: key 5 (key 6 before the New wall tool went) raises and lowers the ground within a circle under the mouse, as Blender's proportional editing does (the wheel sets the radius, Shift and the wheel in finer steps; drag up or down, a brush with Ctrl to lower, or flatten; the curve is smooth, sphere, sharp or linear; the ground beyond the course's edge moves too, the road, walls and fences stay unless asked), on a stage of the game, of a mod, one made with a road line, or in the connected rally's join editor, where a stroke is an entry of the rally's document (a road line applied again keeps the sculpted heights, and fences and poles follow them); objects follow the ground face they stand on, a stroke is one undo step, and the car drives over what is raised: [Stage editor](Stage-editor#sculpting-the-ground).
- **The stage editor lays a road line for a new stage**: in a stage made with New stage, the Lines tool's "the road" takes clicks as the middle of the road, and Apply makes the whole stage again around it: the road, its verges and flat ground in the looks chosen, the route (run-up, start line, splits, finish line, run-out, both ways), replay cameras and a route map picture (a stage of a mod may now carry its own `map.sq`, read in place of its base stage's map); drive it with the game's own start, finish and replay. Bends and nearness to itself are refused naming the place: [Stage editor](Stage-editor#the-road-line).
- **Stage editor tidy-ups**: the Light and Textures sections (and the picture over a face) are hidden while the New object tool is up or only objects are selected; a fence of the Lines tool takes its picture from a click in the texture list, as faces do; a mod's editor modes (the join editor) work only on that mod's courses (greyed out elsewhere); the Sections window lists every mod that keeps sections for the game stage (name, number of sections, which one the race uses) and loads the one clicked for editing and saving: [Stage editor](Stage-editor).
- **The stage editor's Stage details window shows the stage's figures, reference pictures can be drawn in the 3D scene, and what cannot work is greyed out**: the window opens with what the stage page shows (a mod stage's own figures, else the base stage's from the game's tables; a figure that differs is marked); a reference picture can be drawn in the 3D scene itself, behind the faces in an orthographic view (seen where no face is, between the lines with the wireframe on) and on its plane in the perspective views, hidden by the faces before it; the road line, Sculpt in a mod's program course, Save of a blank new stage, Sections' archive mods and similar are greyed out with the reason on hover instead of refused after the click: [Stage editor](Stage-editor#stage-details), [Stage editor](Stage-editor#reference-pictures).
- **The stage editor's "new stage" opens blank, and a stage of a mod has details of its own**: choosing "new stage" opens flat ground with a straight road (not the last stage edited), with "Look from" in the Item panel's form to pick the game's stage whose textures, sky, light and weather it has; the Tools window's "Stage details" sets what the stage's page shows (its description, length, road surfaces and temperature) and its start time in its `stage.toml`: [Stage editor](Stage-editor#new-stages), [Mods](Mod-stages#stagetoml).
- **The stage editor makes a stage's sections**: the Tools window's "Sections" button opens a window that cuts a stage of a mod into sections at checkpoints (a checkpoint typed, "here" at the camera's nearest, or picked on the route drawn in the scene), each with a name, a look taken from any stage of the game or of a mod and adjusted (dark, lit and fog colours, light, sun, sky turn, rain or snow, the cars' lights), a sky slot and the checkpoints the look takes to change; the scene shows the look in force at the camera's place; saved with the stage as `sections.toml` and `.look` files (for one of the game's stages, beside the mod's edit list, played while the mod is on), undo included: [Stage editor](Stage-editor#sections-look-and-weather-along-a-stage), [Course sections](Course-sections).
- **Mods can add models and pictures, not only replace the game's**: a mod (an asset pack, or any mod) lists them in `assets.toml`; each has an id `mod/name` that every file names it by (the game numbers them itself, the same on every machine for the same mods), the stage editor's New object tool lists the models and its texture browser has a collection a mod, and a base stage's edit list or a mod's stage uses them by id; a model takes the hit record of one of the game's object kinds (`behaves_like`) and may name what a touch does by name (`hit`, `reach`, `sound`, `fades_at`; shown and, for a mod's own models, edited in the stage editor's Item panel), and a Blender add-on exports a mesh and its images as a pack: [Adding models and pictures](Adding-models-and-pictures).
- **The connected rally's texture fades are one picture over the other, with no pictures of their own**: over a road's middle, and from a stage's own pictures at a join, the ground (road, land, edge strips) shows the nearer stage's picture and the other stage's laid over it, its opacity rising smoothly along the road, in place of the pictures the builder used to mix from the two stages' (six steps over the middle, which also took picture and texture slots of the course). A face that cannot hold two pictures (the stage's own picture of it already has a second one, a blend) changes at once from one to the other, and the build's report counts them: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **Replays of any length**: the own replay format's index has room for 90 minutes (5400 one-second blocks); a longer race (the connected rally's, about 96 minutes) now records in full and plays to its end, with an index sized from the race, and its viewer shows the real total time. A replay of 90 minutes or less is written exactly as before: [Replays](#replays), [Replay files](Replay-files#the-file).
- **The stage editors have views along an axis and reference pictures**: the keypad's 1, 3 and 7 (Ctrl for the opposite side), 5 and 9 look at the stage with no perspective, as Blender's do, with the wheel, the middle button and the keys to zoom and pan; the picking, the box, the move handle and the corners work in them, and a picture (PNG, JPEG or PCX) can be laid on each side's view, fixed in the course with its place, width, turn and opacity, to trace from (saved with the edits); every side's picture is listed and set from any view, so that several can be lined up from the perspective view, and the figures have drag boxes beside the typed fields: [Stage editor](Stage-editor#views-along-an-axis), [Stage editor](Stage-editor#reference-pictures).
- **The stage editor can lay a second picture over a face's own, with an opacity at each corner**: the texture list's switch "Face's picture" / "Picture over it", the opacity slider, a fade along the picked corners and "Remove picture over it" (the connected rally's join editor keeps them as entries, so a hand fade looks like the builder's own); a click on "Face's picture" sets only the face's own picture, where it used to set both of a face that had two: [Stage editor](Stage-editor#the-texture-browser), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The stage editor's windows fold up, its panels keep their sections open, the Light field shows the picked corners' light, and the texture list has "None" and lists of its own**: the Tools, Item and help windows fold by the arrow of their title bars; a change no longer reopens a collapsed section; the Light field reads the light of the picked corners ("mixed 12..200" when they differ); a face's missing own picture reads "none", not "missing", and the "None" button takes a picture off; "Default: Water, Shadows, Roads, Verges" lists are made from the game's textures; Ctrl+T gives the picked face's picture to the other selected faces, and in the connected rally's join editor Del, Ctrl+J, Ctrl+T, the coordinates and the Light section make its entries (the mode's own commands are gone): [Stage editor](Stage-editor), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The stage editor is easier to use**: its help (F1) is a list of topics with short points and key tables, one topic for each mod mode too; a plain click picks one face or corner and lets go of the others (Shift+click adds); its windows stop at the edge of the screen when dragged past it; the connected rally's join editor takes the Item panel's Set, Darken and Lighten for its light entries, and the step of Darken and Lighten is labelled; the Tools panel shows the camera's place and direction live, with Copy view and Go to view buttons: [Stage editor](Stage-editor), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **Sample mods come with the builds**: `mods/` beside the program holds a sample track, rally and car, a damage HUD, the connected rally, a 2048 x 2048 test-card texture and an asset pack (`rc2k_test_pack`), ready to switch on at options, mods (their sources are the reference for modders: `mods/README.md`, [Making a mod](Making-a-mod)).
- **Wide screens and any resolution**, 32:9 included, a window you can resize freely, with full
  screen and borderless modes (Alt+Enter): [Graphics and the screen](#graphics-and-the-screen).
- **Replacement textures of any size**: a texture's picture replaced by a larger one (`TX0900.png`, or the PCX itself at a larger size) drawn by the GPU renderer: [Graphics and the screen](#graphics-and-the-screen).
- **The progress bar follows the HUD area setting and its band fills the whole top edge**: with a 4:3, 16:9 or 21:9 box on a wide window the bar and its clocks keep to the box and the dark band runs on to both edges of the screen; a mod's piece that replaces the bar is told where the screen's edges lie in its units and does the same, and the clocks on the bar's ends stay over a replacing bar; the replacing bar's parts (the connected rally's rolling bar) take the width the game's own bar's parts take, caps and all, at every HUD setting: [Graphics and the screen](#graphics-and-the-screen), [Interface programs](Program-interface#hud-pieces).
- **A mod's settings page has a "defaults" button, and a replacing HUD piece only chooses its players**: the button, beside "mods" at the foot of the mod's page and its HUD page, sets every setting and HUD choice of the mod to its default after a question; stepping a setting that only the rules read no longer reads the game's files again; the connected rally's route bar has no size or place rows (it sits where the game's bar sits): [Mods](Mods).
- **The stage editor lays lines for fences and rows of poles**: the Lines tool (key 5; key 4 since the New wall tool went) takes clicks on the ground as the points of a line (curves or corners, heights following the ground), and Apply builds a fence along it (a picture, height, post spacing, and a solid wall for the car, made on the ground's own edges where the line runs along them, or along the edges its points snap to (a toggle: each point goes to the nearest corner of the ground and the fence follows the edges between them), and by cutting the faces it crosses elsewhere; a stage of a mod saved whole keeps its lines to edit again) or a row of any of the game's objects at a spacing and offset; building again replaces only what the line made, keeps what was edited by hand (flagged red) and the line is saved with the stage's edits (older files still load): [Stage editor](Stage-editor#lines).
- **Objects the connected rally's join editor puts are drawn, in the editor and in the race**: an object of a model no stage of the rally has (a game object of another stage, a mod's model) takes one of the object slots the course borrows beyond the stage table's, which the game's draw left out; they are drawn like the others, also when the editor is opened again with the object in its document. A corner's light and opacity in the join editor reach both halves of a triangle, and Light, Move and the opacity act on every corner of a face at a picked place: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The stage editors put new objects on the ground**: the New object tool (key 4; key 3 since the New wall tool went) lists the objects of every stage of the game, each with a small picture of its model and its kind, turns the object by `R` and the mouse (type degrees, Enter keeps, Esc gives back), or Shift and the wheel (15 degrees a notch), shows it as a ghost under the mouse while the tool is up, and a click puts it on the face under the click, in one undo step; the objects a stage has and those just put can be picked, moved, turned and taken away the same way (one undo step each); an object of a kind the stage does not have takes a free slot of the stage's table of objects, with its pictures, and the edit list keeps it: [Stage editor](Stage-editor#new-objects). In the connected rally's join editor the New object, New face and New wall tools work as in any stage, and objects can be moved, turned and deleted there too: each is an entry of the rally's document ([The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor)).
- **Animated textures move in the stage editor and the join editor** at the game's rate (water, the extended textures' frames), as in a race, where the editors had kept them still.
- **Mods can draw HUD pieces** over the race for each player (flat shapes, anchored to the screen's corners and edges at any width, switched, scaled and moved on the mod's page): [Racing and the HUD](#racing-and-the-hud).
- **A rally whose course a mod's program builds from its six stages** may time up to 255 places, keeps what each car crossed, shares the car's wear over the stages (or full damage), counts standing still in a row, can change the tyres for each stage and has its own map, its stages' pictures blended softly where they overlap ([Course sections](Course-sections#a-course-of-several-stages)); the game's own stages and rallies are unchanged.
- **Mod stages, and the game's stages a mod edits, can be cut into sections** with their own look (sky, light, fog, rain or snow, changing gradually from one place to another) and their own times and progress bar parts: [Course sections](Course-sections).
- **A course a mod's program builds is kept on disk and recorded in replays**: the second start of a rally whose course a program builds reads the kept build instead of running the program (up to half a minute saved), and a replay of such a race plays back on the same course or is refused with the reason: [Course builders](Program-course-builders#the-kept-build).
- **Mods can add entries to a page of the mods list** (a message, a change of the mod's own settings, a way to its settings), listed on the mod's page under "menu entries": [Interface programs](Program-interface#places-and-menu-entries).
- **Mod stages, and the game's stages a mod edits, can be cut into sections** with their own look (sky, light, fog, rain or snow, changing gradually from one place to another) and their own time at the end of each (the progress bar stays divided at the timed gates): [Course sections](Course-sections).
- **A course a mod's program builds is kept on disk and recorded in replays**: the second start of a rally whose course a program builds reads the kept build instead of running the program (up to half a minute saved), and a replay of such a race plays back on the same course or is refused with the reason: [Mod programs](Program-course-builders#the-kept-build).
- **Mods can add entries to a page of the mods list** (a message, a change of the mod's own settings, a way to its settings), listed on the mod's page under "menu entries": [Mod programs](Program-interface#places-and-menu-entries).
- **The stage page of a mod's rally of one drive says what the whole drive is**: its length, time, road surfaces, description and records, not the first stage's; the rally file may have a `description`: [Mods](Mod-rallies-and-cars#course-a-course-a-program-builds).
- **The connected mod has a "Damage" setting** (mod settings: as a stage, a sixth of a stage's wear at each step, which is the default; a third; a half; or full): the car lasts the six stages as it lasts one, or wears faster. The records, replays and saved games of each value are kept apart: [Mods](Mod-rallies-and-cars#drive-a-rally-of-six-drives).
- **A rally may have six stages that are each a course a mod's program builds** (the connected mod's "Connected" rally: six countries, each joined whole, forwards in the simulation and backwards in the arcade, the arcade giving each drive a level of its own, "Connected 1" to "Connected 6", in the reverse order as the game's own rallies are; each stage with its own records and a map of its whole route, built when the stage is chosen if no build is kept): [Mods](Mod-rallies-and-cars#drive-a-rally-of-six-drives).
- **Mods can open the stage editor on a course their own program builds**, and the course is rebuilt as the player edits the mod's document: [Editor modes](Program-editor-modes#two-phases-on-a-built-course).
- **Opening the stage editor on a course a mod's program builds keeps the window answering** (a progress bar shows how far the program is, and Escape stops the build and goes back to the menu): [Editor modes](Program-editor-modes#two-phases-on-a-built-course).
- **The connected rally's replays have cameras along its roads**: the TV cameras of a replay stand along the built roads between the stages as they do along the stages (the car is no longer lost in a distant blur there, and no slanted ground face crosses the view where the stages' cameras meet the road): [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's land meets the foot of its walls**: no thin strip of what lies behind (the sky) shows between the road's land and its tree wall, fence or the stage's own wall where they meet: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The cars' headlights light the connected rally's stages as they light the game's own**: the game gives three of its stages (the Isle of Man's first, Kielder's second, Ireland's fourth) a full headlight colour as it loads them, because their own files give none or part of it; the rally's builder now does the same to those stages' preferences, so the first Isle of Man stage no longer stays dark ahead of the car with the lights on: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's land meets the stage's own land behind the fence**: the road's floor no longer runs on below and behind the stage's land: it ends on the stage land's front edge, with no step or hole at the join, and its tree wall stands on the height of the stage's: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's roadside has two sets of tree walls and one row of land**: the land between the road and the first tree wall is one face across (its picture no longer repeats every 8 m) while it is no wider than 16 m, and in equal faces of at most 16 m beyond that (one face across 30 m stretched its picture into streaks), and the third set of trees behind the road is left out where the rising land behind already closes the view: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's roadside has no streaked strips, no hole behind the stage's tree wall, no gap between the walls' ends and no shadow without a wall**: the land between the road's two tree walls keeps the width of the stage's faces (its picture no longer a streak a metre across and eight long), the floor behind the stage's own tree wall is laid from the first row (a hole showed the void there), the road's wall ends are moved onto the ends of the stage's walls they continue (a road's wall that starts inside a stage's wall is cut at it, the faces that only double it are left out, an end standing within 10 m of the stage's wall is drawn out to it), a stage's wall shadow left on open land where its wall was cut off is lightened, and the road's own land is shaded at the foot of its walls as the stages' is: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's land beside a join goes on in the stage's own cycle of pictures**: where a stage lays the land beside its road's edge strip one picture of a place after another along the route (Wales' second stage's moss and rocks), the road's first land face on that side takes up the same order from the join, fewer of them as the fade into the road's own land goes on; a fade at a road's finish also begins in the stage's pictures at the join, and no wall face of the road is a triangle with its picture cut (a row of a wall with no height at one end has no face): [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's roads blend into the stages' looks**: the floor behind the road's walls is as bright as the land it joins (no dark field beside a bright one), the stages' other pictures of the land lie as soft patches and not as hard-edged squares, the fades of the textures are a smooth blend along the road and not steps or bands (now one picture laid over the other, see the first entry), the gaps filled in the stage's ground before a joined end are a few faces that follow the gap's edges and not a fan of slivers, and more of the cracks between the stage's land and the road's are closed (also those where the road's land edge lies on the stage's at another height, through which the sky showed), no face the road's builder makes is half undrawn (a quad whose corners crossed was drawn as two triangles facing opposite ways; its corners are now put in the order that draws all of it), and the last row of the road no longer lies on the next stage's first road: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The connected rally's road takes the grade of the stage it leaves and arrives at, and the stages' walls left over no land beyond a join are taken away**: a road that began level from the end of a climb made a crest the car jumped from (it now eases the stage's grade out over 80 m), and a stage's walls and fences kept beyond its end that stood over a hole where the road turned away are no longer left in the air: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
- **The stage editor's picking skips hidden faces, edits several faces at once, and lights corners**: a face hidden with H cannot be clicked, boxed or reached with Alt+click until shown; with several faces selected the Face panel shows what they differ in as "mixed" and takes away, switches and textures them together as one undo step; the Light section sets, darkens or lightens the light of picked corners (kept in the edit list as `[[light]]`), and the connected rally's join editor has a *Light of corners* entry kind for the same; the join editor's marks (poles, crosses) fade with distance and hide behind the scene as its labels do: [Stage editor](Stage-editor#the-windows), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The join editor moves faces whole, and shows corner moves, merges and pictures over faces at once**: with faces picked (not corners), G, the handle, the arrow keys and the coordinate fields move the faces' corners together, and the faces that meet them at those corners follow (one *Move a corner* entry for each corner moved); a corner move, a merge or a picture over a face shows in the scene within about 0.2 s, where the whole scene was made again (1.5 s) after each: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The stage editor merges two rows of corners in pairs and collapses a strip of faces in one step** (Ctrl+Shift+J, and the Edit section's "Collapse the faces"; the faces left with no area are taken away; in the connected rally's join editor too): [Stage editor](Stage-editor#merging-in-pairs-and-collapsing-a-strip).
- **The connected rally's join editor merges up to 12 picked corners in one Ctrl+J** (it merged four at most): [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The join editor keeps the texture list's and the switches' changes of several faces as entries, the Item section offers no position for several faces, and the texture panel shows the fade pictures**: a texture from the list, or a switch (solid wall, no driving, wet), on the picked faces is a *Texture of faces* or *Switches of faces* entry of the joins document (one undo step); the Item section of several picked faces tells their count only; the texture panel of a built rally shows the thumbnail of the fade textures it makes (kinds 16000 and up): [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor), [Stage editor](Stage-editor#the-windows).
- **The connected rally's join editor is a mode of the stage editor** (opened from the mods list, with the editor's own keys: Ctrl+J merges corners, Del deletes faces from the built course, Ctrl+T gives a picture), its joins kept in the mod as documents (or in the player's store for a zipped mod), and the player's old `var/rc2k_joins.toml` read once into them: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **The stage editor and a mod's mode (the join editor) can put the car anywhere**: P enters place mode, a click on the ground or the road puts the car there, standing on the slope and facing along the course, and C (camera behind the car) follows it; a click on no face, a wall or beyond the stage's limits is refused with the reason in the status bar. The car is never driven, the place is not saved, and the next race starts on the start line: [Stage editor](Stage-editor#placing-the-car).
- **Editor calls of a mod's program have a wall-time limit of 1000 ms (20 ms for an overlay), and an overlay that is late is skipped for that frame instead of counting toward switching it off**; the stage editor's car makes no sound; the join editor's merge names the faces of each merge as the merges before it leave them, refuses corners already at one place, and keeps the overlay cheap: [Editor modes](Program-editor-modes#two-phases-on-a-built-course).
- **The GPU renderer, a 3D resolution up to 200 %, anisotropic filtering, anti-aliasing and sharp scaling**, on a second graphics page: [Graphics and the screen](#graphics-and-the-screen).
- **Frame rates above 100** (smooth frames), a frame limit: [Frame rate](#frame-rate).
- **Full play with a pad**, with the controller's own button pictures, profiles per controller,
  wheels, an H shifter and rumble: [Controllers and input](#controllers-and-input).
- **Plain stereo is the one way sound is placed**: the 3D sound and EAX options of the advanced audio page, their reverb rooms and the output's 3D placing are gone; an options file that names them loads as the same sound mode in plain stereo: [Sound](#sound).
- **Controller bindings that swap, clear and reset**: [Controllers and input](#controllers-and-input).
- **An on-screen keyboard** for typing with a pad: [Controllers and input](#controllers-and-input).
- **Auto-saving**: two switches on the advanced page, off at first, write each finished stage's replay and a
  championship's saved game on their own into auto files (twenty replays, ten saved games), shown as an "Auto" page of the
  replay and saved-game loading lists (the saving lists show the player's pages only): [Replays](#replays), [Saves and files](#saves-and-files).
- **Lobby passwords, ping, un-ready and `/kick`** to put a player out: [Network play](#network-play).
- **Computer drivers (bots) in network races**, switched by the host in the lobby: [Network play](#network-play).
- **A player who leaves a network race** has their car taken out of it, with a message to the others, and **the other cars on the map disc**: [Network play](#network-play).
- **A Discord status** on the desktop builds: the menus, or the stage, car and mode being raced, with the time elapsed: [Discord status](Discord-status).
- **A save code**: the player's saved games, car set-ups and best times (not the settings) as text and as QR codes on the options menu's new page, copied, pasted or read with a camera: [Save code](Save-code); the web build's saves page shows and reads the same QR codes ([Save code](Save-code#on-the-web)).
- **Delete all saved data**, a row on the advanced page (asked once, with a delay on Yes) for starting fresh where the folders are out of reach: [Menus and settings](#menus-and-settings).
- **Finding hosts over Tailscale**: [Network play](#network-play).
- **Playing through Steam** (in progress): [Network play](#network-play).
- **Add and remove mods from the mods page**: a zip (or a folder) picked with the system's file dialog, the browser's on the web, is checked as a mod and put into `mods`, listed off at once; a mod is removed after a question that names the mods needing it: [Mods](Mods#adding-and-removing-a-mod-from-the-page).
- **Network races on a stage of a mod**: every machine races the mod's course the host chose, and a later race of a stage of the game is the game's: [Mods](Mods-in-play#network-games).
- **Mods in a network game**: the host's mods that change play are the session's; a machine that lacks them takes them from the host if its player agrees: [Mods](Mods-in-play#network-games).
- **Replays rendered to a video**, from the viewer's camera button in a third row and from the command line:
  [Replays](#replays).
- **A render with no `ffmpeg` says so before it starts**, with how to get `ffmpeg`, and saves its numbered
  pictures about thirty times faster: [Replays](#replays).
- **A replay looks the same at every viewing** (camera cuts, lit roadside objects, particles): [Replays](#replays).
- **The render dialog, its progress panel and the notices scale with the screen** (laid out for 600
  lines and enlarged on a taller one, so they are not tiny on a 1440-line or a phone's screen); video
  rendering is a desktop feature for now: phones and the web build show no render button.
- **The replay viewer names the highlighted button**: when the highlight moves, its name shows above the
  buttons for a second: [Replays](#replays).
- **A replay format of its own** that records every car of a race, up to eight, the computer's and the other
  machines' cars of a network race included, so that they replay where they were: [Replays](#replays).
- **Three and four players on one screen**, a menu entry of their own in the single rally, the
  screen split in layouts the F2 key cycles: [In progress](#in-progress).
- **Straight into a race, a replay or the lobby** from the command line: [Running](#running).
- **Errors shown on a panel** in the window, and damaged files no longer ending the game:
  [Saves and files](#saves-and-files).
- **Mods**: folders (or `.zip` archives) in `mods` whose files replace the game's of the same name, switched on and ordered on the mods page (the options menu's last item), at once with no restart; a mod may ask for a version of the program (`game`) and for other mods (`depends`) and offer up to five settings (a switch, a slider, a choice) on a page of its own, one that decides how the game plays kept with replays and saved games, and some of its files may depend on a value; a replay or saved game plays with exactly its own mods: [Mods](Mods); a mod may list a program, a WebAssembly module the game will run in a sandbox (checked and hashed now, run by nothing yet): [Mod programs](Mod-programs).
- **Stage editor**: a stage opened on its own with a free camera (mouse and keyboard, or a gamepad with a cursor at the screen's centre) and a whole-stage view (every face from above, no draw distance, panned and zoomed) (a click on it puts the fly camera there), windows laid out as Blender's (an Item panel on the right with typed-in coordinates, a tool shelf on the left, a status bar, a help window), Blender-style keys (G grab with X Y Z, H hide, Tab faces / corners, Ctrl+J merge of corners to the first, last or middle, a drag draws a box that chooses what is inside (picking corners, every corner place inside it, each place picked once), the wheel moves the camera along the view), its faces picked and described, taken away or put back, faces and single corners moved with an on-screen handle or by exact nudges (the faces that share a moved point follow, shown), new faces and walls added (a wall is solid to the car, its ground carrying the game's wall bits), textures changed from a visual browser (thumbnails of every texture of the game and of the enabled mods, a filter, favourites and named collections kept in `var/rc2k_texture_sets.toml`: [Stage editor](Stage-editor#the-texture-browser)), objects taken away, the edit saved into a mod as an edit list that the stage loads with, collision included; several mods' edit lists for one stage apply together, the later of two that clash (or that both add) refused with the reason; and new stages of a mod, flat ground with a straight road or a copy, saved as whole courses, put in a mod's rally and raced with their own records and replays; a stage of a mod may have more than 256 textures (up to 1024, saved in an extended course file only when it needs it; they draw, animate and tint as the others, and come from other stages or from the modder's own PNG or PCX pictures): [Stage editor](Stage-editor#more-than-256-textures).
- **A rally whose course a mod's program builds is one stage in the menus** (one drive: one level of the arcade with one clock, one set of records with the time at every place), `--level 7` on start the mods' arcade levels: [Mods](Mod-rallies-and-cars#course-a-course-a-program-builds).
- **Rallies from the game's stages in mods**: a mod's `rallies/<id>.toml` adds a rally of six of the game's stages (any order, each way) to the stage choice of single rally and time trial, with records of its own in `var/rc2k_mods.toml`: [Mods](Mods).
- **Mod rallies in the arcade, and cars changed by mods**: the arcade's level choice lists the first six levels of the mods' rallies after the game's six levels (a rally of drives has a level for each drive), with scores of their own; a mod's `cars/<NN>.toml` changes figures of one of the game's cars, and a `cars/<id>.toml` adds a car (up to 14, in every car choice, the network game's included while the session's mods have them, in a replay or a saved game by its id): [Mods](Mods), [Car files](Car-files).
- **Mods that change play keep out of the game's records**: with a car patch, a new car or other play-changing files in force, times, scores and holders go to `var/rc2k_mods.toml` (a set of their own for each combination) and the game's `hst.dat` is left as it was; a network game is played with the host's such mods, which a machine that lacks them can take from the host with its player's consent, and the player's own come back afterwards: [Mods](Mods-in-play#network-games), [Mods](Mods-in-play#the-games-own-records).
- **Replays and saved games keep their mods**: refused when the mods that change play differ; a replay checker button in the viewer; saved games also in an own-format file: [Mods](Mods).
- **Linux, macOS, a handheld and (begun) Android** as well as Windows: [Platforms](#platforms). On Android the race has **touch controls** (a steering area, pedals, handbrake, gears, camera, lights, pause) and the menus take taps and drags: [Android](Android).

## What is underneath

The original was a 32-bit Windows program on DirectX. Its platform side was not copied:

| Original | Here |
| --- | --- |
| DirectDraw and Direct3D | SDL3 for the window; races drawn on the GPU (SDL's GPU device, OpenGL, or OpenGL ES on the handheld) or by a software rasteriser ([Drawing a frame](Drawing-a-frame)). |
| DirectSound | The game's sound code over a small mixer on SDL's sound output ([Sound and music](Sound-and-music)). |
| DirectInput | SDL's keyboard, gamepad, joystick and haptic support ([Input](Input)). |
| DirectPlay | A protocol of this project's own ([Network messages](Network-messages)). |
| The system's film player | The project's own decoders in Rust ([Films](Films)). |
| Windows, 32 bits | Windows (32 and 64 bits), Linux, macOS, a handheld ([Platforms](Platforms)). |

## Graphics and the screen

- **Renderer.** The race is drawn on the GPU by default: SDL's GPU device first, then OpenGL 3.3,
  then the software rasteriser, each if the one before does not start. `--renderer gpu | gl |
  software` (or `RC2K_RENDERER`) chooses; the options' "advanced" page has a "renderer" row that
  swaps it at once on the desktop. On the handheld, OpenGL ES.
- **Mipmapping** (the graphics page's switch, off at first) now works on every renderer: far
  textures are drawn from smaller pre-reduced copies on the GPU renderers and the software one
  alike.
- **Two graphics pages**: the first keeps the game's own rows (video card, resolution, buffering,
  mipmapping, lens flare, reflections, car shadows, car detail, highlights) and the screen row, with
  "test new mode"; a "more options" button opens the second, which holds the rows added since (rain
  and snow, frame limit, 3D resolution, HUD area, anisotropic filtering, anti-aliasing, sharp scaling); there
  the same button reads "first page" and comes back, as on the advanced page; "test new mode" is on both,
  and "back" leaves the page from either. Pad, keyboard and mouse move through both like the other pages.
- **Video card** (graphics page 1): the row, greyed in the original, names the graphics card the
  GPU renderer runs on and, where the system lists more than one (a laptop's integrated and
  discrete cards, two discrete cards), steps through them with the left and right keys; "test new
  mode" then makes the renderer again on the card chosen, and it is kept in `var/rc2k.toml`. With one
  card the row only names it, greyed; with the software rasteriser it says so. The log's `render:`
  lines name every card the system lists and the one the renderer got.
- **Rain and snow** (graphics page 2): on or off
  for the next race, kept in `var/ral.cfg` as before.
- **3D resolution** (graphics page 2): the race's 3D is drawn at 50, 75, 100 (the default), 125, 150,
  175 or 200 % of the screen's size. Below 100 it is enlarged; above 100 it is drawn larger and
  scaled down, which smooths the edges (supersampling). The dashboard and the texts stay at full
  size. The handheld no longer draws at half size by itself: set the row to 50 %.
- **Anisotropic filtering** (graphics page 2; off by default): 2x, 4x, 8x or 16x, up to what
  the graphics card takes. Textures seen at a slant (the road, the grass) stay sharper into the
  distance; the smaller levels of a picture are then blended across (trilinear); the OpenGL renderer makes the
  smaller levels of its textures for it even with mipmapping off, as the driver filters anisotropically
  only across levels. On the GPU
  renderer (Vulkan, Metal) and the OpenGL renderer on a PC; the software rasteriser and the
  handheld's GL ES show the row greyed. Kept in `var/rc2k.toml`; off, every picture is the same as before.
- **Anti-aliasing** (graphics page 2; off by default): multisampling of the 3D at 2x, 4x or 8x, up to what
  the card takes, smoothing the edges of the 3D (the car, the fences, the signs) without the cost of
  a larger 3D resolution. The 3D is drawn into multisampled targets and resolved before the 2D is
  drawn over it, so the dashboard and the texts are unchanged. Same renderers as
  above; off, every picture is the same as before.
- **Sharp scaling** (graphics page 2; off by default): with the 3D resolution under 100 %, the
  small 3D is enlarged over the screen with the nearest pixel, which at 75 % makes some pixels one
  screen pixel wide and some two (a staircase on every slanted edge). Switched on, each pixel keeps
  its colour across the middle of its width and blends into its neighbour only across the edge,
  in the width of one screen pixel: crisp where the scale is a whole number (at 50 % the picture
  is the same as before), smooth where it is not. All three renderers (GPU API, OpenGL,
  software). It does not change a 3D drawn larger (which is scaled down with a smoothing filter),
  the frame's stretch to the window (done by the window system) or the menus' 3D. Kept in
  `var/rc2k.toml`; off, every picture is the same as before.
- **Screen sizes.** The resolution list holds the monitor's own modes, the usual sizes of 4:3,
  16:10, 16:9, 21:9 and 32:9 that fit the desktop and those of the game's eight that fit it, each with its ratio, listed by width, then height (the
  same order on every platform, a phone's or a page's own size included). Any
  other size can be set with `custom_width` / `custom_height` in `var/rc2k.toml`. No size larger
  than the desktop is offered: a saved race size that is (the game's 1920 x 1280 on a 1080p
  screen, say) is replaced at start by the largest size that fits, shown as chosen on the page and
  kept in `rc2k.toml` from then on (the log says "the saved race size ... is larger than the
  desktop"); when the desktop's size is not known nothing is changed. 16-bit screen
  modes are gone: the screen always has 32 bits a pixel (an old 16-bit choice becomes the same
  size at 32 bits). On an iPhone or iPad the list holds the screen's own pixel size (the race fills it
  edge to edge, the HUD keeping clear of the notch) and its 3/4, 2/3 and 1/2, and the race starts at the largest no wider than 1920.
- **Tall screens.** On a window narrower than 4:3 (a phone held upright, a window dragged
  narrow) one player's race HUD keeps its shape and its normal size instead of being squeezed
  sideways, where the original stretched its 800 x 600 layout over the screen and made the
  round dials and the map ovals: one scale (the height over 600, what a 4:3 screen of that
  height has) goes both ways, the dial and the map keep to the left and right edges as they do
  on a wide screen, and a piece keeps to the top, the bottom or the middle of the screen by
  where it lies in the layout. The HUD keeps that size as long as the dial and the map stay
  clear of the car in the first chase view (down to a width of about 0.73 of the height, the
  car's width measured on the widest of the game's cars); a narrower screen shrinks the HUD
  just enough to keep clear, so on a phone it never covers the car. The notice strips and the
  rear-view mirror follow. Split screens on a narrow screen keep each part's layout whole
  across the part's width. A 4:3 screen is the layout itself and draws as before.
- **Wide screens.** On a screen wider than 4:3 the 3D keeps its field of view up and down and
  shows more to the sides; the HUD keeps its 800 x 600 shape with its pieces in the corners and
  edges. The graphics page 2's "HUD area" row (the whole screen at first) confines the HUD to a
  centred 4:3, 16:9 or 21:9 box. With one player the progress bar along the top keeps to that
  box (the whole screen at first, so it runs over the whole width): its end caps, with the clocks, the car's icon and name, keep to
  the box's edges and its middle stretches between them, and its dark band reaches the
  screen's own edges on both sides, so the whole top edge is filled in every setting; the marker stands at the same place as the parts for its progress, so it meets a part's end and reaches the bar's end at the finish on every screen shape. With two players the one progress bar
  (shared at the top, or at the divider when one is above the other) does the same, and side by
  side each player's HUD lies in their own half of the screen as one player's lies on a wide
  screen (dial at the left corner, map at the right, the box applying inside the half); in two,
  three and four players' split screens each map disc shows the other players' cars as markers in
  their stage-bar colours (not the computer's), placed for its own player's car; three
  and four players' HUDs are the one-player HUD in each part, laid out by the part's own shape and kept inside the box. The messages of the race (the question to retire, "get ready" and the others) show in every part, centred on it, for two players side by side on a wide screen as for three and four. The course is not cut at the sides
  by the 4:3 view's cone, nor are the cars' bodies (a car toward a side of a wide view is drawn
  whole, not as its lamps and shadow alone), and a big wall whose first corner lies outside the
  cone is kept when another corner reaches into it. The cells outside the 4:3 cone are no longer
  left out at all on views wider than 16:9 (a record's faces reach far from its cell, into a wide view: a forest's tree wall ended in a slanted
  edge at 32:9). Checked on a 32:9 view against a build that draws everything: nothing left out;
  the draw takes about 8% more CPU time a frame there. The loading screen, the roadside tyre change and the replay viewer keep
  their 4:3 shape in the middle: the loading picture has the menus' blurred wash beside it, the
  tyre change's dark backdrop and the replay viewer's bars span the whole width.
- **A window you can resize.** In window mode the window can be dragged to any size (320 x 240 at
  the least). Once it has stayed still for a moment, the size becomes
  the race's size: the next race is drawn at it (the 3D on the GPU, the OpenGL and the software
  renderer alike), the graphics page's "resolution" row shows it as "1234 x 777 (window)", and the
  options keep it as the race size. Dragged during a race, the race's frame is made again at the
  new size at once and fills the window, with the HUD and the mirror laid out for its shape as on
  a wide screen (no black bars). Between a race's loading and its start the resize waits for the
  start. Choosing a listed size on the page still sizes
  the window. Full screen and borderless are unchanged.
- **Screen row** (graphics page): window (the default), full screen or borderless. **Alt+Enter**
  toggles between a window and full screen at any time.
- **One window size.** The window keeps the race's screen size from start to end; the original
  switched the display between the menus and a race. The menus are still drawn at 800 x 600 and
  shown scaled in the window, centred, keeping the 4:3 shape. On a window of another shape the
  space beside the menu is the menu's own background picture, scaled to cover, blurred and
  darkened. The menus' 3D models (the main menu's key and signpost, the helmets, the car
  carousel) are drawn sharp at the window's size on the GPU renderers.
- **Replacement textures.** A texture can be replaced by a picture of any size: a PCX of the same name
  at a larger size, or a `TX0900.png` beside it (PNG wins), drawn sharp by the GPU renderers (SDL's GPU API, OpenGL, GL ES and the web build; off on the handheld unless turned on); the
  game keeps a copy at the texture's own size for everything else. What the game paints into a texture
  (mud on a car's body as finer specks, the windscreen's drops, the HUD's pages) is drawn over its big
  picture. [Replacement textures](Replacement-textures).
  `hires = false` shows the copies on the GPU too. The high-resolution set is a mod (`hires`): finding it
  at start takes a moment (only the pictures' headers are checked) and its copies are made in the background.
- **Skid marks.** A tyre mark is no longer laid twice in one place when the frame rate is above
  the simulation's 100 ticks a second (it showed as dark squares).
- **Helmets** on the in-race options page are textured.
- A **loading bar** is shown while a stage loads, and the loading picture is shown once.
- **Screenshots and snapshots are PNG files**, not PCX, and **all go into `savedata/snapshot/`**
  (the screenshot key's too, which the original put in the game's folder), each numbered one past
  the highest already there, so a new session no longer writes over the last one's pictures
  ([Screenshots](Screenshots)).
- The rectangle fill the original never drew at 32 bits works, so message boxes have backs and
  the installer's percentage and the tyre change's texts are cleared before they are redrawn.
- The 3D resolution and screen options only change how a frame is drawn: the simulation, and so
  every replay, is the same.

## Frame rate

- **Frames follow the display's refresh**: one frame for each refresh (60 a second when the rate
  is not known), where the original slept a fixed 16 ms. The race still moves 100 times a second
  and its speed does not depend on the frame rate.
- **Smooth frames** (the advanced page, on at first): on displays faster than 100 Hz the frames
  between two of the race's ticks are drawn blended between the last two, so motion is smooth at
  120, 144 or 240 Hz. The picture is up to a tick behind the simulation. Rain and snow on the
  windscreen appear at most once a tick, so a faster display gets no more of them.
- **Frame limit** (graphics page 2, the display's own pace at first): no limit, the display's pace,
  30 or 60 a second, or the rates that divide the display's refresh (a half, a third, a quarter;
  with smooth frames the display's own rate and its half, up to 1000 a second).
- The program starts in under half a second: the pauses the 1999 start-up made are gone.

## Menus and settings

- **The installer takes folder paths of any length**: the original refused a folder of 255 characters or more.
- **The installer keeps the folder's case**: a folder typed as `C:\Games\RC2k` is made and recorded
  with that spelling (the original lowered every letter); folders are still compared without case.
- **Mods** (the options menu's last item, before "back": its own page, with the advanced page's look): one row for each folder in `mods`, with its state (on, off, refused with the reason, folder missing), and rows under them that add a mod from a zip or a folder and remove one; Enter switches a mod (one that offers settings opens their page instead: a row for the mod itself and one for each setting, left and right step a value, at once), left and right move it in the order its files are looked in, at once (what the mod's files were read for is read again); a picture, sound or model the game could not use refuses the mod with the file's name: [Mods](Mods).
- **Stage editor** (the last row of the advanced page's first part, on the builds with the debug window): Enter shows a list of the stages (the game's, the mods', "new stage") on the replay slots' screen, and the one chosen opens in the editor: [Stage editor](Stage-editor).
- **Long names in the mods' lists**: the mods page's list of a mod's menu entries uses the page's width up to its right margin, with the caret at the right end of the row; the stage editor's list of stages shows a mod mode's target as "Joins: Wales, forwards" and fits each name to its room: the whole width of the page when no name stands beside it in the same row, on every page alike, else up to the second column. A name that does not fit is cut between words with `..` (first without its "Joins: " label), never in the middle of a word or after a dangling dash.
- **Advanced** (an item after the original's on the options page, and on the in-race options):
  rows for the renderer, the number of drawing threads, "smooth frames", "buttons in the quit
  question", and the switches that lived in `var/ral.cfg` shown as the feature they control:
  frame counter, films, screenshots, non-linear steering, automatic neutral,
  "saving after every stage" (`sensiblesaving`: every
  stage's review screen offers saving, not only the one before a service), "auto-saving replays" and "auto-saving
  progress" ([Replays](#replays), [Saves and files](#saves-and-files)), and, on a second part of the page reached by its "more" button ("first page" comes back), "controls from saved games" (whether a loaded championship brings its own
  keys, controller set-up and gearing, or keeps the players' current ones) (some take effect at the next race or start, and the row says so). "Apply"
  writes them ([Running and options](Running-and-options), [Settings files](Settings-files)).
- **Delete all saved data** (the last row on the advanced page's second part): for starting
  fresh on a phone, in the browser or on a handheld, where the game's folders are not at hand.
  It asks one question (it says what goes: saved games, replays, best times and settings, and
  that it cannot be undone) with No chosen to begin with; Escape and closing the window answer
  No, and Yes is dimmed with a countdown and cannot be chosen for the first 5 seconds. On Yes it
  deletes everything in `savedata` and everything in `var` except `ral.zog`, `install.cfg` and
  `logfile.txt`, tells the player in one line, and closes the game; the next start is a first
  run, with the default settings and no saves. The game's own data (`files`, the language
  files, the program) is never touched. See [Settings files](Settings-files#deleting-saved-data).
- **Settings are saved when a page is left**, not only when the game ends, so a crash keeps them.
  Options are kept in a readable text file, `var/rc2k.toml`; the original's `var/ral.dat` is
  read when the new file does not exist ([Options files](Options-files)).
- **The menu after a stage opens the options**: audio, display, advanced, and the players'
  details (names, country, camera, co-driver, units, keys, controller and buttons pages, visual
  preferences). The original offered fewer. The network lobby has the same page ("settings").
- **Film volume** (the volume page's last slider, above the music switch) sets the intro and logo
  films' sound; **sound when not in front** (the sound page, off at first) keeps the sounds going
  while the window is behind.
- **Network settings** have "port" and "host password" rows ([Network play](Network-play)).
- **Typing** (names, saved game, replay and set-up names, network settings, chat) takes any
  character the Windows-1252 code page has, whatever the keyboard's layout (input methods work too;
  the game's own keyboard layouts no longer type into fields).
- **Language texts** this game adds to the original's come from one file per language,
  `assets/locale/<language>.rc2k.toml`, built into the program, with English for a language that has none ([Language files](Language-files)).
- The fixed pauses between screens keep their length, but a key or a pad's button ends them and
  the window answers meanwhile; closing the window anywhere ends the game properly.
- The Portuguese build's texts: the tyre change's title is no longer cut at its ends.

## Controllers and input

Everything is on [Controllers](Controllers) and [Input](Input); in short:

- **The number row works as the F keys in a race** (1 .. 0, minus, equals for F1 .. F12), and **a modifier picks the player** the
  view keys act on, with the F keys too: Ctrl the second (as before), Alt the third, Shift the fourth, for keyboards and browsers where the F keys are awkward:
  [Input](Input#keys-in-a-race).
- **The whole game works with a pad**: menus, questions, the credits, the replay viewer, the
  network lobby (the shoulders are Tab), any-key waits (South, East, West or Start). A held
  button repeats as a held key does.
- **Controller pictures.** Menus and screens show the buttons of the controller in use as pictures
  (Xbox, PlayStation or Steam Deck set, chosen from what SDL reports; numbers for plain
  joysticks). The controller page's "button icons" row switches them; the advanced page's "buttons
  in the quit question" row does so for the race's leave question and the tyre change's prompt.
- **Engine vibration switch.** The force feedback of a car nearly still follows the engine in the
  original; the controller page's "engine vibration" row (on at first, set for each player and
  controller) leaves that out, so a wheel feels
  only the road: [Controllers](Controllers#engine-vibration).
- **Bindings that swap, clear and reset.** On the buttons page, learning a button or hat direction
  that another driving action already has swaps the two (as the keyboard page does), so a button
  never drives two actions; the H shifter's gears and the menu controls swap inside their own
  groups. Delete or Backspace, or a pad's Back held for a second, clears the row being learnt,
  and a "default controls" item puts the controller's profile back to what a newly chosen controller gets: [Controllers](Controllers#setting-up-a-controller-for-driving).
- **On-screen keyboard** for typing with a pad: below or above the field, one tile a key, the
  typed text in a line at the top (stars for a password), pages of symbols and accented letters.
  A system with its own screen keyboard shows that one instead.
- **Profiles.** Each player keeps a profile for every controller used: bindings and per-axis
  settings. A controller known by name starts with its own bindings and button pictures (the
  FANATEC Wheel: pedals, paddles, H shifter and PlayStation pictures; [Controllers](Controllers#profiles)). The controller page has "axes" (a live bar for each axis; dead zone, range, response
  curve, invert, and a wheel's full rotation, 900 degrees at first) in place of the original's axis
  mode and dead zone items. The buttons page binds steering, accelerate and brake to any axis
  and the rest to buttons or hat directions, and has a last page of **menu controls** (enter, back,
  up, down, left, right, the third answer, Tab).
- **H shifter**: the "H shifter" switch gives gears 1 to 7 and reverse their own bindings; none
  held is neutral.
- **Learning a control** measures each axis from where it rested, so a pedal that rests at the
  end of its travel (a wheel's clutch) is not taken for a direction held.
- **Wheels** work in the menus: the hat moves, the second button enters, the third goes back.
- **Hotplug.** A controller plugged in while the game runs can be chosen and driven with at once;
  one unplugged and plugged back takes its place again. Force feedback effects are set up again.
- **Rumble.** A pad with only rumble motors rumbles for the engine and knocks, at the strength of
  the controller page's force feedback row.
- **No force feedback in replays.** A replay played back shakes no wheel, pad or phone: its
  effects stop when it begins and start again with the next race (the original's effects went
  on following the cars).
- **Pause** (a key or a button) asks the same "leave?" question as Escape, where the original
  waited for a key.
- The developers' debug pages are a window over the game ([The debug window](The-debug-window));
  not on 32-bit Windows or the handheld. Its Driving tab puts the computer driver at the players'
  wheels and runs the game 1x to 16x, at any moment of a race; a race the computer drove does not
  count for the times and records, and a replay of it plays back as driven. Its Teleport tab puts
  the first player's car on a checkpoint (a click on the plan of the line, a number, the stage's
  start); a race with a teleport does not count either and its replay is not saved
  by itself. A computer driver that stalls twice in one place is put on 20 checkpoints on,
  as a teleport (its replay is then not saved either).

## Sound

- The sound page's levels have names of their own in the options file (`general_volume`,
  `menu_music_volume`, ...); a file from an earlier build starts these from their defaults once.
- The game waits less on the audio thread, so a stage starts and a race ends sooner.
- The engine sounds play as the original's plain loops, and there is no reverb: both were tried
  and taken out.
- Sound is placed by volume and pan only (plain stereo). The advanced audio page has quality,
  channels, Dolby and sound when not in front; the original's 3D sound, EAX (reverb rooms) and the
  voice manager of the sound card are gone with the output's own 3D placing, and so are the
  `ignoreds3d`, `ignoredsv` and `ignoreeax` settings (still accepted in a settings file and
  skipped). An options file that names a 3D, hardware 3D or EAX sound mode, or the page's 3D and
  EAX switches, loads as the same mode in plain stereo ([Options files](Options-files)).
- The game's CD audio is gone (the music is the game's files). The first logo film, `allogo.avi`,
  shown only on 16-bit screens in 1999, always plays.

## Racing and the HUD

- The **tyre change's** title and prompt are drawn at the font's own spacing, centred, with the
  button's picture on a pad; the second player's too in split screen.
- The **pause binding** (a button on a pad and a key on the keyboard) asks the same "leave?"
  question as Escape, in place of the original's plain pause that waited for a key. The race still
  pauses until a key when its window stops being the active one.
- The race's **leave question** is drawn at the timer's size on a dark plate, with the pictures of
  the buttons that answer it.
- A **mod stage may be cut into sections** (a `sections.toml`): each has its own look (sky, light, fog, rain or snow) that changes
  gradually from one place to another, and its own time at its end (the progress bar stays divided at the timed gates) ([Course sections](Course-sections));
  the game's own stages are one section and unchanged.
- A **course may be longer** than the game's own stages: up to 24576 checkpoints (the game's
  longest has about 5100), as many replay camera faces to a set as the course has (the game's
  room was 1024 in use, 2048 at most), 524287 faces (the game's
  room was about 262000), and the panel's distance goes on past 65.5 km along the line instead of
  starting again. The game's own stages, replays and saves are unchanged.
- A **race time of an hour or more** (the connected rally's runs last over an hour) shows on the HUD's time panel as
  H:MM:SS (hundredths left out) in place of starting again from 0:00; the longest shown is 9:59:59. The game's own
  stages never reach an hour and show as before.
- A **mod's drive that is a whole race** (a rally of drives, like the connected rally) has its name alone on the stage
  line of the results and times pages, in place of "stage 1/6: name".
- The **windscreen Pong** can be played: the bat follows player 1's steering.
- The **computer drivers are shuffled** at a championship's start as the game meant, and a
  race's other **hidden slips** were put right ([Fixed bugs](Fixed-bugs)).
- A race can start straight from the command line ([Running and options](Running-and-options)).
- A **mod's HUD pieces** are drawn after the game's own HUD, for each player's view (the whole screen, or the player's part of a split screen), anchored to the view's corners, edges and middle so they keep to them on any screen; the mod's page lists each piece with who sees it, its size and its place ([Interface programs](Program-interface#hud-pieces)). Without such a mod the frame is the game's alone.

## Replays

- **A replay has no length limit.** The own format held 90 minutes (5400 blocks); the index of a longer
  replay is made as long as the race, with a trailer that says so (a replay of 90 minutes or less is
  written as it always was). The tables the viewer edits with (places, cameras, undo, clipboard) grow
  with it; a 3 hour replay takes about half a megabyte of them. The viewer's panel shows a time of an hour or more as H:MM:SS (the hundredths left out; the original's replays never reached an hour). [Replay files](Replay-files#the-file), [Fixed bugs](Fixed-bugs#the-replay-viewer-hid-the-hours-of-a-long-replays-times).
- **Auto-saving replays.** The advanced page's "auto-saving replays" switch (off at first; `auto_save_replays`
  in `rc2k.toml`) saves the replay of each stage the player's car finished, in any mode that records one, as the
  replay menu's save would (the same files and formats: the own format, and the 1999 one beside it where it can hold
  the race), into one of twenty files `savedata/replay/auto0` .. `auto19`. Once all twenty are in use the oldest is
  replaced. The replay load list has a sixth page, "Auto", that shows the twenty newest, newest first,
  named by the car, the stage and the time of day ("206 WRC Hafren 14:07", with "S3" after the stage's name in a
  championship, for the stage's number in its rally). The page can be loaded from and watched. The saving screen
  has no such page: its page steps stop at the last of the hundred slots, and it opens on that page when the
  Auto page was the one shown last. With the switch off nothing changes: the files and the
  hundred slots are never touched.
- **A saved replay shows the race's places at the checkpoints.** The original placed a replay's
  checkpoint times against whatever rivals the game held when the replay was watched, so a replay opened
  later showed other places than the race (46th for a 1st, or none in a time trial). A replay of the own
  format keeps the race's rivals and league table and shows the race's places; see
  [Fixed bugs](Fixed-bugs#a-saved-replay-showed-other-places-at-the-checkpoints-than-the-race).
- **A replay just opened shows its layout before it is played.** In the original a replay opened from the
  menus (or after a race) was drawn, until it was first played, as the race the game held last: one view of
  the first car, whatever car or layout the car item chose. Here the still frame shows the chosen car, pair
  or group (in its arrangement) at once; see
  [Fixed bugs](Fixed-bugs#a-replay-viewers-still-frame-ignored-the-layout-until-first-played).
- **The viewer names the highlighted button.** The original's viewer has only pictures on its buttons. Here,
  when the highlight moves to another button (the arrows, the pad, and when the viewer opens on its play
  button), the button's name shows centred just under the render button, so it hides nothing of the panel, in the
  style of the car's warnings (their font and its dark outline, no box, as large relative to the screen on a
  5120 x 1440 window as on 800 x 600), for about a second, then fades out over a quarter of a second, on the software
  renderer too ("play", "back 1 second", "set the first
  mark here", "next car or layout", "save the replay", "render to video", ...). The names of the three buttons
  that change something say what pressing them does next: the HUD button of a car ("show car 1's HUD" or "hide
  car 1's HUD"), and the speed button ("replay speed: half"). While a camera is being edited the label tells
  the keys of the edit. Nothing shows while a replay plays, and a video rendered from a replay has no label. The
  texts are our own, in `english.rc2k.toml` and `portuges.rc2k.toml` (`viewer.tip_*`).
- **Replays can be rendered to a video**, with its sound: the viewer's "render to video" button
  (a third row under its two rows of buttons, showing the snapshot button's camera) opens a dialog
  in the error dialog's style before anything is rendered. Its rows, changed with Left and Right
  (Enter steps them on; the mouse clicks them): the video's **size** (the screen's own, or any
  resolution the graphics page lists: the game's sizes, the monitor's modes, the usual sizes that
  fit the desktop and a size set by hand), the **frames a second** (the rates of the graphics
  page's frame limit, and 30 and 60 whatever it lists), the **part** (the whole replay, from the
  place shown to the end, or between the viewer's marks when they are set), the **quality** (low,
  medium, high, best: the encoder's constant rate factor 28, 23, 18, 12), the **encoder** (automatic:
  a graphics card's H.264 encoder when one works (up to 4096 pixels wide), else its AV1 encoder,
  which makes a render about three times faster; or the software one only) and the **sound**. The
  folder and the file's name (`savedata/videos/replay_<date>_<time>.mp4`) are shown; they cannot
  be edited here (`--out` names any file from the command line). "Render" starts, "cancel" or Escape
  leaves the viewer as it was. The size, rate, quality and sound are kept in `var/rc2k.toml`
  (`[display.video]`) for next time; the part is not. The video is **drawn at the size chosen**
  (1440p or 4K are real 1440p and 4K frames, not an enlarged screen): the game starts a second copy
  of itself, with no window and no sound device, on a copy of the replay as it is viewed (edits
  included) in `savedata/videos/`, and the viewer waits behind a panel with a bar, the frames written, the speed, the time left
  and a cancel button. Cancelling (button, Escape or a click) ends the copy and removes everything it
  wrote; when it ends well a notice says the video is ready, and the viewer is where it was. The
  copy does not save the options or the best times. Without an `ffmpeg` on the path the frames are
  numbered pictures: pressing "render" first opens a question that says no video can be made, that the
  pictures are much slower and large (about so many MB for each second of the replay at the chosen size), how
  to get `ffmpeg` on the system in use (the package manager on Linux, `ffmpeg.exe` beside `rc2k.exe` or on the
  PATH on Windows, Homebrew on macOS), and offers "save the pictures" or "cancel" (back to the dialog); the
  progress panel then says "saving pictures: no ffmpeg", and a notice at the end gives the folder's name.
  The pictures are encoded on several threads (the processors less one) with a fast filter and deflate level,
  so they come about 30 times faster than before (about 200 frames a second at 1920 x 1080 on a 16-thread
  processor, instead of 6) and about a quarter smaller. A notice also says when the encoder
  stopped (its first message), when the card's encoder made a damaged picture and the video was
  rendered again in software, and when the sound could not be joined. From the command line, `--render-replay <slot|file> --out <video> [--size WxH]
  [--fps N] [--quality low|medium|high|best] [--no-sound] [--from SECONDS] [--to SECONDS]` does it
  without a window (the part ends at the whole second after `--to`). The video is written through an
  `ffmpeg` on the path (H.264 with AAC sound when it has them).
- **A replay looks the same at every viewing.** The random numbers of a viewed replay (which roadside
  objects light up, the replay camera's cuts, the mud on the car, the particles) start from the
  seed the replay's header records, not from the time as in the original, so watching it twice, or
  rendering it to a video twice, gives the same pictures (night frames included). It is the same
  for both replay formats; the race itself is not changed.
- **Replays and saved games made with mods** (see [Mods](Mods)) keep the mods they were made with and are refused,
  with the reason, when the mods that change how the game plays are not the same. The viewer has a **mods** button
  (a replay checker) that says what a replay was made with. **Saved games** are also written in a file of the
  project's own format (`svgameNN.rc2s`, read back first); the original's file is still written beside it for a game
  played with no mod that changes play, byte for byte as before.
- **`--replay <slot|file>`** starts a saved replay at once, `--then menus` or `--then quit`.
- **Every race is recorded in a replay format of its own** (see [Replay files](Replay-files)): up to eight cars,
  all of them recorded, the computer's cars and the other machines' cars of a network race too (their motion is
  recorded as this machine showed it, so a network replay shows each car where it was and no longer drifts).
  Saving a replay writes it in this format (`replayNN.rc2r` in `savedata/replay`) and, when the original's format
  can hold the race (one or two players, none on another machine), also in the original's beside it, byte for
  byte as the original wrote it. The replays list marks a slot "old" after its name when it holds only the original's file, a new slot shows its name alone; a slot with both
  files loads the new one, and a slot with only the original's file (one copied in) loads that as it was. Old
  files play as they always did. A recording takes about 130 KB a minute for one car and up to about 2 MB a
  minute for eight cars of which seven are driven elsewhere. Every car of such a replay is drawn with its own model (the original's header names four), and in a network race's replay every player's car's headlights light the road in every view, followed in one view or split between players (as in a split-screen race); the viewer draws with the player's graphics options, as a race does. A replay of the new format can be 90 minutes long (the original's was cut at 30); its original-format twin is cut at 30 minutes.
- The viewer's **car item** goes through the **players** only (a race's human players, also those on other
  machines), never a computer car; the computer's cars are still drawn and drive in the replay. It also
  works for a network race's replay and for races of more than four players. The item's picture shows the
  number of the car followed: the panel's pictures hold only 1, 2 and both, so the third to the eighth car are
  the first car's picture with its digit covered and the number drawn over it in the game's heavy font (the font's
  letters without their outline, black, as large and where the panel's own 1 and 2 are). Every layout has a picture
  of how it splits the screen: the two-player layouts show the box split upright for the players side by side and
  across for one above the other (the original showed each pair's picture for the other split); the fifth and
  sixth as a pair have the pair pictures with 5 and 6 in place of 1 and 2; a group of three or four is the box
  divided as the screen is in that layout's arrangement (one across the top and two below, rows,
  columns or quarters, the fourth quarter of three players left empty), with the pair pictures' own dividers, each
  part with its player's number, the digits as high as the smallest part leaves room for (as the pairs' where the
  parts are as big as a pair's). The pictures take the item's colours as the others do. The camera buttons (and the
  camera names in the bar above) act on the car the layout shows, also the fifth to the eighth, and their icons show
  that car's number in place of the fixed 1 and 2; in a split of three or four parts two more camera buttons lie on
  either side of the render button, for the third and fourth part. The choice for the fifth to the eighth car lasts
  while the viewer has the replay open and is not saved in the file; until it is made they start on the same camera
  as the first four cars.
- A replay of **more than two cars** (three or four players on one machine, or a network race with other players
  and bots) is **heard with every car**: each car's engine, tyres, gear changes and knocks, the nearest loudest
  (heard from the followed car in one view). One- and two-player replays sound as before.
- A replay of **three or more players** can be watched **split between players**: after the single players the
  viewer's car item offers the groups (in place of the two-player layouts, which only a two-player replay has),
  each player in a part of the screen with its own HUD, map and car icon, shown with the viewer's HUD switches as
  in the other layouts (the third part with the left one, the fourth with the right): for a local split-screen
  race "all" as it was raced; for a network race or one of more than four players the first four players, and for
  six, seven or eight players also the rest: the fifth and sixth as a two-player split (side by side or one above
  the other, as the first two), the fifth to the seventh as a three-way split, the fifth to the eighth as a four-way one. The groups' parts take their cars' own camera choices as far
  as the replay has them. Each group of three or four comes in **every arrangement** a split-screen race of as many
  players has, one after the other on the car item, the race's default first: three players one across the top and
  two below, three rows, three columns, quarters (the fourth quarter showing the course's map); four players
  quarters, four rows, four columns. The arrangement is kept in the replay's blocks, so a saved replay shows its
  groups as they were chosen, and a split-screen race's replay opens in the arrangement it was raced in; the split
  chosen for races is left as it is.
- A **network race records a replay** like a single race; the lobby then offers "save replay". A replay that
  cannot be saved or read shows a notice instead of ending the game.
- Old replays are read as they are, and replays saved here play in the same way on every system.
  A race of three or four players earlier wrote a replay of version `0x50401`; those are still read.

## Network play

Details on [Network play](Network-play). The protocol is this project's own, so the program plays
against other copies of itself and not against the original; TCP/IP is offered (no modem, serial
or IPX connection), and Steam when Valve's library is beside the program (it is loaded at run time, so there is no separate build).

- **Password**: a host can lock its session; the session list marks it "[locked]" and a joiner is
  asked for the password. It is checked without being sent.
- **Ping** is shown after each player's name in the lobby. **Un-ready**: the ready button becomes
  "not ready" and takes the ready back before the start.
- **Finding hosts**: with no address typed, the search also asks the peers of a Tailscale network
  and the last host joined, so a host over Tailscale is found with no address.
- **Bonjour**: hosted games are announced over Bonjour (mDNS) and the search listens for them
  beside its broadcast, so an iPhone (no broadcasts for apps on iOS) and networks that drop
  broadcasts find their games with no address typed.
- **The host's stage** is shown to everyone, every machine's loading progress is listed while a
  stage loads, and "NN%" shows a racing player's progress in the lobby; the chat is in one order
  on every machine. The other cars appear on the progress bar.
- **A player who leaves a race** before finishing has their car taken out of it on every other machine and the others are told ("<name> left the race", in the style of the car's warnings: the race's message font with its outline, no box, blinking); a finished player's car and time stay. The map disc shows the other players' cars (not the bots'). The loading screen's list of progress is a framed box inside the picture, at the left and half way down ([Network play](Network-play)).
- **`/kick <name>`** in the chat: the host puts a player out.
- The lobby has a "settings" button and, after a race, "save replay".
- **The lobby names the session's mods** above the players' table ("mods: a, b"), and says "no mods"
  when the session has none, also when no mod is installed: [Mods in play](Mods-in-play).
- **The lobby's stage name** is on the line of the table's headings, in their font, not over the picture at the top left.
- **Computer drivers in network races**: the host's "bots" button in the lobby adds up to seven computer-driven cars to the race, as the arcade has them, from the grid or, with the "start" button, spread on the course like the arcade's opponents, half a sector apart; they are not on the map disc, the stage bar or the players' table (a label in the lobby tells every player how many there are); they keep driving while a machine is paused ([Network play](Network-play)).
- A port in use is said so; the failure of any start is written to the log.
- **Steam invitations**: accepting one (or "Join game" in the friends list) joins that lobby from any menu; during a race or replay it waits for the menus, and in a network game it is ignored.
- **Command line**: `--host`, `--join`, `--name` and `--port` go straight into the lobby.
- **Several copies on one machine** (`--allow-another`, or `--instance 1..8` with a folder of its
  own for each) play each other.

## Saves and files

- **Auto-saving progress.** The advanced page's "auto-saving progress" switch (off at first; `auto_save_progress`
  in `rc2k.toml`) saves a championship's game on its own where the game offers a save (so never where a saved game could not be made by hand): at a stage's review when the "saving after every stage" switch is on or a service comes next, and at the end of a section, into one of ten files `savedata/savegame/auto0` ..
  `auto9`, in the saved game's own format. Once all ten are in use the oldest is replaced. The load list of
  saved games has an eleventh page, "Auto", with the ten newest, newest first, named by the car, the stage, its
  number in the rally and the time of day; it can be loaded from, and the saving screen does not show it (its page steps stop at the last of the
  hundred slots, and it opens on that page when the Auto page was the one shown last). The
  hundred slots and their files are never touched ([Saved games](Saved-games)).
- Every file the original wrote keeps its format: replays, saved games, car set-ups, best times,
  `var/ral.cfg`. The menus' changes to `var/ral.cfg` are written whole or not at all (a name beside it, then put in its place), so that a crash or a full disk cannot leave a cut file.
- **Save code**: the options menu's "save code" page shows the player's saved games, car set-ups and best
  times (not the settings, not the replays) as a text on the left and a QR code of it on the right, with
  buttons to copy the text, paste one from the clipboard, and read one from a camera. A code that comes in
  is checked whole, and the player is asked, with what is in it beside what is here, before anything is
  replaced. A code longer than one QR code holds is cut into numbered parts, large QR codes first (a
  saved game takes about 1,900 letters, one or two codes) with a "small codes" button for a camera that
  cannot read them (the same save in five or more), stepped with Left and Right and read by the camera in
  any order. The camera page shows its picture whole and sharp,
  reads at 1280 x 720 where the camera has it, and with several cameras Left and Right choose another
  ([Save code](Save-code)).
- **Errors.** An error that ends the game is shown on a panel in the game's window (the message,
  where the details are, "Quit"; Up / Down and Enter, or a pad's buttons) in place of the
  "Guru Meditation" box. Troubles belonging to one file no longer end the game: a damaged saved
  game is not loaded, a replay that cannot be read is skipped (a slot with no replay in it, or a last race that was never recorded, does nothing at all, as in the original: no notice), and options that are not valid are
  reset to their defaults, each with a notice. A saved game or replay file that is cut short or is not what its name says is told the same way and its slot stays empty (the original read the head of the file before it, kept in its buffer). A damaged `var/ral.dat`, `var/hst.dat`, `var/ral.cfg` or `var/rc2k.toml` (cut, garbled, or not valid TOML) is not used: the game starts with its defaults, the notice names the file, and nothing of it is half-applied. A stage's object file whose data is damaged goes back to the main menu with the panel. So are a picture that cannot be read (shown as
  missing), a sound file that holds no sound the game can play (silent; a sound file that is simply not there stays silent with a line in the log only, as the stock game's lists name some it never shipped), and a
  replay whose data breaks while it plays (it stops there, or goes back as below); each is told once, in the language in use. A start-up film (the logos, the intro) that is missing or cannot be played is skipped with a line in the log only. A network
  player's message that cannot be understood is dropped, and the notice comes at the next menu
  frame. A stage whose data cannot be read, or another trouble the game can go back from inside
  a menu or a race, shows the panel with "Main menu" and "Quit" (a stage picture that cannot be read is one of them): the race is torn down as when
  the player quits it, and the game goes on at the main menu.
  `RC2K_NO_ERROR_DIALOG` turns the panel off (the game then goes back to the main menu without
  asking).
- The program writes `rc2k.log` beside the game's `var/logfile.txt` ([Log files](Log-files)).
- On Linux and macOS, file names are matched without regard to case, as Windows does.
- The web build can export its saved games, best times and settings as a zip and import them back.

## Running

- `rc2k --help` lists every switch; an unknown `--` switch stops the program with a message.
- **Straight into a race** (`--stage`, `--car`, `--mode` for time trials, the arcade game and the
  championships, `--launch <file>`), into a replay or into the network lobby, with no menus and
  no films.
- **A folder with no game data** opens a page asking for a folder or a zip (picked or dropped on
  the window), or takes `--game-data <folder|zip>`. The game's folder is looked for in what was
  picked and in the folders up to three levels down (a zip of the folder, or of a folder that holds
  it, works); the nearest one found is used.
- A Discord status on Windows, Linux and macOS (the Discord app on the same machine only; `discord_status = false` in `rc2k.toml` turns it off): [Discord status](Discord-status).
- A second copy in the same folder is refused unless `--allow-another` is given.
- Closing the window ends the game properly, saving the options and the session's records.

## Platforms

- Windows (32 and 64 bits), Linux, macOS, the Steam Deck, the Anbernic RG34XXSP handheld,
  Android phones and tablets, and the iPhone and iPad; see [Platforms](Platforms), and
  [Installing the game](Installing-the-game) for each one's steps. The program carries the project's icon on every system.
- The pages' touch layout (taller buttons, hints for a finger's slides) is the phones' and tablets' own; `--pointer touch` or `pointer = "touch"` in `var/rc2k.toml` shows it on any build, for trying it out ([Options files](Options-files)).
- On macOS the installer makes a self-contained "Rally Championship.app" in Applications.
- Builds: `./build.sh <target>`, and `build.cmd` on Windows itself ([Building from
  source](Building-from-source)).
- The web build is experimental: it draws the 3D on WebGL 2 where the browser has it, takes
  gamepads and plays the sound; it has no network play. Its resolution list offers the browser window's size, its full-screen setting takes the whole page, and it loads faster (the folders' file names are listed once).

## Installing

- No registry: the installation's record is `var/install.cfg`, so an installed folder can be
  moved or copied ([Install records](Install-records)).
- The installer takes the game from the folder it is started in, in place of asking for the CD,
  and copies it in seconds (the original's copy was slow here). It has no page for the kind of
  installation (always the full one), no DirectX set-up and no registration; it makes ordinary
  shortcuts. It does not copy the CD's `ral.exe`. The original's other ways in are gone too:
  the update copied from the Clio's disc, and the main page's update entry (the Clio's car is
  still offered when its file is among the game's files) and the `-i` and `-p` switches that installed without the pages.
- "Uninstall Rally" runs the installed program itself (`rc2k -u`). More on [Installing the
  game](Installing-the-game).

## Not there

- Playing against the original program over a network.
- The original's choice between 3D cards, and what only served 1999's machines: CD audio, the
  raised priority (`noprichange`), the PC-98 keyboard layout, the search for 3D cards
  (`forceno3dcard`, `ignoreprimary`, `ignoresecondary`, `-c`), and the "andrew" computer-name check.
- The twin code paths chosen by processor features (MMX, SSE, 3DNow!): the game computes one way on
  every machine, and `ignoremmx`, `ignorekatmai` and `ignoreamdk3d` are read and not used.

## In progress

- Split screen for three and four players (the original had two): the single rally's players menu
  has an entry of its own for three and for four players on one screen, beside the original's
  in-turn ones (shown by the third and fourth players' helmets, as on the players' details page), and `--players 3` or `4` starts the same race. Each
  player has a view in their part of the screen, the controls of their own record, the one-player HUD
  in their part (stage bar with every player's marker in their colour, place, clock, rev dial, gear and speed, a map disc, each in a picture of its own redrawn as the player's car moves, with the other players' cars as markers; the signs for the first two players) laid out by the part's shape, every piece keeping its shape in a part narrower than 4:3 (one scale factor, the part's width, pieces at the top, bottom or middle of the part), a view that keeps the vertical field of view of a 4:3 one in
  a wide part (the car sits in a part as it sits on a one-player screen of that shape), each part's own car
  picture in the top bar (drawn at half size), the dust, smoke and sparks of every car drawn in the part of the view that
  sees them and cut to it, and a place on the three and four players' results page. The F2 key
  cycles the layouts: with four players quarters, four rows and four columns; with three one wide
  view above two, three rows, three columns and quarters with the whole course's map in the fourth
  quarter (every car a square in its colour on it); the choice
  is kept in `rc2k.toml` (`split_layout`). Every player's pause binding asks the leave question and each
  player's pad rumbles with that player's own car. Not yet: mirrors. Every player has the co-driver: the pace notes are called
  along each player's own car's progress, with a voice of its own for each player (the third and fourth players' voices
  are copies of the voice records, named by their own co-driver voice setting), and each player's pace-note signs
  show on their own part's HUD. Every player's car has its
  own engine, tyre, gear change and knock sounds, mixed together as the original mixes its two cars (each car
  heard at its own place, none placed by another player's view); the third and fourth cars' engine
  sounds are copies of their kinds' own, with a voice each. A race of three or four players keeps a replay (an extra tape for
  the third and fourth car, see [Replay files](Replay-files)); its viewer's car item also shows the
  third and the fourth car alone.
- Steam play has not yet been tried against a running Steam client.
