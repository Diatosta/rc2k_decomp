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

- **Wide screens and any resolution**, 32:9 included, a window you can resize freely, full screen and borderless
  modes (Alt+Enter): [Graphics and the screen](#graphics-and-the-screen).
- **A GPU renderer**, a 3D resolution up to 200 %, anisotropic filtering, anti-aliasing and sharp scaling, and
  replacement textures of any size: [Graphics and the screen](#graphics-and-the-screen).
- **Frame rates above 100**, with a frame limit: [Frame rate](#frame-rate).
- **Full play with a pad**: the controller's own button pictures, profiles for each controller, wheels, an H
  shifter, rumble, bindings that swap, clear and reset, an on-screen keyboard:
  [Controllers and input](#controllers-and-input).
- **Replays of any length** that record every car of a race, look the same at every viewing and can be
  rendered to a video: [Replays](#replays).
- **Network play over TCP/IP or through Steam**, with lobby passwords, ping, computer drivers, a player who
  leaves taken out of the race, and smooth cars: [Network play](#network-play).
- **Three and four players on one screen**: [In progress](#in-progress).
- **Mods**: folders or zips that replace the game's files and add stages, rallies, cars and more, switched on
  the options' mods page with no restart, in network games too: [Mods](#mods).
- **Auto-saving**, a **save code** that carries saved games, set-ups and best times as text or QR codes, and a row
  to delete all saved data: [Saves and files](#saves-and-files), [Save code](Save-code).
- **Straight into a race, a replay or the lobby** from the command line: [Running](#running).
- **Errors shown on a panel** in the window; a damaged file no longer ends the game:
  [Saves and files](#saves-and-files).
- **Linux, macOS, the Steam Deck, a handheld, Android, iPhone and iPad** as well as Windows, with touch controls
  on phones: [Platforms](#platforms).
- **The original's bugs put right**: [Fixed bugs](Fixed-bugs).
- **Gone**: play against the 1999 program over a network, 3D sound and EAX: [Not there](#not-there), [Sound](#sound).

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
- **A graphics card that stops responding** (its driver restarted, say) no longer ends the game:
  the GPU renderer is made again once, on the same settings, a notice says so, and a race waits
  paused behind it. If it happens again within a minute, or the card cannot be started again, the game
  ends and says why. It never changes to another renderer on its own. Only for the "gpu"
  renderer, not OpenGL.
- **Mipmapping** (the graphics page's switch, off at first) now works on every renderer: far
  textures are drawn from smaller pre-reduced copies on the GPU renderers and the software one
  alike.
- **Two graphics pages**: the first keeps the game's own rows (video card, resolution, buffering,
  mipmapping, lens flare, reflections, car shadows, car detail, highlights) and the screen row, with
  "test new mode"; a "more options" button opens the second, which holds the rows added since (rain
  and snow, frame limit, 3D resolution, HUD area, anisotropic filtering, anti-aliasing, sharp scaling, the driver seen from inside); there
  the same button reads "first page" and comes back, as on the advanced page; "test new mode" is on both,
  and "back" leaves the page from either. Pad and keyboard move through both like the other pages.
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
- **Driver seen from inside** (graphics page 2; shown by default): "hidden" leaves the driver, arms and
  hands out of the two views from inside a car, and the steering wheel then turns by the whole angle:
  - with a steering wheel it stands exactly as yours does, at every frame drawn. The angle is the
    wheel's own, before the dead zone and response curve, from the "full rotation" of its
    profile ([Controllers](Controllers#the-axes-list)): set that to your wheel's. With a shorter "range"
    it stops where the car is at full lock;
  - with a gamepad, stick or keys, in a replay and in a car you only watch, it follows the car's own
    steering, at most three quarters of a turn from lock to lock;
  - a split screen has no views from inside, so nothing changes there;
  - from outside, in the mirrors and in replays' outside views every car keeps its driver;
  - a mod's car with a model of its own does the same where its maker named the steering wheel and the driver
    ([Making a car](Making-a-car#the-steering-wheel-and-the-driver)), and is drawn as before where not.
- **Screen sizes.** The resolution list holds the monitor's own modes, the usual sizes of 4:3,
  16:10, 16:9, 21:9 and 32:9 that fit the desktop and those of the game's eight that fit it, each with its ratio, listed by width, then height (the
  same order on every platform, a phone's or a page's own size included). Any
  other size can be set with `custom_width` / `custom_height` in `var/rc2k.toml` (320 to 16384 wide, 240 to 16384 high). No size larger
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
  the window.
- **Screen row** (graphics page): window (the default), full screen or borderless. **Alt+Enter**
  toggles between a window and full screen at any time. The system's mouse pointer is hidden in
  full screen and borderless (the debug window, which is worked with the mouse, brings it back).
- **Full screen has the monitor's own size.** Going from a window to full screen or borderless draws
  the race at the monitor's size, whatever the window's was; so does starting on another monitor.
  Another resolution chosen while in full screen stays for that monitor, and a size set by hand
  (`custom_width`, `custom_height`) always wins.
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
- **No needle from a face to the car**: the back of a two-sided triangle seen from behind no longer draws a thin face from it to the car ([Fixed bugs](Fixed-bugs)).
- **The ending scenes are sharp**: the scene after a championship or an arcade level, and the credits' demonstration, are drawn at the window's size like a race, not at 800 x 600 ([Fixed bugs](Fixed-bugs)).
- **Faces a hand apart keep their order across a wide window**: a fence and the banner hung on it, or the car's shadow and the ground, no longer swap places near the screen's edge, and the headlights no longer change it, whichever renderer draws ([Fixed bugs](Fixed-bugs)).
- **The car's shadow has no holes on long road faces**: a triangle of the road under the car that lay between corners more than 16 m away no longer lost the shadow ([Fixed bugs](Fixed-bugs)).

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
- **Mods** (the options menu's last item, before "back": its own page, with the advanced page's look): one row for each folder in `mods`, with its state (on, off, refused with the reason, folder missing), a page selector ("1-10 of 23", left and right) when there are more than ten, and a button, "add or remove", that opens a page of rows that make a new mod (a form for its id and name), add a mod from a zip or a folder, look in the folder again and remove one (with what the game keeps for it in `var/mods/<id>/`: its settings, HUD places, saved data and stored documents; its records stay); Enter switches a mod (one that offers settings opens their page instead: a row for the mod itself and one for each setting, left and right step a value, at once), left and right move it in the order its files are looked in, at once (what the mod's files were read for is read again); a picture, sound or model the game could not use refuses the mod with the file's name: [Mods](Mods).
- **No stage editor in the game**: earlier versions had a stage editor (a row of the advanced page) and an editor for the connected rally's joins. Both are gone, because RC2KEdit, a track editor by Dummiesman that tests its stages in this game, does the job better. Mods made with them play as before: [Making a stage](Making-a-stage).
- **A mod's settings page shows a long label whole**: when a setting's label is wider than the room before the arrows (about 370 pixels of the 800 wide page), the arrows and the value column move to the right just far enough for the widest label, as far as the widest value still fits; only a label that still does not fit is cut between words with `..`. It was cut at 30 characters, with the arrows over its end.
- **Long names in the mods' lists**: the mods page's list of a mod's menu entries uses the page's width up to its right margin, with the caret at the right end of the row.
- **Advanced** (an item after the original's on the options page, and on the in-race options):
  rows for the renderer, the number of drawing threads, "smooth frames", "buttons in the quit
  question", and the switches that lived in `var/ral.cfg` shown as the feature they control:
  frame counter, films, screenshots, non-linear steering, automatic neutral,
  "saving after every stage" (`sensiblesaving`: every
  stage's review screen offers saving, not only the one before a service), "auto-saving replays" and "auto-saving
  progress" ([Replays](#replays), [Saves and files](#saves-and-files)), and, on a second part of the page reached by its "more" button ("first page" comes back), "controls from saved games" (whether a loaded championship brings its own
  keys, controller set-up and gearing, or keeps the players' current ones) (some take effect at the next race or start, and the row says so). "Apply"
  writes them ([Running and options](Running-and-options), [Settings files](Settings-files)).
- **Cars chosen by category** (the advanced page's "choose cars by category", off at first): the car choice has a third row at the top, over the car and the gearing, for players with many cars from mods. Left and right on it go through all the categories, the classes A8 to A5 and the mods' own categories, and the car row then has only that category's cars ([Running and options](Running-and-options#choosing-cars-by-category)).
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
  letter the game's fonts have (the western European ones; in the Polish version the Polish ones too), whatever the keyboard's layout (input methods work too;
  the game's own keyboard layouts no longer type into fields).
- **Language texts** this game adds to the original's come from one file per language,
  `assets/locale/<language>.rc2k.toml`, built into the program, in English, Portuguese and Polish, with English for any other language ([Language files](Language-files)).
- The fixed pauses between screens keep their length, but a key or a pad's button ends them and
  the window answers meanwhile; closing the window anywhere ends the game properly.
- The Portuguese build's texts: the tyre change's title is no longer cut at its ends.
- The texts this game adds are checked against the characters the game's fonts draw: a test fails when a translation uses one the fonts lack (the fonts draw every accented letter of Western European languages, `ª` and `º`, but not for example `€`, `…`, curly quotes or dashes), so none can vanish on screen. The Portuguese Mods page's help line now reads "1ª linha".
- **The results pages' arrows do nothing when everything fits on one page**: the stage, rally and championship results pages (overall and class) no longer page into empty tables or a caption such as "4294967294-7" ([Fixed bugs](Fixed-bugs)).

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
- **A controller unplugged in a race pauses it.** When the controller a player is driving with goes
  (unplugged, or its battery dead), the race pauses as when the window loses the focus, until a
  key or a pad's button. Not when that player drives with the keyboard, not for a
  controller no player drives with, and not in a network race, which goes on for the others.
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
  count for the times and records, and a replay of it plays back as driven (the driver keeps its
  own memory at a player's wheel, so the rivals drive as against a player). Its Teleport tab puts
  the player's car on a checkpoint (a click on the plan of the line, a number, the stage's
  start) at the car's last step before the replay's next second (at most a second later); a race
  with a teleport does not count either, and its replay is saved as any other's and plays the
  jump on the same step (the replay file keeps where the car was put, in a section of its own;
  such a replay is not also saved in the original's format). A replay saved before this plays as
  it did. A computer driver that stalls twice in one place is put on 20 checkpoints on, as a
  teleport.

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

- The **MF Hothatch**, a car the cheats give, has its **driver and interior views** like the other rally cars, with
  its wipers, its rain on the windscreen and its rev counter working. The original has everything for them in the
  car's model and files but left the views off.
- The **tyre change's** title and prompt are drawn at the font's own spacing, centred, with the
  button's picture on a pad; the second player's too in split screen.
- The **pause binding** (a button on a pad and a key on the keyboard) asks the same "leave?"
  question as Escape, in place of the original's plain pause that waited for a key. The race still
  pauses until a key when its window stops being the active one.
- The race's **leave question** is drawn at the timer's size on a dark plate, with the pictures of
  the buttons that answer it.
- A **mod stage may be cut into sections** (a `sections.toml`): each has its own look (sky, light, fog, rain or snow) that changes
  gradually from one place to another, and its own time at its end (the progress bar stays divided at the timed gates) ([Course sections](Course-sections)),
  written in a few words (`time = "night"`, `fog = "thick"`) and shown at once when the file is saved during a test drive;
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
- A **time trial compares your time at each split with the best drives of your car's class only** (an A7 car with
  the A7 drives, an A8 with the A8): the original compared it with the stage's ten best times whatever their cars, so
  an A7 car was placed and timed against A8 drives. The place and the gaps at a split count only the drives of your
  class (a class with none in the list shows no gap); the best times lists themselves are unchanged. A stage of a mod
  that sets its rivals' times ([Mod stages](Mod-stages#the-computer-drivers-times-times)) has made-up best drives in
  every class, each at its own class's pace and in a car of that class. A replay made before plays its splits as its
  race did.
- The **A8 championship takes every A8 car**: those the mods add, and the A8 cars the cheats give once their cheat is
  typed, and no car of another class or category. In the original only the Max Power Car joined its six cars.
  An A8 car, a mod's or the game's, does not enter the first championship, which has no A8 class.
- A **mod's car shows its class after its name**, as the game's cars do: "Sunrise (A7)". A mod may give its car a category of its own, as the sample "Box Racer (BR7)": in the game's first championship its driver then has 20 places, class pages and a points table of that category, beside the overall ones ([Car files](Car-files#its-category)).
- The **windscreen Pong** can be played: the bat follows player 1's steering.
- The **computer drivers are shuffled** at a championship's start as the game meant, and a
  race's other **hidden slips** were put right ([Fixed bugs](Fixed-bugs)).
- A race can start straight from the command line ([Running and options](Running-and-options)).
- A **mod's HUD pieces** are drawn after the game's own HUD, for each player's view (the whole screen, or the player's part of a split screen), anchored to the view's corners, edges and middle so they keep to them on any screen; the mod's page lists each piece with who sees it, its size and its place ([Interface programs](Program-hud#hud-pieces)). Without such a mod the frame is the game's alone.
- **More different opponent cars, and any car as an opponent** (the advanced page's "different opponent cars" and "opponents" rows): the arcade's computer drivers drive three different cars as in the original, or four or five (a network race's bots are all different); and they are the cars the original draws, cars of your car's class or category, cars about as fast as yours, or any car you could choose, the mods' included. At first both are the original's, and the arcade then draws exactly its opponents. A network race takes the host's choice of cars; a replay keeps its race's ([Running and options](Running-and-options#the-opponents-cars)).
- **The arcade's last level won ends on the menu with the replay and the retry**, after its ending scene and its new car, as a lost level does: drive it again from its first stage, watch or save the replay, change the options, or go to the main menu. The original went straight to the main menu, though every level before the last had its menu.
- **A change of look along a course goes one way**: where a course made of sections (a mod's stage, a connected rally) changes from one stage's look to the next, the fog, and with it the sky, went from light to dark and back several times (four times between the connected Jim Clark rally's fourth and fifth stages); it now goes once from the one look to the other, each sky seen as in its own look and the two cross-faded. The change starts half way along a connected rally's stage (it started at three quarters). It is drawn only: races and replays play as before ([Course sections](Course-sections)).
- **A race the computer drove shows "no time", not ten hours**: when the computer drove a race for you (the debug window's "computer drives", or a stage left to it), the stage and rally result pages, the duel page and the class and overall results show the game's own "no time" mark in place of `10:00:00.00` and leave the top speed out, instead of `0.0 km/h`. Saved files and replays are unchanged.
- **A time trial puts you against the drives of your own car's class**: at each split your time is compared with the best drives in your class only, not with faster classes' (an A7 car is no longer timed against A8 drives), and a stage of a mod has made-up rivals in each class at that class's pace; a mod stage's rival times follow its road's bends and straights ([Racing and the HUD](#racing-and-the-hud), [Mod stages](Mod-stages#the-computer-drivers-times-times)).
- **The progress bar follows the HUD area setting and its band fills the whole top edge**: with a 4:3, 16:9 or 21:9 box on a wide window the bar and its clocks keep to the box and the dark band runs on to both edges of the screen; a mod's piece that replaces the bar is told where the screen's edges lie in its units and does the same, and the clocks on the bar's ends stay over a replacing bar; the replacing bar's parts (the connected rally's rolling bar) take the width the game's own bar's parts take, caps and all, at every HUD setting: [Graphics and the screen](#graphics-and-the-screen), [Interface programs](Program-hud#hud-pieces).
- **A gap of ten minutes or more on the progress bar shows as MM:SS**: the gap clocks at the bar's ends had room for one digit of minutes, so 10:30.00 showed as 0:30.00; from ten minutes they now show minutes and seconds, without the hundredths (see [Fixed bugs](Fixed-bugs)).

## Replays

- **The names over the cars can be shown and hidden in the replay viewer**, with the same key or controller button as in a race, on the still picture and during the play, which goes on ([Names over the cars](Network-play#names-over-the-cars)).
- **A damaged part comes off at the same moment in the race and in its replay**: a part of the body broken off by its dents came off at the first step after a frame was drawn, so the frame rate decided when; it now comes off by the race's steps alone, and a replay plays it off where the race did ([Fixed bugs](Fixed-bugs-in-detail#a-damaged-part-broke-off-when-a-frame-was-drawn-not-by-the-steps)).
- **A replay needs only the mods its race used**: a new replay keeps the mods whose files or settings decided its race (its stage, rally, course builder, cars, and mods every race reads; a setting only where a file of the race binds it), so changing, switching off or removing a mod it did not use no longer stops it. An older replay passes over an installed mod that decides nothing its race used. A mod the race used that is missing or has other files is asked about ("Watch it anyway?") instead of refusing, unless the race's stage or car is gone from it; a race on a built course opens without a question whatever else of its builder's mod changed: it plays a kept build of that very course, or builds it again and asks only if what is built is another course; a save's `.bak` and a cut-off write's `.tmp` no longer count as a change of the mod ([Mods in play](Mods-in-play#replays-and-saved-games)).
- **The replay viewer greys its "another replay" button while it shows the last race's replay.** Opening another replay copies it over the last race's (`var/tmprpl`), so while the replay just driven is shown (the viewer opened after a race) the button cannot be chosen, as in the original: the arrow keys and the pad pass over it. The original left it out of the panel then; the button is now drawn in grey, as the other buttons that cannot be used are, so the gap in the row is explained. Save the replay first, then open another from the replays menu.
- **A replay plays its stage the way it was driven.** The original's viewer loaded a stage the way the last race of the session had run, and the course's own way after a start of the game (its replays kept the way only in their enciphered part), so an arcade replay without the reverse cheat, or a championship replay with it, was played on the other way's checkpoints after a restart (the car drove right, being put back where the race had it every second, but its progress, the replay cameras along the racing line and the one-way scenery were the other direction's). A replay now records the way and the viewer loads the stage that way. Older replays are read from their enciphered part; an old network replay whose player had chosen another stage is refused with the reason. [Replay files](Replay-files#the-sealed-part), [Fixed bugs](Fixed-bugs-in-detail#a-replay-of-a-reversed-stage-played-the-stage-forwards).
- **A replay calls the pace notes where its HUD is on.** The original's viewer called none: no co-driver's voice and no arrows in any replay. Now a replay (of any stage, a mod's, a course a program builds, an old one too), watched or rendered to a video, calls them as the race did for each car shown in a view whose HUD is switched on: the arrows with that view's pace-notes piece, the voice with the player's co-driver settings (language, volume, style) and only for a car whose sounds are heard, a split screen as the race does. With the HUD off, while the replay stands still and at half or a quarter of the speed, nothing is called; the notes are passed over in silence, so none comes late in a burst when they are heard again, and after a jump the calls start from the new place (the old place's arrows gone). Nothing of the car's driving changes and the replay files are the same.
- **The car's messages are shown in a replay.** The original drew none while a replay played. The replay's physics runs as the race's did, so the damage and wear warnings (and the other notices a car raises) come at the same moments, and the banner shows them when the viewer's HUD pieces include the message bar (the player's own settings, or those the last race took in). Damage a car already carried into the stage raises its warnings at the stage's start, in the replay as in the race. Replays are unchanged and still compatible both ways.
- **A replay has no length limit.** The own format held 90 minutes (5400 blocks); the index of a longer
  replay is made as long as the race, with a trailer that says so (a replay of 90 minutes or less is
  written as it always was). The tables the viewer edits with (places, cameras, undo, clipboard) grow
  with it; a 3 hour replay takes about half a megabyte of them. The viewer's panel shows a time of an hour or more as H:MM:SS (the hundredths left out; the original's replays never reached an hour). [Replay files](Replay-files#the-file), [Fixed bugs](Fixed-bugs-in-detail#the-replay-viewer-hid-the-hours-of-a-long-replays-times).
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
  [Fixed bugs](Fixed-bugs-in-detail#a-saved-replay-showed-other-places-at-the-checkpoints-than-the-race).
- **A replay just opened shows its layout before it is played.** In the original a replay opened from the
  menus (or after a race) was drawn, until it was first played, as the race the game held last: one view of
  the first car, whatever car or layout the car item chose. Here the still frame shows the chosen car, pair
  or group (in its arrangement) at once; see
  [Fixed bugs](Fixed-bugs-in-detail#a-replay-viewers-still-frame-ignored-the-layout-until-first-played).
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
  texts are our own, in the `.rc2k.toml` files (`viewer.tip_*`).
- **Replays can be rendered to a video**, with its sound: the viewer's "render to video" button
  (a third row under its two rows of buttons, showing the snapshot button's camera) opens a dialog
  in the error dialog's style before anything is rendered. Its rows, changed with Left and Right
  (Enter steps them on): the video's **size** (the screen's own, or any
  resolution the graphics page lists: the game's sizes, the monitor's modes, the usual sizes that
  fit the desktop and a size set by hand), the **frames a second** (the rates of the graphics
  page's frame limit, and 30 and 60 whatever it lists), the **part** (the whole replay, from the
  place shown to the end, or between the viewer's marks when they are set), the **quality** (low,
  medium, high, best: on a graphics card's H.264 encoder about 9, 13, 19 and 24 Mbit/s at 1920 x 1080 and 60 frames a second, "best" the same to the eye as the frames themselves; the numbers each encoder is given are on [Running and options](Running-and-options)), the **encoder** (automatic:
  a graphics card's H.264 encoder when one works (up to 4096 pixels wide), else its AV1 encoder,
  which makes a render about three times faster; or the software one only) and the **sound**. The
  folder and the file's name (`savedata/videos/replay_<date>_<time>.mp4`) are shown; they cannot
  be edited here (`--out` names any file from the command line). "Render" starts, "cancel" or Escape
  leaves the viewer as it was. The size, rate, quality and sound are kept in `var/rc2k.toml`
  (`[display.video]`) for next time; the part is not. The video is **drawn at the size chosen**
  (1440p or 4K are real 1440p and 4K frames, not an enlarged screen): the game starts a second copy
  of itself, with no window and no sound device, on a copy of the replay as it is viewed (edits
  included) in `savedata/videos/`, and the viewer waits behind a panel with a bar, the frames written, the speed, the time left
  and a cancel button. Cancelling (button or Escape) ends the copy and removes everything it
  wrote; when it ends well a notice says the video is ready, and the viewer is where it was, the "render to video" button still chosen (the viewer's shortcut keys work on that row too). The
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
  `ffmpeg` on the path (H.264 with AAC sound when it has them). The video shows the HUD pieces of
  the mods that are on as the viewer does (the connected rally's route bar in place of the game's
  progress bar, the damage panel); `--no-mod-hud` leaves them out.
- **A replay looks the same at every viewing.** The random numbers of a viewed replay (which roadside
  objects light up, the replay camera's cuts, the mud on the car, the particles) start from the
  seed the replay's header records, not from the time as in the original, so watching it twice, or
  rendering it to a video twice, gives the same pictures (night frames included). It is the same
  for both replay formats; the race itself is not changed.
- **Replays and saved games made with mods** (see [Mods](Mods)) keep the mods they were made with. A replay whose mods that
  change how the game plays are not the same asks before it plays; a saved game is refused, with the reason. The viewer has a **mods** button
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
  minute for eight cars of which seven are driven elsewhere. Every car of such a replay is drawn with its own model (the original's header names four), and in a network race's replay every player's car's headlights light the road in every view, followed in one view or split between players (as in a split-screen race); the viewer draws with the player's graphics options, as a race does. A replay of the new format has no such limit (the original's was cut at 30 minutes); its original-format twin is cut at 30 minutes.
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
- **A race with a teleport keeps its replay, and it plays exactly**: the debug window's teleport (and the computer driver's jump past a place it stalls at twice) now waits for the car's last step before the replay's next second, at most a second, and the replay keeps where the car was put, so the viewer puts it there on the same step; such a race's auto replay is saved like any other. Replays saved before play as they did ([The debug window](The-debug-window#teleport-the-car-put-on-the-line)).
- **A replay shows "get ready" only at its start, and only with the messages on**: a replay played from the middle no longer starts with the race's "get ready" over it, and a view whose HUD (or its message display) is switched off in the viewer shows no message at all, at the start either. A race is unchanged ([Fixed bugs](Fixed-bugs)).

## Network play

Details on [Network play](Network-play). The protocol is this project's own, so the program plays
against other copies of itself and not against the original; TCP/IP is offered (no modem, serial
or IPX connection), and Steam when Valve's library is beside the program (it is loaded at run time, so there is no separate build).

- **Password**: a host can lock its session; the session list marks it "[locked]" and a joiner is
  asked for the password. It is checked without being sent.
- **Names over the cars**: every other player's car has its player's name and ping over it in a race, in the colour of its
  marker on the map; a key and a controller button of your choice show and hide them
  ([Network play](Network-play#names-over-the-cars)).
- **The host's address is asked on joining** over TCP/IP, and Ctrl+V pastes in every field where you type.
- **Ping** is shown after each player's name in the lobby. **Un-ready**: the ready button becomes
  "not ready" and takes the ready back before the start.
- **Finding hosts**: with no address typed, the search also asks the peers of a Tailscale network
  and the last host joined, so a host over Tailscale is found with no address.
- **Bonjour**: hosted games are announced over Bonjour (mDNS) and the search listens for them
  beside its broadcast, so an iPhone (no broadcasts for apps on iOS) and networks that drop
  broadcasts find their games with no address typed.
- **The host's stage** is shown to everyone, every machine's loading progress is listed while a
  stage loads, and "NN%" shows a racing player's progress in the lobby; the chat is in one order
  on every machine. **Every player's marker is on the progress bar**, each in the colour of that player's marker on the map disc (the bots', which the disc does not show, are not on it).
  The connected rally's own bar shows them too: on its window of the course, and on the thin bar of the whole where a car is further off.
- **The other players' cars are as worn and damaged as in their own game**: a car could smoke, lose parts or stand broken on your screen while its driver's was still sound. Its own machine now tells the others its wear and damage about once a second ([Network play](Network-play#the-other-cars-damage)).
- **A player who leaves a race** before finishing has their car taken out of it on every other machine and the others are told ("<name> left the race", in the style of the car's warnings: the race's message font with its outline, no box, blinking); a finished player's car and time stay. The map disc shows the other players' cars (not the bots'). The loading screen's list of progress is a framed box inside the picture, at the left and half way down; a machine whose load is done keeps following the others' figures in it until the race starts ([Network play](Network-play)).
- **Smoother other cars**: the other players' cars are shown where they are now, not where their last message left them: each message's age is worked out (half the round trip, plus how late it came against the steady three a second), the car's place and heading are carried forward by that age on its velocity and spin, and the small difference left is corrected over about a third of a second by a spring that keeps its own speed from one message to the next, so a late message no longer makes the car trail and then surge. A car ten metres or more off is still put at its place at once. Only the receiving machine changes: nothing sent differs, and players on this build and an older one play each other.
- **A computer driver's car in a network race that rolls over or gets stuck is put back on the road**, as a player's car is by the reset key and by the game's own stuck count: after seven seconds turned over (driven wheels off the ground) or not moving (under 2 m/s: pushing against a hay bale, a wall or another car). A car that is only slow but moves on is left alone, and so are the arcade's and a single machine's computer cars, which stay where they lie as in the original. Every machine counts for the copies of the computer cars it drives, so they also go on after the host's own race is done.
- **A network race's replay is saved on its own** when "auto-save replays" is on (the advanced page), on each machine whose car finished, as a single race's is (the same twenty auto replay files).
- **`/kick <name>`** in the chat: the host puts a player out.
- The lobby has a "settings" button and, after a race, "save replay". A row of buttons whose texts are
  too long for the screen, as in Polish, stands closer together.
- **The lobby names the session's mods** above the players' table ("mods: a, b"), and says "no mods"
  when the session has none, also when no mod is installed: [Mods in play](Mods-in-play).
- **A rally whose course a mod's program builds can be raced over the network**: every machine builds the course itself from the host's order while the loading screen shows each player's progress, and the race starts only when every machine built the same course (by its hash); otherwise it is called off, everyone back in the lobby with the reason ([Network play](Network-play#a-course-a-mods-program-builds)).
- **The lobby's stage name** is on the line of the table's headings, in their font, not over the picture at the top left.
- **Computer drivers in network races**: the host's "bots" button in the lobby adds up to seven computer-driven cars to the race, as the arcade has them, spread on the course like the arcade's opponents, half a sector apart; they are not on the map disc, the stage bar or the players' table (a label in the lobby tells every player how many there are); they keep driving while a machine is paused ([Network play](Network-play)).
- **Ghost mode in network races**: the host's "ghost" button in the lobby (off at first) lets the race's cars pass through each other, players and bots: no contact, push, contact sound or damage between cars, while walls, objects and the ground stay solid. All players start on the same spot, in the middle of the road; the bots stay spread along the stage. A car near your own is drawn see-through, the more the nearer, and one standing on it is not drawn. Every player reads it in the lobby and as the race starts, and the replay plays the same way ([Network play](Network-play)).
- A port in use is said so; the failure of any start is written to the log.
- **Steam is looked for again**: until Steam has started, the game looks for it each time the network pages open (Steam started after the game is found), and the list of connections says on a line why Steam is not listed (not running, its library missing, or the library's reason).
- **Steam transfers wait for the line**: a large transfer (the host's mods) waits while Steam's send buffer is full instead of ending the connection, and a Steam connection that ends is logged on both machines with Steam's reason, which a joiner's notice carries.
- **Mods taken from a Steam host are kept for its next lobby**: they were asked for again in each new lobby, as the host was known by the lobby and not by its Steam account.
- **Steam invitations**: accepting one (or "Join game" in the friends list) joins that lobby from any menu; during a race or replay it waits for the menus, and in a network game it is ignored.
- **Steam Input and the pad** (Windows): with Steam Input on for Spacewar (the application network play runs as), Steam replaces the pad with its own virtual one, which may send nothing the game uses. When an XInput slot reports Steam's virtual gamepad the game says so once; the fix is in Steam (the controller settings of Spacewar, or Steam Input off for it). The log lists every XInput slot and joystick for ten seconds after Steam starts.
- **Command line**: `--host`, `--join`, `--name` and `--port` go straight into the lobby.
- **Several copies on one machine** (`--allow-another`, or `--instance 1..8` with a folder of its
  own for each) play each other.
- **Network races on a course a mod's program builds**: a host can choose a rally such as the connected rally for a network game; every machine builds the course itself while the loading screen shows each player's progress, and the race starts only when every machine built the same course, else it is called off with the reason and everyone is back in the lobby. Before, every machine raced the rally's first ordinary stage without a word ([Network play](Network-play#a-course-a-mods-program-builds)).
- **A player who leaves while a network race loads is not waited for**: the race starts without them and their car is taken out at the start. Before, everyone stayed on the loading screen for good ([Fixed bugs](Fixed-bugs)).
- **Joining a Steam game with the host's mods works**: the mods now go over Steam at the pace of the line, where a transfer of more than half a megabyte used to end the connection at once ("the connection to the host was lost"); when a Steam connection does end, the notice and both logs say Steam's reason. Steam started after the game is now found when the network pages open again, and the list of connections says why Steam is missing ([Network play](Network-play#playing-through-steam)).

## Mods

Making a mod is on [Modding](Modding); what each version of the program added for mod makers is on
[Changes for mod makers](Mod-changes).

- **Mods**: folders (or `.zip` archives) in `mods` whose files replace the game's of the same name, switched on and ordered on the mods page (the options menu's last item), at once with no restart; a mod may ask for a version of the program (`game`) and for other mods (`depends`) and offer up to five settings (a switch, a slider, a choice) on a page of its own, one that decides how the game plays kept with replays and saved games, and some of its files may depend on a value; a replay or saved game plays with exactly its own mods: [Mods](Mods); a mod may hold programs, WebAssembly modules the game runs in a sandbox (HUD pieces, menus and pages, courses): [Mod programs](Mod-programs).
- **Add and remove mods from the mods page**: a zip (or a folder) picked with the system's file dialog, the browser's on the web, is checked as a mod and put into `mods`, listed off at once; a mod is removed after a question that names the mods needing it: [Mods](Mods#adding-and-removing-a-mod-from-the-page).
- **Any number of cars from mods**: there is no limit to the cars the mods in force add. The car choice changes the name, class and pages at once with every press, and a mod car's body and pictures appear a moment later when they were not yet loaded; the game never waits for them: [Car files](Car-files#many-cars-at-once).
- **Network races on a stage of a mod**: every machine races the mod's course the host chose, and a later race of a stage of the game is the game's: [Mods](Mods-in-play#network-games).
- **Mods in a network game**: the host's mods that change play are the session's; a machine that lacks them takes them from the host if its player agrees: [Mods](Mods-in-play#network-games).
- **Mods that change play keep out of the game's records**: with a car patch, a new car or other play-changing files in force, times, scores and holders go to `var/mods/records.toml` (a set of their own for each combination) and the game's `hst.dat` is left as it was; a network game is played with the host's such mods, which a machine that lacks them can take from the host with its player's consent, and the player's own come back afterwards: [Mods](Mods-in-play#network-games), [Mods](Mods-in-play#the-games-own-records).
- **Replays and saved games keep their mods**: a replay asks before it plays when the mods that change play differ, a saved game is refused; a replay checker button in the viewer; saved games also in an own-format file: [Mods](Mods).
- **The info menu's best times and best scores show the mods' rallies**: the Best times screen's rally counter goes on past the game's six rallies to each rally of the mods in force (with its stages, both stage sets and the time trial and alternative tables as for the game's), and the Best scores screen has a page after the game's eleven for each of them with its ten best arcade scores, named by the rally, then a page for each group of the best scores a mod's championship keeps (its own, in the mod's `var/mods/<id>/best_scores.toml`); a mod's pages appear only while the mod is in force, the game's own pages and their order are as they were: [Mods in play](Mods-in-play#records).
- **The arcade's level choice holds every level the mods make, and the mods' rallies go the other way round in the arcade**: every level the mods make is an object of the level choice's carousel after the game's six, turned through with Left and Right like the game's levels (`--level 7` on in the same order, up to 96 levels), where it showed only the first six. A rally of a mod's own stages is now driven in the arcade (and in the second stage set of the single rally and the time trial) the other way from its file, a forward stage backwards and a reverse one forwards, as the game drives its own stages; the first stage set goes as the file says. The game's own six levels are as they were: [Mods in play](Mods-in-play#where-a-mods-rallies-show).
- **A busy computer no longer stops a mod's HUD**: the time limits of a mod program's calls count the processor time the game's thread gives the call, not the clock, so a machine busy with other programs (a build, a download) or a short stall of the whole game no longer makes a HUD piece's call "take too long", restarts the program or slows its HUD; a program that itself runs too long is stopped as before. In the browser, which gives no thread's processor time, the clock is still the measure ([Interface programs](Program-limits#calls-allowances-and-what-stops-a-program)).

## Saves and files

- **Auto-saving progress.** The advanced page's "auto-saving progress" switch (off at first; `auto_save_progress`
  in `rc2k.toml`) saves a championship's game on its own where the game offers a save (so never where a saved game could not be made by hand): at a stage's review when the "saving after every stage" switch is on or a service comes next, and at the end of a section, into one of ten files `savedata/savegame/auto0` ..
  `auto9`, in the saved game's own format. Once all ten are in use the oldest is replaced. The load list of
  saved games has an eleventh page, "Auto", with the ten newest, newest first, named by the car, the stage, its
  number in the rally and the time of day; it can be loaded from, and the saving screen does not show it (its page steps stop at the last of the
  hundred slots, and it opens on that page when the Auto page was the one shown last). The
  hundred slots and their files are never touched ([Saved games](Saved-games)).
- **The mods' kept states on the load screen.** After the Auto page the load list has a page "Mods" (more than ten:
  "Mods 1/2", ...) with the states the programs of the mods in force keep to go on from, such as a mod's
  championship; they are the mods' own (in `var/mods/<id>/`), never the game's saved games, and the screen cannot
  delete them (a mod lets one go on its own page). With none, there is no such page.
- Every file the original wrote keeps its format: replays, saved games, car set-ups, best times,
  `var/ral.cfg`. Saved games, car set-ups, the best times (`var/hst.dat`), the options (`var/ral.dat`, `var/rc2k.toml`) and the menus' changes to `var/ral.cfg` are written whole or not at all (a name beside the file, then put in its place), so that a crash, a power cut or a full disk leaves the file that was there, never a cut one. A file of these that cannot be written when the game saves (the options, the best times, a mod's records) no longer ends the program before the others are saved: a notice names the file, `rc2k.log` has the reason, and the rest is written. A saved game, a car set-up, an auto save or an auto replay that cannot be written is told the same way, and a saved game whose file is damaged is told as damaged instead of showing an empty slot. The best times and scores are written as soon as their page was shown after a stage (the championship's, the time trial's, the arcade's), not only when the game is left.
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
  "Guru Meditation" box. When what is wrong is a missing file of the game, the panel says which
  file and what to do about it, in English or Portuguese; the code and the details are in
  `rc2k.log`. A stage whose own files are missing says the same and goes back to the main menu. Troubles belonging to one file no longer end the game: a damaged saved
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
- **A save that is cut never costs the file that was there**: saved games, car set-ups, the best times and the options are written under a name beside the file and then put in its place, so a crash, a power cut or a full disk while saving leaves the old file whole (before, the file was emptied first and then written).
- **A damaged options file is kept**: a `var/rc2k.toml` that cannot be read (a hand edit gone wrong) is copied to `var/rc2k.toml.damaged` before the game writes the file anew, so the record holders, rally times and players in it are not lost.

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
- **Safe mode: `--no-mods` starts the game with no mod at all**: nothing of the `mods` folder is read, a notice says so, and the mods page shows your list switched off for the run, unchanged for the next start; what needs a mod (a modded replay or saved game, a network game whose host plays with mods) is refused with its reason: [Mods](Mods#safe-mode).

## Platforms

- Windows (32 and 64 bits), Linux, macOS, the Steam Deck, the Anbernic RG34XXSP handheld,
  Android phones and tablets, and the iPhone and iPad; see [Platforms](Platforms), and
  [Installing the game](Installing-the-game) for each one's steps. The program carries the project's icon on every system.
- On Android, iPhone and iPad the race has touch controls (a steering area, pedals, handbrake, gears, camera, lights, pause) and the menus take taps and drags: [Android](Android), [iOS](iOS).
- The pages' touch layout (taller buttons, hints for a finger's slides) is the phones' and tablets' own; `--pointer touch` or `pointer = "touch"` in `var/rc2k.toml` shows it on any build, for trying it out ([Options files](Options-files)).
- On macOS the installer puts "Rally Championship.app" in Applications and the game's files, saved games and mods in
  Application Support, so a new version is dragged over the old one ([Updating on macOS](Installing-the-game#updating-on-macos)).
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
- The game is installed into a new or empty folder only: the removal takes the whole folder.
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
