# Stage editor: saving, maps, new stages, sections and pace notes

*Category: [Modding](Modding)*

Saving into a mod, the stage's map, new stages and the Stage details, the Sections window, the pace notes and the edit list. Part of the manual of the [stage editor](Stage-editor).

## Saving

The tool shelf's "Mod" field names the folder `mods/<name>/` the edits are saved into. It starts as the mod that
already holds an edit list of this stage (if one is in force), else the mod that gives the stage its sections, else
`stage_edits`. **Save** (Ctrl+S; "Save *" while something is unsaved) writes the stage's edit list there.

**The mod.**

- A folder that is not there is made, with a `mod.toml`. A new mod is switched on when the editor is closed (it holds
  only what was just made). A mod you switched off stays off: the "5 Mod on" step of the strip switches it on.
- When the editor is closed the game reads the `mods` folder again, so what was saved is in force at once, with no
  restart: a rally of the mod that names a saved stage can be raced from the menus. A mod folder made by other means,
  outside the game, is found at the next start.
- A mod that is a `.zip` is refused: archives are read, never written.
- A folder that exists but was not made on this machine (it is not in the game's list of such mods,
  `var/mods/own.toml`: a sample or a downloaded mod) is asked about before the first save into it: "Save into it
  anyway", "Choose another name" or "Cancel". "Save into it anyway" puts the mod in the list, so it is not asked about
  again.
- After every save the status line names the mod's folder and display name, and when the mod is off says so: switch it
  on in the options menu's mods page to race it or open it in the editor.

**The list of a game's stage.**

- The list is the whole of the stage's edits, so a face put back after an earlier save disappears from the file at the
  next save, and a list with nothing in it removes the file.
- The saved list says what it holds: faces deleted, points moved, faces and points added, looks changed.
- A point added for a face that was deleted again is left out of the saved list (the others numbered anew).
- A face that uses a texture the stage's table has no entry for is refused when saved and when the stage loads.

**The format of a mod's stage.** Save writes the course in the game's own format whenever the stage fits it, and in the
extended format only when something needs it. The **Format** line under the shelf's Save button says which, and why
([What is saved](Stage-editor-objects-and-pictures#what-is-saved)).

**A stage of a mod is saved in the background.** Ctrl+S on a stage of a mod takes the stage as it is at the press and
writes it on a thread of its own: the status line shows "Saving..." where the "unsaved *" mark is, and the editor stays
usable.

- What is edited while the files are written is not in them: it stays unsaved, and the mark says so when the save is
  done. Ctrl+S pressed again meanwhile saves once more after the first.
- Closing the editor, a test drive, the Stage details' Save and making a new stage of the open one wait for the save.
- A save that cannot be written says why in red (and in the Messages window) and leaves the files as they were, the
  edits unsaved. What a save cannot go through with for what the stage is (pace notes that do not fit the course, say)
  is told before its longer work, and a refused save leaves no folder it made behind.
- A save that wrote the stage but not a part beside it (the sections, the pace notes) says so in red, the stage's own
  line first and then `NOT saved:` with the part and the reason: the stage is saved, and only that part stays unsaved.
- After a save the editor goes on with the stage it holds, with nothing loaded again: **every step can be undone** as
  before it (the save is a point of the history, not its start; undoing past it marks the stage unsaved).
- The route map of a road line's stage is the one the last Apply made: a save writes it when the roads were applied
  since the map in the folder was written, and builds the roads for it only when no Apply's map is at hand (a `map.sq`
  put there by hand stays until the roads are applied again).
- The log (`rc2k.log`) has the time of each step of a save.

A stage **made new** (the New stage form) is written at once, and the editor goes on from the new stage's own files, as
when it is opened.

If several mods hold an edit list for the same stage they are all applied in the mods' order; a mod whose list changes
what an earlier one's does is refused, with the reason on the mods page. The rules are in
[Several mods](Mod-stages#several-mods). The editor itself starts from the list of the one mod it saves into. The
mod's `mod.toml` that the editor makes, and what it writes where, are in
[What the stage editor writes into a mod](Mod-stages#what-the-stage-editor-writes-into-a-mod).

## The stage's map

The **Make the map** button at the foot of the Stage details window (for a stage saved in a mod) draws the stage from above as
the game's own maps are drawn, once, and writes it into the stage's folder in the mod in the two ways the game keeps its maps, so it
travels with the mod:

- the race's minimap, `map.sq`, in the map's own scale (the places the route's markers carry stay, so the car is where it
  was; it needs a stage made from a road line, whose route carries them);
- the stage page's picture, `menu.png` ([Mod stages](Mod-stages#menupng-the-stages-picture-on-the-stage-page)): the same map fitted to
  the page's room (turned a little where that makes it larger; a road shorter than about 300 m is drawn as large as one of
  400 m with the land round it, so a short road fills much of the page and a very short one is not blown up to a few strokes), the land fading softly into the page at its edge, the page's own two flags
  at the route's ends.

The map is coloured as the game's own minimaps are: open grass pale green, rough ground a yellower green, gravel and dust buff, mud
brown, snow white, ice pale blue, water blue and tarmac that is not a road grey, the colours running softly into each other
like a printed map's. Where the stage has no ground (beyond its land, the editor's flat filler) the nearest land's colour goes on,
fading toward the paper. Thin brown **contour lines** are drawn from the stage's ground heights (every 5, 10, 20, 50, 100 or 200 metres,
whichever cuts the stage's height range into 24 lines or fewer, every fifth bolder; a range past 4800 m is cut into 24 equal steps); where the stage has no ground the heights
are continued smoothly from the land's edge so the contours go on. Water stays blue over them, and the side roads (yellow with a
black casing) and the route (red with a yellow glow) lie over everything. Every line and edge is anti-aliased: the map is drawn at
four times its size and averaged down.
The window shows the picture first. "Save it in the mod" writes both files; when the stage already has either the window says so and the
button reads "Replace them", and "Leave it" (or Escape) changes nothing. The stage must be saved first. Nothing is drawn unless
the button is pressed, and the game never makes either file at the menu or in a race. A save keeps the map as long as the stage's
roads stay as they were; when a road has changed, the save writes the plain minimap of the new roads (the route alone on paper)
and says so: press the button again for the full one.

