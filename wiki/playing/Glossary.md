# Glossary

*Category: [About](About)*

The words these pages use, each defined once. Where the source code uses a different word for
the same thing, it is given in brackets. Some words have two meanings, in different parts of
the game; both are listed.

## The game

| Word | Meaning |
| --- | --- |
| stage | One timed run from a start to a finish. The game has 36. |
| course | A stage's ground: the faces driven on, the scenery's places, the checkpoints ([Course files](Course-files)). |
| rally (section) | A group of stages; the championship is a row of them. Saved games call a rally a section. |
| stage set | One of the stage screen's two lists, simulation and arcade. The arcade set runs each stage the other way. |
| cheat | A secret name typed as the fourth player's name (Options, player details, player 4); a sound says it was taken, and it lasts until the game is closed. *Captain reversi* (the reversed stages) drives every championship stage the other way, as the arcade set does, and opens the A8 championship; in the arcade it does the opposite (its stages the simulation set's way). In a single rally and a time trial it changes nothing: there the stage screen's stage set chooses the way, as in the original. |
| event | A whole competition chosen in the menus: a championship, a single rally, a time trial, an arcade game. |
| event flow | The function that walks an event's screens and races in order ([The front end](The-front-end)). |
| front end | The menus, as opposed to a race. |
| screen | One menu screen: a `Screen` description run by the menus' loop. |
| service area | The screens between stages where the car is repaired and set up. |
| set-up | A car's adjustable values: tyres, gear ratios, brake balance, ride height and so on ([Car set-ups](Car-setups)). |
| class | A car's group, 0 .. 3. |
| checkpoint | A place along the course that a car must pass; stage and split times are taken there. |
| pace notes | The co-driver's calls and their signs on the screen. |
| computer driver | The code that drives a car no player drives. |
| slot | A numbered save file: saved games, replays and car set-ups each have slots `00` and up. |
| game's folder | The folder that holds `files`, `var` and `savedata`. The program is started in it. |
| download folder | The files of the game's CD on disk; the installer installs from it. |
| installation record | The file that says a folder is an installed game ([Install records](Install-records)). |
| launch | Starting straight into a race or a replay from the command line; a launch file holds the same choices as lines of text ([Running and options](Running-and-options)). |

## The simulation and replays

| Word | Meaning |
| --- | --- |
| step (tick, tenth) | One advance of the simulation: one hundredth of a second, whatever the frame rate. |
| frame | One picture drawn. (In the replay code a "frame" is a block; these pages do not use it so. On the network pages a frame is one length-prefixed piece of data on a connection.) |
| block | One second of a replay: the cars' whole state and 100 steps of inputs ([Replay files](Replay-files)). |
| car block | The game's record of one car. |
| work car | The working copy of a car that a step's physics runs on, copied back when the step is done. |
| force record | A force together with the point it acts on. |
| gauge | One of a car's damage or wear figures. |
| sealed | Enciphered with a checksum, as a replay's header part and the best-time entries are. |
| held race | A race made repeatable for tests: fixed random numbers, the computer driver, the clock stepped by a fixed amount ([Testing](Testing)). |
| replay check | The comparison, while a replay plays, of the state the physics reached with the state stored in the next block. |
| remote build | A build with the `remote` feature, which `tools/remote.py` can drive. |

## The code

| Word | Meaning |
| --- | --- |
| owner | One of the thirteen structs that between them hold all of the game's state ([State and memory](State-and-memory)). |
| store | A struct that groups related variables inside an owner (files named `*_store.rs`). |
| cell | A small type holding one value, read and written through a shared reference. Every field of a store is one. |
| handle | A typed number that names an entry of a table, used where the original kept an address. |
| place | A buffer together with an offset into it. |
| refusal | A function's way of giving up: a `FatalError` (the original's own fatal errors) or a `BadInput` (a value the code cannot handle sensibly). Either ends the program with its reason in the log. |
| platform layer | `rc2k_platform/src/`: everything between the game and the system it runs on (the game uses it as `crate::platform`). |
| foundation | `rc2k_base/src/`: the crate below the others, with the errors, the maths, the memory helpers, the strings and the program's log. |
| slot (thread) | The game's record of one of its threads. |
| pad | A joystick, gamepad or wheel, as the game's input code sees it (the pad API). |
| transport | What a network session's operations go through (listing, hosting, joining, sending, receiving), as methods of one `Transport` ([Network internals](Network-internals)). |
| pending key | The latest key press, waiting for the game to take it. |
| reading, binding | The value a device gives for a control, and what a control is bound to ([Input](Input)). |

## Drawing

| Word | Meaning |
| --- | --- |
| view | What is drawn for one player: the scene from that player's camera. |
| mirror | A view's rear view, drawn as a small scene of its own. |
| part | One piece of a frame (a view or a mirror) prepared on its own thread. |
| drawing scope | The stretch of a frame in which the parts are prepared at once. |
| fan | A run of finished, screen-space vertices drawn as triangles sharing the first vertex: the unit the game's 3D code hands on. |
| render state | A numbered drawing setting (blending, depth test and so on). |
| command list | The frame's drawing, noted in order for the renderer. |
| backend (renderer) | What draws the command list: the GPU renderer, the OpenGL renderer (OpenGL ES on the handheld) or the software rasteriser ([Drawing a frame](Drawing-a-frame)). |
| batch | Fans that share their settings, drawn in one go. |
| canvas | The memory picture the game's 2D drawing writes into. |
| virtual screen | The screen size the game's 2D positions are worked out in, scaled to the window. |
| glyph, glyph table | One character's picture, and a font's set of them in memory ([Fonts](Fonts)). |
| sheet, cell (font) | A font's picture file, and the box on it that holds one glyph. |
| mark | The code's word for any race effect: skid marks, spray, rain, drops on the windscreen ([Effects data](Effects-data)). |