## New stages

A new stage is a **stage of a mod**: the folder `stages/<name>/` of the mod holds its `stage.toml`, its course
(`cdat00c`) and, optionally, its settings, route map, sections and pictures ([the folder](Mod-stages#the-stage-folder)).
The new stage is driven **as its base stage**: only the course is the mod's. A stage of a mod is raced from a
[rally of the mod](Mod-rallies-and-cars) that names it (`stage = "name"`, or `stage = "mod:name"` for another mod's),
or opened again in the editor (the stage choice lists the stages of the mods after the game's courses,
`name (mod id)`). The files are part of the mod's fingerprint: a replay made on the stage says so, and the replay checker
names the stage. Editing and saving the stage does not stop the replays of races on other stages, even those made
while the mod was on ([Which mods a replay keeps](Mods-in-play#replays-and-saved-games)).

### Making one

1. Choose "new stage" in the list of stages ([Opening it](Stage-editor#opening-it)). The editor opens on a blank flat
   stage (not on a stage of the game) with the form open: a window of its own, "New stage of a mod", with each label
   beside its field.
2. Fill in the form (the table below).
3. Press **Create the stage in the mod**. It is greyed, with "name the stage first (Name)", until a name is typed.

| Field | What it is |
| --- | --- |
| **Look from** | The game's stage whose textures, sky, light and weather the new stage has (they are its base stage's). Choosing another opens the blank stage again in that look: the scene shown is the preview. |
| **Made of** | "Flat ground, straight road" or "A copy of this stage" (below). |
| **Mod** | The mods of the mods folder, each as its id with the mod's name beside it: the ones the editor made first, then the others marked "(not made by the editor)". The entry "(a new mod...)" shows the field **New mod's id**; it is the list's first entry while the editor has made no mod yet, and the last once it has. |
| **Name** | The stage's name: the stage page and the lists show it. |
| the folder name | Follows the name (`Glen Ford` is `glen-ford`) until you press **Type a folder name** and type your own; **Follow the name again** puts it back. |
| **Length of road (m)** | Flat ground only: the starting road's length, shown with its checkpoint count (8 to 4000 checkpoints, about 8 m each). It is only the straight road the blank stage starts with, and a road line laid later replaces it. |

- The Mod list opens on the mod the last stage was made in (`last_stage_mod` of the
  [interface settings](Stage-editor-windows#size-of-the-interface-and-compact-mode)), or on the tool shelf's Mod
  field's mod when that is one of the list. The mod chosen is also the tool shelf's "Mod" field. The shelf's
  **New mod...** button makes a mod without a stage.
- A mod the editor did not make is asked about before the stage is written into it (as Save asks), and a stage name the
  mod has already is refused with the reason.
- The stage's description starts empty, not the base stage's text, and the stage page shows none until one is typed in
  Stage details ("Use the base stage's text" brings the base's back).
- Saving (Ctrl+S) before the stage is made opens the form and says what to fill in.
- The same form is opened by the shelf's "New stage..." button (under the Mod field) and by the Item panel's "New stage
  of a mod from this one..." button on any stage of the game opened from the list, to make a copy of it.

When the stage is made, the form closes, the camera stands behind the car (not where it was in the old stage), the
Lines tool is up and the status line says to draw the road.

**Flat ground, straight road.**

- Tiles of 8 units, six tiles of ground each side of an eight-unit road, a route of checkpoints along it both ways
  (seven checkpoints to the start line, a split about every 30 checkpoints, a finish, seven after it) and a replay
  camera every 24 checkpoints.
- The road's and the ground's look are the opened stage's: its road, and for its ground the look of the commonest
  *picture* among the ground faces that do not touch the road, with no picture over it, whichever way the faces turn
  it. (A game stage lays its grass turned every way, so counting each turn apart would let a tidy paved look win. The
  faces beside the road carry the pictures that make its edge, which on all the ground would be a stripe on every
  tile.)
- A road line started on the stage takes the same three looks; a line already saved keeps the pictures it has. How a
  road line lays the verge's, the sidewalks' and the ground's pictures is on
  [Roads](Stage-editor-roads#how-the-pictures-lie-against-the-road-picture-turn).

**A copy of this stage**, as it is now, with the edits made so far in it. The copy holds the game's own course data
(made from the player's own files): keep it to yourself and do not share a mod that has one.

The stage is written into the mod (a mod that is not there is made, and switched on when the editor is closed), refused
if the mod already has a stage of that name, and the editor goes on in it, loaded again from the saved file. From then
on Save (Ctrl+S) writes the **whole course**, with every edit in it (faces deleted left out), and undo starts again
from the saved file.

**What a saved stage must be.** The course must be one the game can run: both routes, a first checkpoint and a chain,
a timed place on each, every texture in the table, a size within the game's room. The rules and the refusals are in
[the course](Mod-stages#cdat00c-the-course); the mod is refused whole at start, naming the file, when its stage is not.

### Stage details

The tool shelf's **Stage details** button (its Stage and mod group) opens a window with what a stage of a mod sets
itself over its base stage's, kept in its `stage.toml` ([the keys and ranges](Mod-stages#stagetoml)):

| Field | What it is |
| --- | --- |
| **Description** | The stage page's text: up to 400 characters ("N of 400 characters"), shown on the page in at most five lines (the box wraps its lines and is as tall as those five). **Use the base stage's text** shows the base's; **Show no description** shows none until one is typed. |
| **Length** | In metres, 100 to 500000 (the page shows it in the player's units). Left as it is, it is the stage's route from the start line to the finish, which the box follows as the road changes. |
| **Temperature** | In degrees Celsius, -40 to 60. |
| **Start** | The time of day the stage starts at (`16:20`); the page's start and finish times follow it. |
| **Road surface** | The shares of tarmac, gravel, mud and snow in per cent, all four, adding up to 100 (below). |
| **Total time** | `1:30`, or minutes: the page's total, and the finish is the start plus it. Blank is made from the class times (the hint shows it), as the game's stages' totals follow theirs ([how](Mod-stages#stagetoml)). |

A **Name** field is there only while a stage of a refused mod is repaired; otherwise the name is the New stage form's.

- **Road surface.** Where the stage sets none, the boxes show the shares of the stage's own route (per cent of its
  length on each surface, from the faces it is driven on; the line under them names them), and that is what the page
  shows. **Fill from the road** makes them the stage's own (written to `stage.toml`, and kept when the road is changed
  later); **Back to the road's** (shown once they are set) deletes the setting again. A route with no road surface to
  count shows the base stage's.
- **The fields always show what the stage page shows.** A stage of a mod shows its own figures where its `stage.toml`
  has them and the base stage's from the game's stage tables where it has not. A stage of the game, or the look a new
  stage takes from another stage, shows the game's own description, length, surfaces, temperature and start time.
- A figure that is not the base's is drawn in colour and the label says what the base's is. A figure left as the
  base's (or emptied) is not a setting and is not written; when the stage looked from changes, the figures that were
  the old base's follow the new one.
- A refusal under the fields says which figure is not right and why.
- **Save the details** writes the manifest of a stage already in the mod. For a new stage the details are written
  when it is created, and with every later save of the stage.
- Details that are typed and not saved count as unsaved like any other edit: the status line's "unsaved *" mark shows,
  and closing the editor asks ("the stage details" among what is not saved). Typed while a save is being written, they
  are not in that save and stay unsaved. Details a save would refuse (the reason is in red at the window's foot) are
  unsaved too. The details typed on a stage of the game are kept nowhere (only a stage of a mod has them), so they are
  not asked about.

### The computer drivers' times

The section under the total time shows and sets the times of the computer drivers
([the keys](Mod-stages#the-computer-drivers-times-times)). They are saved with the other details (a `[times]` table;
blank is not written).

- The times are typed as hundredths of a second (`8345`) or as minutes and seconds (`1:23.45`). Each box is labelled
  (Class 1 to 4, Split 1 and on, Finish), with the time it makes written beside it as `m:ss.cc`.
- The window reads the course: its timed places (the splits and the finish) and the route's length. **Use the route's
  length** puts that in the Length field.
- **Fitted times.** Until they are typed or timed, the times are fitted from the Length field and the route: the base
  stage's four class times scaled by the length over the base's and by how much slower a metre of this route's bends
  and straights is than the base's, shown as "Fitted: ...".
- **Class times.** The four boxes show the fitted times as their hints; type all four to set them.

| Mode | What it has |
| --- | --- |
| **Quick mode** | One box per timed place for the fastest rival's time there, and a **Gap between rivals**. The hints show the times the class time gives, by the share of the route's pace time at each place (a standing start and the bends take their time), and for the gap a twelfth of the finish time, the game's own proportion. "Fill the fastest times from the class time" fills the boxes, "Clear the fastest times" empties them all. Every rival then has the fastest times plus the gap for each place down the field; the first ten make the stage's ten best times. |
| **Full mode** | The table of all 90 rivals by timed place, each row with Edit (type a row's times and press Set). A row set by hand is drawn in colour and kept when the fastest times or the gap change; "Back to the quick mode" takes it back. |

A refusal under the fields says what is wrong: a time out of range, times that do not rise along the stage (class times
too, and rivals' finishes), fewer or more boxes than the course has timed places, a gap without fastest times, three
class times of four.

### Time the stage

**Time the stage** (at the top of the section) drives the stage with the game's own computer driver and fills the
times from the runs.

1. Save the stage: the run reads the mod's files, with only that mod switched on.
2. Press **Time the stage**. A bar and **Cancel the timing** show while the runs go; cancelling keeps what the stage
   had.
3. When every class's run and the arcade's run drove the whole stage, the times fill **all** the stage's times at
   once, in one step of undo: the four class times, the fastest times at each timed place and the gap, and the arcade
   clock.

The button is greyed, with the reason, for a stage that is not a mod's, a stage not saved yet, changes not saved ("the
run drives the saved stage"), a course with no route with a finish, and a build that cannot start the program again
(the web, iOS and Android builds).

**The runs.** The stage is driven off screen and on a clock of its own (a hundredth of a second a step, nothing drawn
or heard), so each run takes some seconds to a minute and the same stage always gives the same result. It is driven as
a single rally drives it in a car of each class (A8, A7, A6, A5) and as the arcade drives it (in an A8 car).

- A run is only taken if the driver drove every stretch between two timed places. A run in which it got stuck for good
  (and was put on further along), or took one stretch more than two and a half times as long, for that stretch's length
  and bends, as it takes the rest of the stage (it left the road or stalled), is made again in the class's next car
  ([the cars](Mod-stages#what-the-stage-editor-timed-measured); the same cars every time).
- A class none of whose cars drives the whole stage is refused with the stretch ("A7: none of its cars ... drove the
  whole stage; in the last, the computer driver got stuck between split 9 and split 10 ...; move or ease that stretch,
  or set [times] by hand"), and then **nothing** is filled: no time from a stuck run is ever written.
- When a class's run comes out slower than the next, slower class's (the driver lost time in the faster car that it did
  not lose in the slower one), nothing is filled. The window says how much slower and between which timed places the
  time was lost ("the A8 run is 10.7 s slower than the A7 run: the computer driver lost 20.6 s between split 2 and split
  3"), with **Keep these times** to take them as they are and **Leave them** to keep the times as they were. Ease that
  stretch and time the stage again.
- When a class's run is slower than the next, slower class's, nothing is filled either: the window says "Not filled:
  ..." with the stretch where the time was lost. **Keep these times** takes them as they are; **Leave them** keeps the
  times as they were.
- A timing that fails says why in red under the button.

**The times it makes.**

- Each class time keeps the proportion the game's own stages have between the driver in that car and the class (the
  driver's times on each of the game's 36 stages in each of those cars are built in, timed the same way). So a stage
  as hard as its base is as fast for the rivals as the base. The class times are also 5 per cent slower than that
  proportion: a new road is not one a player has practised.
- The fastest rival's times share the first class time out over the timed places as the driver's A8 run does (the
  rivals are as fast on a slow corner as the driver is).
- Each arcade number is the seconds the driver took on that leg of the arcade's own run of the stage (which goes the
  other way round) with 30 per cent over, rounded up.

Under the button each class has a line: the driver's time and the car, the class time it gives, and the route's
estimate (what the times are while the stage is not timed), or why the class was refused, so the spread between the
driver and the route's pace is seen.

**Kept.** The result is kept in the stage's manifest at once (a `[measured]` table,
[the keys](Mod-stages#what-the-stage-editor-timed-measured)), so that it is not run again.

- **Time the stage again** runs it anew after the road has changed.
- **Fill the times from the timing** puts the kept timing's times in the boxes again after you typed over them.
- Until a stage is timed the window says its times are estimates (from the base stage's pace over this route's bends
  and straights, [the computer drivers' times](Mod-stages#the-computer-drivers-times-times)).
- A `[measured]` table an older editor wrote (one car) refuses the mod. Open the stage
  [for repair](#repairing-a-stage-of-a-refused-mod), press **Forget the measured runs** in Stage details, save, and
  time the stage again.

### When the splits change

The times at each timed place (the fastest and the gap, the rows set by hand, the arcade clock and the measured runs)
are made for the splits the stage had when they were read, timed or typed.

- **The splits count as changed** when one is added or deleted, or moved so that a leg between two of them is more than
  a tenth, and at least 25 m, longer or shorter.
- The section then says so in red ("The splits changed: time the stage again ...", with the leg that moved), and a save
  (Save, or Save the details) leaves those times out of `stage.toml`, so the game never reads a stage whose times do
  not fit its course. The status line ends with "the splits changed: ... left out ...: time the stage again". The class
  times stay.
- The window keeps what was typed, so undoing the change to the splits and saving again writes them back. With as many
  splits as before, **Keep these times for the splits as they are now** takes them as made for the splits as they are.
- A stage whose file already had such times for other splits when the mod was read (its notice at the start said they
  were left out) opens without them. The section says so in red ("When the mod was read: ..."), and the next save
  writes the stage without them, its status line ending "saved without the per-place times left out when the mod was
  read (made for other splits): time the stage again".
- Every save also runs the game's own check of the stage's clocks against its course and refuses, with the reason,
  what the game would refuse.

### The arcade clock

The section under the computer drivers' times shows and sets the arcade's clock ([the keys](Mod-stages#the-arcade-clock-arcade)): the start time and one extension for each split of the course's route, in seconds, with the length of each leg (the way from one timed place to the next) shown. Blank boxes are the base stage's pace over each leg (the hints); "Fill from the base's pace" writes those numbers in the boxes to be changed, "Clear the clock" empties them. The numbers must be all typed or all blank, each 1 to 999, and as many as the route has legs (the start time and one for each split); a clock of another length than the route's is shown in red and is refused when the stage is saved, with the reason.

The map picture (a road line's stage has its own route map, `map.sq`), the wind and the weather's words of the page and the pictures are the base stage's; the sky, light, fog and weather along the stage are the [Sections](#sections-look-and-weather-along-a-stage) window's.

## Repairing a stage of a refused mod

A mod with a fault is [refused](Mod-refusals) and no race has it. Its stages can still be opened here to be put right:
choose the row **repair ...** on the mod's page ([Mods](Mods#when-a-mod-is-refused)) or in the editor's list of stages.
Opening changes no file.

The **Repair** window names every fault of the mod, each with what to do and a button that goes there. It has no close
button while anything is wrong, and the status bar at the bottom says "mod refused" as long. The mod is read again after each save, so the window shows what is still wrong on the disk.

| What is wrong | In the Repair window |
| --- | --- |
| The stage's name or details (`stage.toml` can be read, a value is not right) | "Open Stage details": correct the value, then "Save the details" |
| Faces with a texture the stage has no entry for (shown without it) | "Pick the faces and go there": choose another texture for them, save |
| Two timed places at one point | "Go there"; "Take the split off" makes the split there an ordinary checkpoint ("Put the split back" until it is saved), save |
| A picture of the stage's own that is not there | type a PCX or PNG file, "Put the picture back" (written at once) |
| Sections with a wrong value or a look that is not there | "Open Sections": correct the red line, save |
| `sections.toml` or `pacenotes.toml` that cannot be read | correct the line in a text editor, or "Start again without ...": it asks first ("Delete them at the next save"), and the next save deletes that file, so copy it before if you want to keep it |
| A rally of the mod that names a stage that is not there | "Open Rallies": take the stage out or put another in its place, save the rally |
| A fault in another stage of the mod | the window names the stage: close this one and open that one from the mods page or the stage list |
| Anything else | the window says why; put it right in the mod's folder |

When nothing is wrong the window says so, and the game takes the mod when the editor closes, with no restart. A test
drive waits until then.

These do not open, and the reason says what to do:

- a `stage.toml` that is not valid TOML or lacks `base`, and a course (`cdat00c`) that is damaged;
- a stage of a `.zip`: unpack it into a folder first;
- a stage whose course uses a model or a picture the mod itself adds, while the mod is refused;
- a mod refused for its `mod.toml`, or for another mod it needs or clashes with.

## Sections: look and weather along a stage

The tool shelf's **Sections** button (its Stage and mod group) opens the Sections window. A stage of a mod can be cut into
[sections](Course-sections): stretches between two checkpoints, each with a look of its own (light, fog, sun,
the cars' lights, rain or snow and the sky) that changes gradually between two checkpoints or all at once.

- **The list** shows each section with where it starts, whether it has a look of its own and where its look changes.
  The first section always begins at checkpoint 0 (**Begin it at checkpoint 0** puts one right that does not). A
  course has at most 64 sections.
- **Add a section**: the checkpoint it starts at is typed, or "Here" (the checkpoint nearest the camera, the one the
  preview follows), or "Pick on the route" and a click on a dot of the route (a right click gives up). A name, and
  "Look of": the stage's own look, any stage of the game's, or a stage of a mod's. Where there is room the look comes in over the 20
  checkpoints before the section.
- **The selected section**: its name, its start, "The look changes gradually" with the number of checkpoints it takes
  (it is the section's own where the section starts; at most the room after the section before), its sky (the stage's object slot), a
  look to take (another stage's, whole) and the look's figures: the dark, lit and fog colours, the light's level and
  strength, the sky's and sun's turn, the sun's height, how much rain or snow (least and most) and whether it is snow,
  whether the cars' lights are on and whether **the lamps along the road are lit**. The colours, the light and the
  turns are 0 to 255, the sun's height -255 to 255, the rain or snow 0 to 999 (the race holds it to 255). Delete deletes the section (the blend of the one after it with it, when it no longer fits).
- **On the route**: while the window is open each section is drawn along the route in its colour, a gradual change
  thick and passing from one colour to the next, the sections' starts with a name, the camera's checkpoint in white.
- **The look shows live**: every change of a section's look (a colour, a slider while it is dragged, a tick, a look
  taken) is on the scene at once, through the same path the race lays a section's look with: colours, fog, light,
  sky and sun, the cars' and the lamps' lights, and the rain or snow, drawn around the camera as the race draws it
  around the car (its amount is the one the race finds under the car where it stands). "The view shows" chooses the
  look while the window is open: **the selected section's look** (the default: the selected section's look and sky
  wherever the camera is, so what is edited is what is seen), **the look at the camera** (as in the race: the look in force at the checkpoint
  nearest the camera, changing over the blends, and the sky of the section; always so with the window closed) or **the
  stage's own look**. The light's
  level and strength light the objects and the cars (as in the race; the ground keeps its own shading), the sun's turn
  and height turn the cars' shadows and the sun's glare.
- **Undo and Redo** buttons of the window are the editor's own Ctrl+Z / Ctrl+Y: a change of the sections is a step on the editor's one timeline, taken back in the order it was made among the stage's edits, the object properties and a mode's document, whichever window has the focus; dragging a slider is one step.
- **Several mods with sections for a game stage**: when more than one mod, in force or only installed, keeps sections for the stage,
  the window lists them ("Mods with sections for this stage": the mod's name, its number of sections, and which one the race uses;
  hover for why). Clicking one loads its sections for editing (after the open ones are saved or undone) and makes it the mod
  Ctrl+S saves into. The race's rule does not change: it reads the first mod in force that has sections and leaves a later one out
  (the mods page says so); a mod only installed is not read by the race at all. A mod in an archive is listed but
  its sections cannot be loaded for editing: only a folder can be edited.
- **A new mod's sections**: on a stage of the game the list is always shown, with a name field and two buttons under it.
  "Start from the stage's own (a new mod)" drops the sections shown (after the open ones are saved or undone) and opens one plain
  section in the stage's own look to add sections to; "Copy into a new mod" puts the sections being edited, looks and all, into the
  new mod and leaves the mod they came from as it is. The name follows the rules of the tool shelf's mod name and is refused with the
  reason when it is not a mod's or an installed mod (folder or archive) has it. Ctrl+S makes the mod (as the shelf's mod is made) and saves
  the sections into it, and the mod then appears in the list. Saving into a new mod is allowed while another mod in force gives the stage
  sections: the race reads the first in force and leaves the later one out until the other is switched off.
- **Saving** (Ctrl+S) writes `sections.toml` and the look files into the stage's folder, which the race reads as it
  reads a hand-written file ([the files](Mod-stages#sections), [the format](Course-sections)); a stage with no
  sections (one section with the stage's own look) has neither file. A stage of the game is edited as an
  edit list: its sections are saved beside the list in the mod's folder (`srclvls/level<NN>/sections.toml` and the looks),
  and the race plays them on that stage while the mod is on (off, the stage's own look); they are opened again with the
  edits (also while the mod they are saved in is off, as a mod the editor has just made is: the editor shows what the mod keeps). A stage has one set of sections: when another mod in force already gives the stage some, the save is refused
  and says which mod to save into, and a mod that gives a stage sections an earlier mod gave is left out, as one whose edit list overlaps. A refused section (one that starts at
  or before the section before, a blend that begins before the section before's, a section at or past the finish) says why.

## Pace notes

A stage of a mod keeps its co-driver's calls in `stages/<id>/pacenotes.toml` ([Pace notes](Mod-stages#pace-notes)). The
editor reads the file with the stage and saves it with the stage (Ctrl+S). The **Pace notes** window (the shelf's Stage and
mod group, or Ctrl+Space and "Pace notes window") lists and edits them; on an edit list of one of the game's stages or a
course a mod's program builds its button is greyed (their calls are the course's own).

**The window.** A tab for each direction of the route (Forward, Backward) with its count of notes; a direction the file
does not list says so ("the course's"): the race keeps the course's own calls for it, and **Give the ... direction calls of
its own** lists it (with no notes the co-driver is silent there). **Silence the ... direction's file** takes the direction
out of the file again. The notes' list and the list of suggestions grow and shrink with the window (each to as many rows
as it has, the two sharing the height when both are long, never under four rows: a smaller window scrolls), the
buttons kept under them. Each note is a row:

| Column | What it shows |
| --- | --- |
| # | The note's number in the direction (a click selects it; again, lets it go). |
| At (m) | Its start in metres along the route from the start line (`at`). |
| Long | Its length in metres, when it has an end of its own (`to` less `at`). |
| Says | What the co-driver says, as the race makes it: the distance word its call starts with (`30` .. `400`, from the gap after the note before) or `into` when it is joined to the note before, then its words; an `auto` corner as the grade the game gives it; "(apart)" when it is said apart (`apart`). |
| Sign | A drawing of the HUD sign the call shows (a corner's: the arrow turns more for a sharper grade, square for a square corner, back on itself for a hairpin; the hover names it). |
| Auto grade | For an `auto` corner, the grade the game gives it and the route's turn over it in degrees (the length it is measured over, the note's but at least 60 m, is under the selected note). |
| Heard at | Where the call is triggered: the end of the note before ("joined": said in the call of the note before). The car hears it about a second before it gets there. |

These are worked out by the game's own load run over the stage's course as the editor holds it, so a wrong place shows at
once (a bend graded 1 where a 4 was wanted starts too late or ends too early). Grades are the game's: 1 is the gentlest
(a radius of about 190 m or more) and 5 the sharpest (under about 48 m); a note of 120 m or more is "long". A row in red is
a note the game would refuse (the hover says why: past the route's end, overlapping the one before, two notes in one
checkpoint's slots, ...; the line above the list says it too, and saving waits until it is put right) or a note whose road
point was deleted (it stays at its metres until it is moved, which anchors it again).

**A note.** The selected note's place is typed (**Starts at**; its end moves with it), or **Pick on the route** and a click
on the route (the right button gives the picking up). **Ends at a place of its own** gives it an end (`to`, 40 m on at
first) with **Ends at** and **Length** fields and its own Pick button; off, the note ends just after its words. **Call** is
its first phrase and the list under it the phrases after it (**Up**, **Delete**, and **Add the word** from a list): only
the game's recordings are offered, the corners only as the first phrase; **Long** is for a graded corner; **Said apart from
the next note** keeps the next note from being joined with "into". Under them what the co-driver says of it and where it is
heard, and the grade of an auto corner. **Play** says its call with the co-driver's recordings (player one's voice, at the
co-driver's volume), the whole call it is part of as the race says it; **Show** puts the camera behind the note looking
along the route; **Delete** deletes it. **Add a note**: type its place, press **Here** (the route's checkpoint nearest
the camera) or **Pick on the route**, choose its call and press **Add the note**; Ctrl+Space and "Add a pace note here"
adds an auto corner at the camera. A note moved past another is put back in order.

**In the view.** While the window is open (and **Marks in the view** is on) each note of the window's direction has a pole
at its start with its number (and its words, within 400 m of the camera) and a ring at its end. The selected note's
stretch is drawn along the route, with a square where its call is heard. The marks are drawn within 1000 m of the
camera. A click on a pole or a ring selects the note;
dragged, the pole moves the note along the route (its end with it) and the ring moves its end; the right button gives the
move back. A note the game would refuse is red.

**Import the course's calls** (greyed when the course has none) replaces both directions' notes by the calls of the course's
own slots: a stage copied from one of the game's has the game's (below); a stage built from a road line has none.

What the editor does with the notes besides:

- **Saving keeps the file's comments.** The file is written back over itself: comments, blank lines and the way a value
  was written stay, only the values that changed are written anew, and a note deleted takes its own comments (those just
  above its `[[forward]]` line) with it. A layout the editor does not follow (dotted keys such as `anchor.point = 3`, values
  in triple quotes) is written afresh, and the save's line says the comments are gone. A file the game refuses is left as it
  is, and nothing is saved over it.
- **Undo.** Each change of the notes is a step of the editor's one timeline (Ctrl+Z / Ctrl+Y), as the sections' are.
- **Anchors.** Each note is kept on its piece of the main road by `anchor = { point, from }`: a point of the main road as
  it was last applied (from 0) and millimetres along the road from it. A note without one (a file written by hand) is
  anchored to the nearest point when the stage is opened, and the file has the anchor from its next save.
- **Apply.** When the road line is applied the notes follow their points: a point put in or deleted before a note
  renumbers its anchor, a point moved takes the note with it, and each `at` becomes the metres of the same place along the
  new route (`to` keeps its length). The notes' moving is one step with the Apply: Ctrl+Z takes both back. A note whose
  point was deleted is kept at its metres and marked lost (red in the window), never moved or dropped on its own.
  A note whose end, after moving, runs into the next note's start (a few millimetres, as the route's metres change a
  little) ends at the next note's start; an overlap that was there before the Apply is left for you. A note the new
  route cannot take on its own (the start or the finish moved past it: before the first place a note can start, or
  past the route's end) stays where its road took it, red in the window with the reason, and the Apply's message says
  how many; the stage is not saved until it is moved or deleted. The window counts the notes left before the start
  line and deletes them together with **Delete the notes before the start** (one step: Ctrl+Z brings them back).
- **Reverse the race direction**: at the Apply after it, the forward notes become the backward ones and the backward
  notes the forward ones, at the same places of the road.
- **A test drive or a save checks the notes against the course being saved**, as the game's load will: a note the course
  cannot take (past the route's end after the road was shortened, two notes in one checkpoint's slots, ...) refuses the
  save, naming the direction and the note, so a stage is never saved in a state the game refuses.
- **Import the course's calls**: a stage copied from one of the game's keeps the game's calls in its course; importing
  turns them into notes of the file (the codes mapped back to their words), as a start. A call the file has no words for
  (a few of the game's notes say "into" or a distance by hand, or have a corner after their first word) is left out and
  listed in `rc2k.log`.
- **Suggest calls from the road**: the editor reads the course's route (both directions) and suggests a note for each
  bend, with the reason for each in words, for you to take all of them or only some. In the Pace notes window, open
  **Suggested from the road** and press **Suggest**: the direction's suggestions are listed under its notes (where,
  how long, what the co-driver will say, with an `auto` corner's grade as the game will give it, what made it and why;
  a reason too long for its column is whole in its tooltip), each ticked, and marked in the view in violet (a ring
  filled when it is ticked) while the list is open. **Tick all** and **Tick none** tick them together. **Take ticked**, **Take all** or **In place of the notes**.
  Nothing changes until you take them; taking them is one step of the timeline, put among the notes already there (a
  suggestion that overlaps one of them is left out, and `rc2k.log` names it) or in place of them all. The list stays
  until the road is applied again. What is suggested:
  - **Bends**: a stretch of road turning one way (at least 12 degrees in all) becomes an `auto` corner from a
    checkpoint before its turn to one after it, as the game's own stages place theirs. The game grades an `auto` corner
    itself as the stage loads (its turn over its length, `1` the gentlest to `5`, and `long` from 120 m), so the
    grade the reason tells is the one the co-driver says, and a bend moved a little is still called right.
  - **Square corners** (a turn of 75 degrees or more within 40 m, such as a square junction corner of the main road),
    **hairpins** (115 degrees or more within 110 m) and **tight hairpins** (145 degrees or more) are said as such.
  - **Tightens** or **opens** after a bend of 50 m or more whose second half turns three times what its first half
    does (tightens), or its first half six times its second (opens).
  - **Crests**: where the road's grade falls by 10 % or more over its top (measured 20 m each side) the call is
    `over crest`, starting about 24 m before the top (with the corner it is in, if it is in one); 30 % or more is a
    `jump`.
  - **Junctions, fords and bridges** that the stage's lines make on the main road: a road meeting it (`past junction`,
    or `junction` after a square corner it turns into), a ford (`through water`), a stream's bridge (`over bridge`).
    A stage copied from one of the game's has no lines, so only its route's shape is read.
  - **The finish** (`finish`, "over, finish, to stop") at the finish line.

  The rules were checked on the game's own 36 stages, both ways: of the game's 8884 corners the suggestions find
  about 81 % (the same side, overlapping), about 81 % of the suggested corners are the game's, and where both are
  `auto` corners the game grades 74 % of them the same and 98 % within one grade. The game's stages also call many
  junctions, hazards (caution, chicane, road dips) and bridges, which their routes' shape does not show: those are
  yours to add.

## The edit list

What the editor saves for one of the game's stages is an **edit list**: the file `srclvls/levelNN/cdat00c.edit.toml` of
the mod, applied as the stage's course is read. Its tables, keys, limits, refusals and a complete example are on
[the edit list](Mod-stages#the-edit-list) of [Stages of a mod](Mod-stages); the rules of several mods' lists for one
stage are in [Several mods](Mod-stages#several-mods). The list is applied before the game takes the course apart (the
points added, the faces added, the looks changed, the points moved, the faces taken out, the cells' records rebuilt), so
the route's markers keep to their faces. A stage with no list is not touched.