## Game data

| Word | Meaning |
| --- | --- |
| packed | Stored compressed. `.SQ` files use the game's own packing ([Packed files](Packed-files-SQ)); replay blocks use a run-length coding. |
| cell (course) | One square of the course's ground plan; each face and point belongs to one. |
| face, point | A polygon of the course or of an object, and a corner of one. |
| marker | A course entry that is not ground: an object, a checkpoint, a camera, a sound or a lamp. |
| object kind | A type of 3D object, with a record in one of the object tables ([Object and texture tables](Object-and-texture-tables)). |
| object slot | One of a stage's numbered places for object kinds; the stage's `LOCALDAT` says which kind fills each. |
| lexicon | The language file: every text the game shows, by number ([Language files](Language-files)). |
| built-in table | Data that was inside the original program and is now Rust source ([Built-in tables](Built-in-tables)). |
| u8, u16, u32, i32, f32 | Unsigned 8-, 16- and 32-bit numbers, a signed 32-bit number, a 32-bit float; all little-endian. |

## Mods

| Word | Meaning |
| --- | --- |
| mod | A folder or a `.zip` in `mods` whose files stand in for the game's and add to it: [Modding](Modding). |
| manifest | A mod's `mod.toml`: its id, name, version and what it declares. |
| id | A mod's name in files: its folder's name. Content of a mod is `modid:name`, an added model or picture `modid/name`. |
| look | A file that is only drawn or heard: a texture, a sound, a film. It does not change how the game plays. |
| behaviour | A file that changes how the game plays: a course, a car, a table, a scenery model, any file not known to be a look. |
| fingerprint | The hash of a mod's behaviour files. Replays, saved games and network games tell mods apart by it. |
| race fingerprint | The hash of only the files that decide a race's times (courses, data tables, car and scenery models, course programs). A mod's rally records are kept under it, so a changed picture or text keeps them. |
| in force | Switched on, accepted, and with every mod it needs in force. |
| refused | Not accepted by the checks: the whole mod is off, with a reason. |
| variant | A folder of a mod whose files are used while a setting of the mod has a value. |
| stage of a mod | A folder `stages/<id>/` with a course of its own, driven as one of the game's stages (its base). |
| edit list | A file of changes to one of the game's stages: faces taken away, points moved, faces and objects added. |
| section | A stretch of a stage with its own look and its own time. |
| look file | The settings of a section: sky, light, fog, weather (`<name>.look`). |
| asset pack | A mod of added models and pictures for stages to use. |
| drive | A course a program builds from stages' files, raced as one stage. |
| program | A WebAssembly module of a mod, run in a sandbox. |
| course builder | A program that builds the course a race is driven on, from stages' files: one function, given the rally's stages and arguments, that returns the course ([Course builders](Program-course-builders)). It is play: its module is in the fingerprint. |
| interface program | A program that draws HUD, adds menu entries or an editor mode. It is presentation: not in the fingerprint. |
| handler | One function of an interface program for one event: it is given the event's record and returns the event's answer. The program lists its handlers in `init` and may change the list while it runs ([Interface programs](Program-interface)). The crate gives each a number the game calls it by; the program never sees it. |
| piece | A part of the HUD an interface program draws, listed in the manifest. |
| place | A named list of the menus a program may add entries to. |
| editor mode | A mode of the stage editor that a program brings, with a document of its own. |
| document | The entries an editor mode keeps for one target, saved as a file. |

## The stage editor

| Word | Meaning |
| --- | --- |
| tool shelf | The bar at the editor's left: the tools, Save, Undo, Redo, Help and Close, and groups that fold ([windows](Stage-editor-windows#the-shelf-the-status-bar-and-the-rest)). |
| Item panel | The window at the editor's right: what is picked, or the line being edited, with its settings ([windows](Stage-editor-windows#the-item-panel)). |
| line | Points laid on the ground that a wall, a row of poles, a stream or a road is built along ([lines](Stage-editor-lines#lines)). |
| Apply | The button that builds what a line describes; it replaces what the line made before, as one step of undo. |
| road line | A line that is the middle of a road. A stage's first road line is its main road: the route, the cameras and the map are its ([the road line](Stage-editor-roads#the-road-line)). |
| verge | The strip of ground along each side of a road, between the road's edge and the land beyond. |
| hand work | Faces changed by hand after a line made them; Apply keeps them ([hand work](Stage-editor-roads#hand-work-kept-by-apply)). |
| base stage | The game's stage that a mod's stage is driven as: its texts, map, weather and class times ([Stages of a mod](Mod-stages)). |

## Sound

| Word | Meaning |
| --- | --- |
| sample | A sound loaded from a `.wav` file; its sample record describes it. |
| voice | A playable copy of a sample. |
| channel | A place a voice plays in. |
| stream | Music played from its file a piece at a time. |
| cue | A few spoken sounds played in a row, as the co-driver's calls are. |
| sound mode | One value (`SoundMode`) that stands for the sound's quality, channels and mixing switches (more channels, Dolby). |
| plain stereo | The one way sound is placed: by volume and pan only. |

## Network

| Word | Meaning |
| --- | --- |
| session | A network game that one machine hosts and others join. |
| host | The machine that made the session. |
| lobby | The screens where the players of a session gather before a race. |
| inbox | A player's race messages, filed by the receive thread for the game thread. |
| sync round | The host's exchange with every player that makes sure all are ready before a race starts. |
