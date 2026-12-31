# Fixed bugs in detail

*Category: [Building and running](Building-and-running)*

The full entry of every bug of the original game that this version fixes. The short list for
players, in groups, is [Fixed bugs](Fixed-bugs); newest entries come first here.

Addresses are those of the original executable. Each entry says:
- **What**: the mistake in the original's code.
- **In game**: what a player could see or hear (or that nothing shows).
- **Seen**: whether it was seen in play or found by reading the code.
- **Fix**: what this version does instead, and where.

A new entry goes at the top here, with one row in its group on [Fixed bugs](Fixed-bugs) under the same name.

---

## Another player's car was damaged and worn differently on each machine

**What it is:** in a network race every machine drives its own copy of every car from its driver's inputs, and the owner's messages correct the copy's place (each 32 steps) and its lights and dents (each 256). The car's wear and damage gauges (engine, gearbox, suspension, brakes, tyres, body) were never sent. How hard a car hits a wall depends on its exact place and speed, and the copy's differ a little, so each hit, scrape and jump wears the copy by another amount, and nothing takes the difference back.

**In game:** the longer the race, the more the two cars differed: the other player's car smoked, lost its bonnet or stood with a broken engine on one screen and was sound on the other. A copy that breaks down is also driven by a weaker engine, so it drags against the corrections of its place. It shows most in the connected rally, where one race holds every stage and nothing is repaired between them. Measured with two games on one computer, both cars swerved into the banks every few seconds for a minute of the connected rally: one car's engine stood at 2.4 on its own machine and at 3.6 on the other, its cooling at 3.9 and 5.9, and once parted they stayed apart to the end. On a stage of the game one hit the owner's machine never saw left the copy's engine at 5.0 against 1.0. The same runs with the fix had them equal at the end, and a hit seen on one machine only was put right within 1.3 s, the time between two messages. Without hits the copies hardly part: after 75 seconds of clean driving, without the fix, every gauge but the dampers' and brakes' heat was within 0.06.

**Fix:** each machine sends the gauges of its own car, whole, every 128 steps (1.28 s), and the others put them in their copies, where the next step works out from them what follows (the totals the panel shows, what has failed, the smoke). A copy still wears between two messages, by its own driving. The computer drivers' cars do not wear and have none. The message is one of its own (`DGSM`), so an older version leaves it and races on as before. Code: `src/net/send_damage.rs`, `rc2k_core/src/net/race.rs` (`Kind::Damage`), `src/net/send_inputs.rs` (`DAMAGE_FIELDS`); the message: [Network messages](Network-messages).

## The first two cars of a network race ran on the tyres of each machine's last race

**What it is:** a network race sets every car up for the stage by itself (tyres, gears, suspension), since its players choose nothing. After that the first two cars were given the tyres the players had chosen, as in a race on one machine. In a network race nobody has chosen any: those numbers were what the machine's last race had left, or 0 after a start.

**In game:** the first two players' cars could run on dry tyres on a gravel or snow stage, where the others had the right ones. Two machines that had raced different stages before gave the same car different tyres, so the copy of a car slid and wore otherwise than its driver's own. Found by reading the code.

**Fix:** in a network race the cars keep the tyres of their set-up, on every machine alike. Code: `src/race/race_cars.rs` (`keep_set_up_tyres`).

## The Seat Cordoba lost its roll cage instead of its rear bumper

*Fixed*: 2026-12-25.

- **What**: each car's record names which group of its model's faces is which part. The Seat Cordoba's names group 16 (`0x10`) as its rear bumper; in the car's model that group is the roll cage inside the cabin, and the rear bumper is group 17 (`0x11`). The other 22 cars whose records name a rear bumper name the right group.
- **In game**: when the Cordoba's rear bumper broke, the bumper stayed on the car and the roll cage went from the cabin.
- **Seen or read**: reported from play; the groups measured in the car's model.
- **Fix**: the record names group 17 (`src/race/light_records_store.rs`). A part that has come off touches no car, so races and their replays drive as before; a replay recorded earlier shows the bumper come off where the cage went. The Blender add-on's table of the game's cars has the same number put right.

## A damaged part broke off when a frame was drawn, not by the steps

*Fixed*: 2026-12-22.

- **What**: a part of the car's body breaks off when its damage figure reaches its limit (`0x462386`, in the car's physics step). The damage figure is not the physics' own: it is how far the dents have moved the part's corners, measured by the effects (`0x4D0EB4`, after the dents' reshaping `0x4D08DD`) and copied into the car (`0x45699C`), and both run only when a view is drawn (`0x456336`), not with the steps. So a dent became a broken part at the first step after a frame had measured it, and how many steps fell between two drawn frames (the frame rate, how busy the machine was, the game's speed) decided at which step the part came off.
- **In game**: a race and its replay could break a part a few steps apart, or one of them a second later: the part flew off from another place and at another speed, and the replay check (`replay check` in `rc2k.log`) found it apart. How the car drives does not change: the parts that break this way are only drawn, and a part that has come off touches no car.
- **Seen or read**: seen in the replay check of a connected-rally replay (a part that had come off in the race had not yet in the replay, played on a newer build); the cause read in the original (the measure and its copy are called from the view's drawing alone).
- **Fix**: the car's step measures its dents itself, from the dent marks it has at that step, before its broken parts are looked at (`physics::measure_dents`); the drawing's own measure then finds nothing new. A part breaks by the steps alone, so a replay plays it off at the same step as its race. A replay recorded before may still show a part that came off a step or so apart from its race (the loose part's place differs a little at the next second); the race itself plays the same.

## "Get ready" showed in a replay wherever it was played from, and with the HUD off

*Fixed*: 2026-12-22.

- **What**: the notice "get ready" is set when a race is set up (`0x444C1D`, called by the race's set-up alone) and stands for the first three seconds of the race. A replay file does not hold the notices, and the replay viewer's play starts from any place without setting them up again, so a play carried on with whatever notice the place looked at before had left standing: the one from the race's set-up, at any place of the replay, or a split time's or a warning's. The banner strip is drawn whatever the HUD options say (`0x45B7B1`), so the message also showed with the viewer's HUD switched off, or its message display.
- **In game**: playing a replay from the middle (play from here, a slider or button jump, the marks) showed "get ready" for about three seconds at the first frame, over the start of a stage already well under way; a replay with its HUD off still showed it at its start.
- **Seen or read**: seen in a video rendered from the middle of a stage; the cause read in the original (the play does nothing to the notices, the strip has no switch).
- **Fix**: a play sets the cars' messages as the race had them where it starts (`race::set_replay_play_messages`): at the replay's start "get ready" with its three seconds, three seconds' worth fewer the further in it begins and none after them; the split gaps and time labels are those of a race's start. A replay's view draws its notice strip only while its HUD has the message display on (`rc2k_core::hud::strips::notice_allowed`; a view whose HUD is switched off has no pieces at all); the same for a split screen of three or four players and for the words a mod's program is given as the car's message. A race is as it was.

## The back of a two-sided triangle seen from behind drew a needle to the car

*Fixed*: 2026-12-20.

- **What**: a two-sided face's back is drawn with its two triangles' facings flipped. A triangle has no second triangle, which counts as facing away; flipped, it counted as facing the view, so when the triangle's back faced the eye both "triangles" seemed to face it and the face was drawn as one quad whose fourth corner is no point. The record that corner read was another thing's projected point, most often a corner of the car.
- **In game**: a thin face in the triangle's picture (a hedge's, a tree wall's) stretched from the triangle to the car, swinging with the car as it moved, seen from hundreds of metres. The connected rally's built courses have many such triangles.
- **Seen or read**: seen in play (the connected rally's arcade levels, Isle of Man and Ireland backwards), then traced to the face drawn.
- **Fix**: a triangle's missing second keeps facing away on its back (`rc2k_core::race::face_drawing::back_facings`), so its back is drawn as the one triangle it is.

## A gap of ten minutes or more on the progress bar lost its tens of minutes

*Fixed*: 2026-12-19.

- **What**: the four clocks on the progress bar's end caps (the gaps to the cars ahead and behind) have a place for one digit of minutes (M:SS.hh), and the tens of minutes were left out.
- **In game**: a gap of 10:30.00 showed as 0:30.00, and one of 12:00.00 as 2:00.00.
- **Seen or read**: read in the clock panel's rectangles (`rc2k_core::hud::panels`).
- **Fix**: from ten minutes the clock shows MM:SS, the hundredths left out, centred on the same places (`panels::clock_sprites`), as the lap panel does for an hour.

## Some cars were shown as another car beside the clocks of the progress bar

*Fixed*: 2026-12-29.

- **What**: the clocks of the cars ahead and behind, on the progress bar's end caps, each have a small side picture of the car. The game's sheet holds 23, for its first 23 cars, and a car with a higher number was held to the last of them. The time trial of a course of several stages (this version's own) also took the driver's nationality for the car.
- **In game**: each of the game's 11 further cars (the bonus cars) was shown as a Mitsubishi Evo there, and so was every car a mod adds. On a course of several stages the picture had nothing to do with the car.
- **Seen or read**: seen in an arcade race against a mod's car, then read in the rule that picks the picture; the nationality was read on the way.
- **Fix**: a car without a small picture of the game's gets one made from its picture of the results rows, as the game's own are, or for a mod's car without one from its icon (`rc2k_core::hud::small_cars`): the whole car in its own proportions, standing at the bottom of the same 36 x 13 pixels. They are made while the race loads, of the cars that race can show (`hud::small_cars`). The first 23 cars' pictures are the game's, as before.

## Bends past the 12 500th checkpoint of a long course were graded from one place

*Fixed*: 2026-12-19.

- **What**: an `auto` pace note's corner is graded from the route's turn between the place the next note starts (less one slot) and the note's end. The game holds that place to slot 0x1869F at most (`0x441D5F`), checkpoint 12 499, while its checkpoint tables hold 24 576 checkpoints. Past checkpoint 12 500 every `auto` corner was measured from checkpoint 12 499, so its turn took in all the road between.
- **In game**: none of the game's stages is that long (the longest has about 5 100 checkpoints), so nothing showed in the original. A connected rally's drive is six stages and their roads in one course, and most drives pass 12 500: its co-driver called the bends past that point a grade or two off ("left 2" for a gentle left 4), the corner signs as well.
- **Seen**: in the check of the connected rallies' calls (each stage's calls in the joined course against the stage alone): the last stage of Wales forwards, some of its corners a grade or more off.
- **Fix**: the place is held to the last slot of the checkpoints the tables hold (`rc2k_core::race::pace::corner_start`). Every place of a stage of the game is far below both bounds, so the game's stages and their replays are unchanged.

## A time trial timed a car against the best drives of faster classes

**What it is:** at each split of a time trial the game compares the car's time with the stage's ten best drives (race mode 3, `0x48C997` copies them into the race, the split's comparison reads all ten). The ten are one list for every car class, and the made-up drives a new list starts with take a random driver among the first 170 (`0x47CB74`: A8, A7 and A6 drivers, with their cars) at the A8 class's pace. So a car of one class was placed and timed against drives of any class, an A7 car mostly against A8 times.

**In game:** the place and the gaps at a split named A8 cars and A8 times to a driver in an A7 or A6 car, so a good A7 drive looked seconds slow. On a mod's stage whose rivals' times are set, the made-up drives also had split times, all at the A8 pace.

**Seen:** in play, on a mod's stage (an A7 car against A8 cars at the first split).

**Fix:** a car is compared with the drives of its own car class only (`rc2k_core::physics::splits::keep_class`, `src/physics/compare_split_times.rs`); a list's place counts those drives. A mod's stage that sets its rivals' times has made-up drives in every class, each at its class's pace and driven by a driver of that class (`stage_times::class_paced_drives`). The best times lists stay one list. A replay records that its race compared by class (the `LGCL` section); one made before plays its splits as its race did.

## A replay of a reversed stage played the stage forwards

**What it is:** the way a stage is driven (0: the course's own way, 1: backwards) is a setting of the race, which the race takes from the front end when it starts. The replay keeps it only inside the enciphered part of its header, which the original never read back, so the viewer loaded the stage the way the last race of the session had run, and the course's own way after a start of the game. A replay of a backwards race played wrong when viewed after a restart or after a race the other way; a replay of a race the course's own way played wrong only when viewed after a backwards race. In the original the arcade drives its stages backwards (the "captain reversi" cheat turns them the course's own way) and the championship the course's own way (the cheat turns them backwards); here also the second stage set and a mod's rally (a stage listed with `direction = "reverse"`).

**In game:** hardly visible. The replay puts its car back where the race had it at the start of every second, so the car drives the road as it did; what follows the stage's direction was the other way's: the checkpoints the car is counted through (its progress counted backwards along the course: on Sample Mix stage 3, 751 then 713 of 1764 where the race had 984 then 1021), so the progress bar and anything placed by checkpoints, the replay cameras laid along the racing line, and the scenery objects kept for one direction (shown or touched). The replay check reported the car's state apart from the first second on. This is the same from the replays menu and from the command line. Measured on the build before the fix, each replay recorded, the game restarted and the replay opened through the menus: arcade 1-1 without the cheat and Sample Mix stage 3 (a mod rally's reversed stage), none of their state hashes the same (0 of 32 played each), where the fixed build plays the same files with all of them the same; replays of races the course's own way (the arcade with the cheat) played right after a restart before as after.

**Seen:** in a headless test of a mod rally's replays; the cause found by reading the viewer's stage loading and the original's (only the front end's settings copy, the credits, the developers' front end and the network set-up write the race's direction).

**Fix:** a replay now records the way its stage was driven (the `DIRN` section of the own format) and the viewer loads the stage that way. A replay written before keeps the way in its sealed header part: the viewer deciphers it and takes the way when the stage there is the replay's stage; a network replay of a player who had chosen another stage cannot say, and is refused with the reason rather than played the wrong way. Code: `rc2k_core::race::replay::replay_direction`, `rc2k_core::race::seal::open_block`, `menu::replay_viewer::load_stage`. See [Replay files](Replay-files#the-sealed-part).

## A time trial on a mod's stage ended the whole game at its finish

**What it is:** this is a bug of this program, not of the original. After a time trial the game keeps the player's top speed in the stage's record row (the time trial's holder). A mod's rally has no such row: its times and records are made from the mods in force and kept in `var/mods/records.toml`. The step that writes the stage's row did not know that and asked to write the mod's table, which is refused.

**In game:** a time trial on any stage of a mod's rally (the stage choice's rallies after the game's six) ran to the finish and then the program ended with the log's last line `StartEvent(TimeTrial, One) refused: a mod's rally table is made, not written`. The single rally was not affected.

**Seen:** in play (a time trial on a mod's track); reproduced headless on stages of four mods' rallies, and found since the mod rallies came in (the step had no guard from the start).

**Fix:** the step leaves a mod's rally alone, as the championship's record step already did. The time trial's times still go to the mod's records. Code: `menu::keep_stage_best`.

## A replay watched later showed the wrong rev counter dial

**What it is:** which dial picture the HUD's rev counter wears (the one reading to 8 or the one reading to 9) goes by the car's kind, and the race sets it when it starts, from the race's first two cars. The replay viewer read the replay's cars from its header but never set the dial from them, so it kept whatever the last race (or nothing, after a restart) had left.

**In game:** a replay watched straight after its stage showed its own car's dial (the race had just set it); watched after a restart of the game, or after another race, or from the replay menu, it showed the wrong one, for example a dial reading to 9 with other markings for a car whose own dial reads to 8.

**Seen:** in play (a Peugeot 206 replay), and the cause found by reading the code.

**Fix:** the viewer sets the rev counter's dial from the replay's own cars when it opens one, as a race of the same cars would. Nothing of the simulation or of the replay files is touched. Code: `race::race_shell::set_replay_needle_signs`, called by the replay viewer's stage loading.

## A replay showed the wheels of the tyres last chosen, not of its race

**What it is:** some cars have other wheel pictures on gravel and snow tyres. Which are loaded goes by the tyres the menus chose for the race; the replay viewer never set them from the replay, though every replay keeps each car's tyres.

**In game:** a replay watched straight after its race showed the right wheels; after a restart of the game, or after a race on other tyres, a car that had raced on gravel tyres stood on tarmac wheels, or the other way round.

**Seen:** in a film of a replay, and the cause found by reading the code.

**Fix:** the viewer takes every car's tyres from the replay's first second before the pictures are loaded. Old replays keep them too, so they show the right wheels as well; nothing of the simulation or of the files is touched. Code: `replay_v2::tyres_at_start` in `rc2k_core`, `race::open_viewed_replay` and the viewer's stage loading.

## Network race: the computer drivers' cars drifted apart once the host had finished

**What it is:** in a network race with computer drivers ("bots"), every machine drives its own copies of the bots, and the host's messages (their place and motion, every 32 steps) keep the copies together. The host's messages stopped when its own car finished, while the others still raced. This is a bug of the Rust version's own bot feature, not of the original.

**In game:** with the host finished and two or more other players still racing, each player's bots went on alone and drifted apart: the players saw the bots in different places and different results. With one other player there was nobody to disagree with.

**Fix:** the bots have one authority until every human has finished or left: the host's machine while its car races, then the machine of the lowest-numbered player not yet done. Every machine works out who that is from the same facts (cars out of the race, players who left, records that say "raced"), the new authority sends the bots' messages from its own copies (already corrected by the host's), and the others take them from it only if their own machine agrees it is the authority (a message from anyone else is dropped, the first with a line in the log; the previous authority is still heard for a second after a handover). The host goes on to its results and the lobby as before. Races without bots, single-player and arcade races and replays are unchanged. Code: `src/net/bot_authority.rs`, `rc2k_core/src/net/bots.rs` (`authority`).

## Accented letters in a player's name were lost online

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. A name was sent as text, but turned from and into the game's font as if every font had the same letters, and the name's cleaning dropped the bytes 0x80 to 0x9F, where the Polish font has some of its letters.
- **In game**: a Polish player's name lost letters in the lobby, or showed others in their place; `/kick` with such a name found nobody.
- **Seen or read**: told by a player, who sent a fix; read in `net::transport` and `strings::case::printable`.
- **Fix**: the name is turned into text and back by the installed language's own letters, and a letter the font lacks is written without its mark (`rc2k_core::strings::letters`, tested).

## Racing against a Clio closed a game that has no Clio

*Fixed*: 2026-12-29.

- **What**: the Renault Clio came with the game's update disc, and an edition without it (the Polish one) has none of the car's files. The menus there do not offer it, but a network race puts in whatever car the other player chose: its missing model had no shape to keep off the walls, and the race refused to go on.
- **In game**: the game closed as the race started; in the lobby the Clio's place was empty.
- **Seen or read**: seen, with a game of the Portuguese edition hosting for one of the Polish edition.
- **Fix**: where the Clio's files are missing, a car with its model has the Renault Megane's looks and sounds and keeps its own figures (`rc2k_core::race::car_def::without_clio`, tested), so it also covers replays, bots and mods' cars made from the Clio.

## A refused player was not told why

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. The host closed the connection as soon as its last message was written; what the other side had still sent made the system throw the message away before it was read.
- **In game**: a joiner with a wrong password, or one turned away from a full session, could be told only that the connection was lost.
- **Seen or read**: told by a player, who sent a fix; read in `net::dp_session`.
- **Fix**: the side that ends a connection waits up to two seconds for the other to close it (`dp_session::wire::tell_and_end`).

## Network race: a player who left while the race loaded kept everyone waiting

**What it is:** the waits for every player (the race's start, the host's call that starts it, the wait for every result) skip a player whose record is marked as left out, but in this version nothing marked one: a player who left after the race was set going and before it started (Escape while the stage loaded or while a mod's program built its course, or a lost connection) kept a row that never became "waiting".

**In game:** the host, and every other player with it, stayed on the loading screen for good, with no way on but to quit; the race never started.

**Seen:** in play, with a joiner pressing Escape while its machine built a mod's course.

**Fix:** a player the session drops during a network race is marked left out at once: no wait waits for it, the host does not call it, and if it left before the start its car is taken out when the race begins ("<NAME> LEFT THE RACE"), as for a player who leaves during the race. Code: `src/net/left.rs` (`player_destroyed`, `begin_race`), `src/net/player_sync.rs`.

## Network race messages with a car's place below zero were refused

**What it is:** a car's place goes over the network as whole numbers (1/65536 of a metre), and the check added to refuse values no car could hold read them as decimal numbers. A negative place, which is a place west or south of the stage's origin, then looked like an enormous or not-a-number decimal and the whole message was ignored. This is a bug of the Rust version's own check, not of the original.

**In game:** in a network race the other player's car stood still, or sat far off, whenever it was on that side of the stage's origin (most of some stages), and came right for a few seconds where its place was positive. The log told it once ("net: player N's message has values no car could hold"), then stayed silent.

**Fix:** a place is read as the whole number it is, and refused only past 30720 m from the origin (2048 m short of the edge of the world the course's cells address). Messages still refused are logged with the kind, the field, its value and the limit, the first five one by one, then the count every ten seconds.

## The ending scenes (a championship's or an arcade level's finish, the credits' demonstration) drew at 800 x 600

*Original*: these three scenes were drawn while the menus' 800 x 600 screen mode was still set; only a race changed to the race's mode.
*Fixed*: 2026-12-13.

- **What**: the finish routine (the scene after the last stage of a championship, and after an arcade level) and the
  credits' demonstration load a stage and run a race frame by frame, but never set the race's screen mode first.
- **In game**: the scene was drawn in a 800 x 600 frame and stretched to the window: blurred in a big window, and
  4:3 whatever the window's shape.
- **Seen**: in play, after finishing a championship (a wide window).
- **Fix**: `drive::finish_race` and `race::credits_race` set the race's screen mode before loading the stage, so the
  scenes are drawn at the window's size like a race; the menus' mode is put back as the scenes end.

---

## Faces a hand apart swapped places across a wide window (a fence through a banner, a broken shadow)

*Original*: the depth the game gives each vertex (its view depth over the farthest), interpolated across the screen by the renderers.
*Fixed*: 2026-12-13; with OpenGL 2026-12-30.

- **What**: the game gives each vertex its view depth, and a renderer interpolates it evenly across the screen, as
  Direct3D did. The depth of a flat face is not even across the screen (its reciprocal is), so on a face that spans a
  large part of the screen the interpolated depth is wrong between the corners: too far in the middle. Two faces a
  hand apart (a banner hung on a fence, the car's shadow on the ground) then swapped places depending on how each had
  been cut into triangles. Faces near the car's headlights are cut into four, so switching the headlights on or off
  changed which of the two won. At 4:3 the faces are small and it hardly showed; a wide window makes the faces
  cover far more of the screen.
- **In game**: in a wide window the fence rails near the screen's edge showed through (or hid behind) a banner, with
  diagonal cuts where they ended, and the car's shadow lost patches; all of it changed when the headlights were
  switched on or off.
- **Seen**: yes, on Bothwell (Wales) on the start line with the camera behind the car, in a 2560 x 700 window, GPU
  and software renderer alike.
- **Fix**: the renderers compare a depth made from the game's (`rc2k_core::draw_calls::depth::nearness`, the nearest
  depth over it) which is even across the screen, so every pixel's comparison is right whatever the triangles are.
  The float depth buffers of the GPU and the software renderer are cleared to 0 and compared the other way round,
  so far faces keep a fine resolution. Only drawing changes, replays are the same.
- **With OpenGL**: that renderer kept the game's own depth at first, so the faults stayed there: light patches
  with straight edges came and went in the car's shadow beside the door, and rails showed through a banner. It now
  compares the same depth. Its buffer holds floats where the driver can give depths from 0 to 1 (`GL_ARB_clip_control`
  or `GL_EXT_clip_control`), else even steps, which tell far faces apart less finely (`render::gles::depth`).

---

## The results pages' arrows paged past the rows (caption "4294967294-7", empty tables)

*Original*: the page arrows of the stage results, the rally results and the championship standings, overall and of a class (`menu::stage_rows::step_rows`).
*Fixed*: 2026-12-13.

- **What**: the arrows stepped the first row by ten against a row count that was not the page's own: the class pages used the number of drivers numbered in the class, the overall pages a fixed 90. With fewer than ten rows (a class of seven drivers) the "last window" worked out as the count less nine, below 1, and as an unsigned number it wrapped; with a single page the overall pages still moved on to rows that did not exist.
- **In game**: with one page of results the "<" arrow showed an empty table and a caption such as "4294967294-7"; the overall pages could be paged forward and back through empty tables though everything fitted on one page.
- **Seen**: yes (the first stage results of a championship, Portuguese, vanilla rally), in the original too.
- **Fix**: the arrows step against the rows the page itself holds (the count the page was opened with), and a table of one page keeps its first row, so the arrows do nothing there (`rc2k_core::menu::steps::rows`). Tables of more pages page as before.

## A car's shadow had holes where a long road face lay under the car

*Original*: the car's shadow (`race::car_shadow`, the near test of each course face).
*Fixed*: 2026-12-13.

- **What**: the shadow is cut to each course face in turn, but a face was taken in only when one of its corners was
  within 16 m of the car in both x and z; the corners were asked in turn and the first one more than 16 m off in x
  ruled the whole face out, whatever the others were. A face longer than 32 m (the ground and road faces of a
  stage's long straights) can lie right under the car with all its corners farther off than that.
- **In game**: part of the car's shadow was missing: a lighter patch with straight edges (a triangle of the face)
  cut out of the dark shadow, changing as the car moved so that the shadow seemed to flicker.
- **Seen**: yes, on a road of the Isle of Man stage, in the original too.
- **Fix**: a face takes the shadow when its corners' box meets the square of 16 m about the car
  (`rc2k_core::race::shadow::face_reaches`); only drawing changes, replays are the same.

---

## The replay viewer hid the hours of a long replay's times

*Original*: the replay viewer's panel (`menu::replay_viewer::panel`, the times at the bar's two ends).
*Fixed*: 2026-12-06.

- **What**: the panel's times were written as "HH:MM:SS.hh" from an hour on, a text longer than the room beside
  the bar; the hours drew under the bar's end marks. The original's replays last half an hour at most, so it never
  came up.
- **In game**: the total of a replay of 1:30:00 showed as "30:00.00", and a replay of the connected rally (about 96
  minutes) as its minutes alone. (The replay was also cut at 90 minutes by the own format's index then: see
  [Replay files](Replay-files#the-file).)
- **Seen**: yes, in the connected rally's replay (a total of "30:00.00").
- **Fix**: from an hour on the panel's times are "H:MM:SS", the hundredths left out, as the HUD's
  (`rc2k_core::strings::format::panel_time`); under an hour they are unchanged.

## The race clock started again after an hour

*Original*: the HUD's time panel (`hud::layout_0` .. `_2`, the digits' remainder by 0x57E40).
*Fixed*: 2026-12-06.

- **What**: the panel's six digits took the time's remainder by one hour (the code's comment said an hour and a half).
- **In game**: a time of an hour or more went back to 00:00.00. The game's stages never last an hour; a mod's
  rally that joins them does.
- **Seen**: yes, in the connected rally (59:59 followed by 00).
- **Fix**: from an hour on the panel shows H:MM:SS (`rc2k_core::hud::panels::lap_sprites`); under an hour it is
  unchanged. The longest it shows is 9:59:59.

## A stage with no race left the screen in the race's mode

*Original*: `race::single_rally_race` (0x4843EC, the early return at 0x4845F9).
*Fixed*: 2026-11-29.

- **What**: a championship stage first switches the screen to the race's mode and shows the
  loading picture. When the current player is no longer in the event (retired or left on an
  earlier stage), there is no race and the function returns there, without switching the
  screen back to the menus' mode as it does after a race.
- **In game**: the next results page loads its picture at the screen's size. In the original
  that was the race's size, a size the picture buffer held; with a race size above
  800 x 600 (a wide or high-resolution race) the picture no longer fits, and the game ended
  with "a decoded pixel past the picture buffer". It happens when the last player in a
  stage's turn is out of the event, or when a saved game resumes on such a stage.
- **Seen**: yes, loading an edited saved game at a race size of 5120 x 1412; then read in
  the code.
- **Fix**: on that path the screen goes back to the menus' mode before the function returns
  (`src/race/single_rally.rs`, `single_rally`).

## Damaged saved files were half read, or ended the game

*Original*: the saved game, replay and options readers; `var\hst.dat`'s reader; the menus'
writing of `var\ral.cfg`. *Fixed*: 2026-11-26.

- **What**: the readers of a saved game's slot, a replay's head and `var\ral.dat` took a file
  that read without an error as read whole, though the read had given fewer bytes than the file
  has: what the previous file had left in the shared buffer decided the rest. The best times'
  reader put each table in place as it read it, so a file cut inside the fourth table left three
  new tables and three old. A `var\ral.dat` without its end mark was applied, then ended the game
  ("ral.dat out of date"). The advanced page and the graphics page wrote `var\ral.cfg` in place,
  so a crash in the write left a cut file, and a `var\ral.cfg` cut inside a line ended the game
  at the next start.
- **In game**: never seen in normal play. A file cut by a full disk, a crash or a copy gone
  wrong showed a saved game or replay with another file's tail, options half taken, or a game that
  would not start again.
- **Seen**: read in the code, and tried with cut and garbled files.
- **Fix**: a file counts only when the read gave all of it (`kept::judge_slot`, `judge_pieces`
  in `rc2k_core`); the best times are put in place only when every table was read; a damaged
  file is not used, the game goes on (an empty slot, the defaults) and a notice names the file;
  `var\ral.cfg` is written to a name beside it and moved into place. A replay's index entry that
  points past the end of the file (or whose place and size would wrap when added) is refused
  instead of added unchecked. Files that are whole read exactly as before.

## Sounds stuck on after a stage ends (lost sound commands)

*Original*: `sound::queue::send_command_in` (0x409C45) and `audio::take_commands` (0x40A8A4).
*Fixed*: 2026-10-21.

- **What**: the game thread queues sound commands for the audio thread and counts them up;
  the audio thread takes them and counts down. Both change the one counter without an
  atomic instruction, so on a processor with more than one core an update can be lost.
  A lost count-up leaves a command uncounted: every later command is taken one late, and
  the last one before a quiet moment not at all. A lost count-down replays an old command.
- **In game**: at a stage's end the "stop every sound" command can go missing, so the
  car's looping engine sounds (or a stage's ambient loop) keep playing over the results
  and the menus, even while paused, until the next stop; now and then an old sound is
  played again. Machines of the game's day had one core and never showed it.
- **Seen**: yes, in play (fifteen stop commands sent, nine taken in one session).
- **Fix**: both sides change the counter atomically (`sound::queue`,
  `audio::take_commands`).

## The music can hang the sound

*Original*: `audio::music_command` (0x40C4DD). *Fixed*: 2026-10-20.

- **What**: two ways for the audio thread to loop for ever. When a tune starts but stops
  at its first block of data while a next tune is set, that next tune is played again and
  again (it is never cleared once used). And with the saved tune position past its last
  value (a damaged `ral.dat`) and no tune files 10 .. 15, the search for the next tune
  never ends.
- **In game**: the music stops and the sound effects stop answering (the audio thread
  no longer takes commands), until the game is closed.
- **Seen**: suspected in play (stuck sound and stopped music), not reproduced; found by
  reading the code.
- **Fix**: `rc2k_core::audio::streams`: after seven plays in a row that stop at once the
  music falls silent (logged); a tune position past the last starts again from the first.

## Changing the sound mode leaves the music playing

*Original*: `audio::set_mode` (0x40A426, sound command 5). *Fixed*: 2026-10-20.

- **What**: before closing and reopening the sound device for a new mode, the original
  asks to stop the music streams, but passes whatever a register happens to hold as the
  kind of stop; usually that is "feed the stream", not "stop it".
- **In game**: changing the sound options does not stop the music before the device it
  plays on is closed and reopened (a glitch or a cut at the change).
- **Seen**: no; found by reading the code.
- **Fix**: the Rust version always asks for a stop (`audio::set_mode`).

## Some cars' marks lose their depth bias

*Original*: `marks::init_marks` (0x4D12F7). *Fixed*: 2026-10-23.

- **What**: a stage's marks get a depth bias from a table indexed by the car's kind, but
  the table has 0x17 entries and the kinds go to 0x21; for the cars past it the original
  reads the variables after the table (the bias itself, a flag, the number 9), a bias of
  about 0.
- **In game**: with those cars, the marks' depth is off (marks drawn as if without their
  bias).
- **Seen**: the standalone refused this read at a stage's loading (2026-10-23); the effect
  in the original was not looked at.
- **Fix**: kinds past the table get 18240.0, the value of most kinds (`marks::init_marks`).

## Quitting leaves the music and the stream playing

*Original*: `audio::close_all` (0x409DD5, the audio thread's end). *Fixed*: 2026-10-23.

- **What**: when the audio thread closes the sound, it first asks the music and the
  sound stream to stop, but passes whatever a register happens to hold as the kind of
  stop; at that point it is always "feed the stream", so neither is stopped (their buffers
  and files are not released) before the sound device is closed under them.
- **In game**: at quitting, the music's and the stream's buffers and files are left to
  the device's release and the process's end.
- **Seen**: no; found by reading the code.
- **Fix**: the Rust version always asks for a stop (`audio::close_all`).

## Text lookup with a bad string id reads anywhere

*Original*: `strings::expand_entry` (0x401FE1). *Fixed*: 2026-10-20.

- **What**: the game's texts (menus, messages) live in one table of entries that may name
  other entries. The lookup checks neither that an id is inside the table's index, nor
  that an entry's data stays inside the table, nor how deep entries nest. A bad id reads
  whatever memory follows, and an entry naming itself recurses until the stack runs out.
- **In game**: nothing with the game's own text files, whose ids are all valid; a damaged
  or edited text file could show garbage text or crash the game.
- **Seen**: no; found by reading the code.
- **Fix**: `rc2k_core::strings::StringTable::expand` checks the id, the entry's bounds and
  the nesting depth; a bad entry is refused (nothing written) and logged.

## Logged floating-point numbers carry leftover digits

*Original*: `logfile::log_float` (0x4014D8). *Fixed*: 2026-10-22.

- **What**: to log a number with a given count of decimals, the original writes its text
  into a small scratch buffer and puts the end marker where that count of decimals would
  end. When the text is shorter (more decimals asked for than it has, or "infinity" /
  "nan"), the marker lands past it, so the logged line also takes whatever earlier numbers
  left in the buffer.
- **In game**: nothing on screen; some lines of the game's log (`var\logfile.txt`) show
  stray characters after a number.
- **Seen**: no; found by reading the code.
- **Fix**: the Rust logger (`logfile::numeric::log_number`) logs the text only up to what
  was written: the marker's place, but never past the text's end.

## Crash driving over mud (particle ring full)

*Original*: `effects::emit_wheel_grit_bursts` (0x4CD21A) and `effects::emit_bursts_kind_3` (0x4CD747).
*Fixed*: 2026-10-23.

- **What**: wheels on soft ground (mud, gravel) throw bursts of particles into a shared
  ring of 0x3FE entries. Each burst's loop keeps its counter and a pointer on the stack.
  When the ring fills in the middle of a burst, the code jumps to an exit that removes
  only the pointer, not the counter, before restoring the registers and returning. The
  registers come back shifted by one, and the return goes to whatever value one of them
  held: a jump into nowhere.
- **In game**: with heavy particle use (driving through mud), the game ends with a
  "Guru Meditation" access violation at a small address (seen: IP 0x0000D852).
- **Seen**: yes, with the original game (the reason a player's copy had the particles
  cut out) and with the converted game on 2026-10-23.
- **Fix**: the Rust version ends the bursts when the ring is full, keeping the caller's
  registers, as the intended exit does (`src/effects/emit_wheel_grit_bursts.rs`; the module was
  `marks` then). (For the hooked
  game, removed on 2026-10-23, the original's two exits were mended at start-up:
  `lea esp, [esp+4]` became `lea esp, [esp+8]` at 0x4CD741 and 0x4CDC6E.)

## Split-screen divider left in a replay

*Original*: `hud::overlay_pass` (0x45A893), `hud::draw_view_strips` (0x45B7B1),
`hud::draw_view_strip` (0x45B9AA tail).
*Fixed*: 2026-10-23.

- **What**: the race draws its views by `dword_63DB98` (1 or 2 views), the HUD by its
  split layout `dword_6238A4` (0 one player, 1 / 2 the two splits). A replay sets the
  views back to one (`drive::choose_shown_cars`), but outside a race it leaves the layout
  as the split-screen race had it, so the HUD still draws the two-player layout over the
  one view.
- **In game**: after a split-screen race, the replay shows the black divider across the
  middle (with the two players' HUD) until the HUD is hidden.
- **Seen**: yes, in this program (2026-10-23); the Rust code was the
  original's, read from the disassembly.
- **Fix**: the HUD takes its layout as 0 while one view is drawn
  (`hud::overlay_pass::shown_layout`), for the HUD, the view strips and their tail.

## Escape on the "leave?" question leaves the screen anyway

*Original*: the screen loops' Escape clearing (`cmp g_clearsEscapeFlag, 1` before
`mov dword_755A3C, 0` in each loop, e.g. `menu::leave_question_loop` 0x47FAC4),
`g_clearsEscapeFlag` (0x7558D8).
*Fixed*: 2026-10-24.

- **What**: Escape sets the Escape flag (`dword_755A3C`). A screen clears it when it
  leaves, but only if `g_clearsEscapeFlag` is 1. Only four screens set that switch (Start
  Rally, Options, Player 1 details, Information), and nothing ever clears it. Until one of
  them has been seen, the flag outlives the screen it was pressed on.
- **In game**: load a saved championship straight after starting the game, finish a
  stage, press Escape on the review menu, and Escape again on the "leave?" question to
  say no. The review menu takes the leftover flag as a new Escape, and the championship
  ends back at the main menu.
- **Seen**: yes, in this program (2026-10-24). The behaviour is
  read from the original's code: the converted screens do what it does.
- **Fix**: the Escape flags are cleared whenever a screen leaves, as the original does
  once any of the four screens has been seen (`menu::screen_loop::clear_escape`).

## A button held at the end of a race went on pressing in the results

**What it is:** this version's own fault, not the original's. A gamepad's button repeats in the menus while it is held, as a key does. The time it had been held was counted through the race's end and the menus' load, so a button still down when the first page after the race opened repeated there at once.

**In game:** with a gamepad, a button held a little too long on the quit question pressed on in the pages after the race: the results and the next stage's page were passed unseen, and a new race could start.

**Seen or read:** seen (a double press after leaving a race; repeated with the button held for 2.5 seconds, which ran on into a new race).

**Fix:** before the first page after a race takes any press, what was pressed for the screen before is dropped, and a button still held does nothing until it is let go and pressed anew (`system::pause::forget_presses`, `MenuPad::give_up_held`).

## The button that resumes a race also changed gear

**What it is:** when a stopped race goes on, the keys the car heard last are cleared, so every key still held counts as newly pressed. The original's question is answered by keys that do nothing in the car; a gamepad's "back", which answers it here, is also the gear down of the usual profile.

**In game:** the car changed down each time a race was resumed with a gamepad, or with a headset's controllers.

**Seen or read:** seen (resuming a race).

**Fix:** a gear, lights, names or camera key held as the race goes on, after the question or a pause, reaches the car only once it has been let go and pressed anew; the pedals, the steering, the handbrake and the reset act at once (`rc2k_core::drive::controls::HeldOver`). What is recorded in a replay is what the car heard.

## The intro plays over and over after a race left by the quit question

*Original*: `menu::play_films` (0x4161CD) calls the credits' race `race::credits_race`
(0x463666) without `race::clear_player_absences` (0x449D44), which its other caller
(`sub_443104`) calls first; `race::players_all_out` (0x445506) reads the first car
block's +0xB0.
*Fixed*: 2026-10-24.

- **What**: leaving a race through the quit question writes the answer into the cars'
  "out" field (+0xB0), and it stays until the next race's set-up. The film loop's
  demonstration (the credits' race between two showings of the intro) runs with one
  player, and the race loop ends a race as soon as every player is out: with the old
  answer still there, the demonstration ends at its first frame and the intro starts
  again.
- **In game**: quit a race (Escape, then yes), then choose View Intro on the main menu,
  or leave the main menu idle until the films start: the intro plays again and again,
  never the credits' race, until a key.
- **Seen**: yes, in this program (2026-10-24, twice); the cause read
  from the original's code (the converted functions do what it does).
- **Fix**: the film loop clears the players' "out" fields before the demonstration, as
  the original's other way into it does.

---

## No music in races with the Dolby mode, and the Dolby mode's quieter, harsher effects

*Original*: `audio::mix` (0x40BDC5), `audio::write_mix` (0x40C03A), `audio::mix_channels`
(0x40BECC).
*Fixed*: 2026-10-26.

- **What**: in the Dolby mode (sound mode bit 0x40000) the game mixes the effects itself
  and writes the result straight into DirectSound's primary buffer. A program that writes
  the primary buffer shuts out the secondary buffers, and the music is one. The game's
  mixer also leaves 12 dB of headroom: at full volume a sample is scaled by 0x1000 / 2^14,
  a quarter, while the other modes play the effects at full level. And it resamples
  each sound by taking the frame its position is in, with no blending between frames, so
  the 22050 Hz effects played at 44100 Hz, often pitch-shifted, gain false high tones.
- **In game**: with Dolby chosen in the advanced audio options, races have no music, and
  the effects are clearly quieter than in the other modes, with a harsh edge.
- **Seen**: yes, without the DLL (2026-10-13: no music); the level difference
  heard in the converted game (2026-10-26) and read from the code.
- **Fix**: the standalone's sound output (`platform::sound`) plays the primary buffer and
  the secondary buffers together, so the music is heard in the Dolby mode; the secondary
  buffers play at a quarter (`SECONDARY_GAIN`, -12 dB), the level of the game's own mixer,
  so every mode sounds alike and the music keeps the same balance with the effects. The
  game's mixer blends each frame with the next by the position's fraction, as DirectSound
  resamples (`rc2k_core::audio::mixer`). The harsh edge heard in the
  original game too (2026-10-26), and gone with the blending.

---

## A PNG picture's first row read against stray memory

*Original*: `gfx::decode_png` (0x4D3040).
*Fixed*: 2026-10-27.

- **What**: PNG rows are stored filtered: each row may be coded as its difference from
  the row above it. For the first row the standard says the row above is all zeros. The
  game instead reads the memory just before its picture buffer there: the bookkeeping of
  its memory allocator, and for wide pictures part of the page before.
- **In game**: a PNG whose first row is coded against the row above (filters Up,
  Average or Paeth) would show wrong colours in its first pixels, top left.
- **Seen**: no; read from the code. The game's PNG files may not use those filters on
  their first row.
- **Fix**: the first row is unfiltered against zeros, as the standard has it. The
  picture buffer is Rust's own memory since the conversion's memory phase, so the bytes
  before it are no longer there to read.

## Closing the window leaves the game running

*Original*: the window's procedure (0x41057A) and its message pump (0x410535).
*Fixed*: 2026-10-28.

- **What**: closing the window shuts the screens down and asks Windows to quit, but the
  game's message pump swallows that request without telling anything to stop.
- **In game**: closed during a film or a menu, the game goes on running with no window
  and takes no input; it has to be ended from the task manager.
- **Seen**: yes, in the conversion before the fix (the intro); read in the original's code.
- **Fix**: closing the window sets the game's quit switch, which the menus and races
  already obey; films now stop on it too, and if anything is still running 5 seconds
  later the program ends. The installer is left to finish its copy, so an install is
  never left half done.

## The "leave?" question loops once the game is quitting

*Original*: `menu::main_menu_loop` (0x474B43), `menu::leave_question_loop` (0x47FB9A).
*Fixed*: 2026-10-28.

- **What**: screens that ask before leaving treat the game's quit switch as a request to
  leave and put the question; the question's screen closes at once when the switch is
  set, with no answer, so the screen asks again, round and round.
- **In game**: once quitting, the menus never got out; with the window closed (the
  previous fix) the program waited for its 5-second safety net.
- **Seen**: yes, in the conversion (closing the window in the main menu).
- **Fix**: while the game is quitting, the question is not put and the answer is yes.

## Options lost when the game is closed by its window

*Original*: `system::main_loop` (0x415383).
*Fixed*: 2026-10-29.

- **What**: the game saves its options and best times on the way out of the main menu,
  but skips the save when its quit switch is set; in the original only a fatal error set
  it there.
- **In game**: since closing the window quits the game (the fix above), closing it lost
  every option (controls, names, screen and sound settings) and best time changed since
  the last save.
- **Seen**: yes, in the conversion (the options were not kept after closing the window).
- **Fix**: the save is made on that way out too.

## The frame rate never measured below some 28 frames a second

*Original*: `race::measure_frame_rate` (0x42009E).
*Fixed*: 2026-10-30.

- **What**: every 16 frames the game subtracts the low halves of the processor's cycle
  counter and tests the difference as a signed number, so a wait of 2^31 cycles or more
  counts as no time at all and the measure is dropped.
- **In game**: at 3.8 GHz, 16 frames take that long below some 28 frames a second: the
  frame rate stays at its last value (0 from the start) and its "fps" text is not drawn.
  Harmless on the processors of 2000, where 2^31 cycles took seconds.
- **Seen**: yes, in the conversion (0.0 in the debug UI at 18 frames a second).
- **Fix**: the whole 64-bit counter is kept and subtracted.

## The section best times drew a second, wrong sprite

- **What**: `screens::draw_section_best_times` (0x46762B) drew each row's car sprite, then put the sprite's number through the same "car to sprite" step again and drew that too, at the same place.
- **In game**: never, in the original: nothing reaches this screen. Opened from the debug UI, rows showed stray pieces of other sprites over their cars: red bars, a loading bar, badges.
- **Seen**: yes, in the conversion's debug UI.
- **Fix**: the second sprite is gone.

## The championship's welcome speech cannot be skipped

- **What**: `menu::championship_welcome` (0x47F314) waits in `system::wait_or_key` (0x407F69) and then polls the stream's state and the pending key, without pumping the window's messages.
- **In game**: choosing a car for a championship freezes the window for the length of the speech (about 25 seconds): a key does not skip it and closing the window does nothing until it ends.
- **Seen**: yes, in the conversion, and reported in the original.
- **Fix**: both waits pump the window's events, and the polling loop sleeps 10 ms a turn instead of spinning. A key now skips the speech and closing the window ends the wait (`system::wait_or_key`, `menu::flow_game`).

## Closing the window loses the session's records

- **What**: on the window's closing the game leaves without `saves::save_game_data` (0x411499), which runs only when the front end is left by its menu.
- **In game**: best times and options changed since the start were gone if the game was closed with the window instead of "exit to Windows".
- **Seen**: yes, in the conversion: a new best time was missing from `var\hst.dat` after a close.
- **Fix**: `standalone::leave_on_close` saves first. Only a game stuck for 5 seconds after the close ends without saving.

## A saved game chooses where a name is written

Read in the code, and tried with damaged files; not seen in normal play. A saved car holds the
address of its player's name, and loading took that address from the file. The next load copied
the name to it, so a damaged or hostile save could overwrite other data with 32 bytes. A
loaded car now keeps the game's own address, which is the same one a sound save holds.

## A full-length chat message writes past its buffer

Read in the code, not seen. A chat message that fills the 256-byte receive buffer had its end
marker written one byte past it, over the first byte of the message being sent. The last
character of such a message is now given up to the marker instead.

## A long chat message overruns the chat line

Read in the code, not seen. The lobby builds "name> text" in a 128-byte buffer without looking at
its length, while a received message can hold 255 bytes. Another player could overwrite the
network mode and the data after it. The line is now cut to the buffer's room.

## A long folder name in the install record overruns the game's paths

Read in the code, not seen. The game copies the install folder and language folder from the install
record without checking their length, so an over-long value overwrote the data after them.
The game now stops with a message naming the path.

## A damaged replay file picks a camera from outside its table

Seen by damaging a saved replay on purpose, under a memory checker. A byte in each replay frame
chooses the camera from a table of 47 entries, and the game does not check it, so a damaged file
read memory well past the table. The game now stops with a message naming the table.

## More than 256 flares in a frame overwrite other data

Read in the code, not seen. The game's six flare tables hold 256 entries each, but it counts up to
1024 flares in a frame, so each table ran over the next and the last ran past its end. Flares past
the tables' size are now left out.

## A network message can end or stall another player's race

Seen by sending damaged race messages on purpose. The game copies each message from another player
straight into that player's car, with no checks, so a gear of 8 read past the gear table (now the
game stopped instead), and values that are not numbers kept the car searching for a clear place on
every step, dropping the frame rate to almost nothing. A race message holding values no car could
have is now ignored, with one line in the log. That includes a car's checkpoint past the last a
course can have: the map of the other cars read it past the
checkpoint tables, which stopped the game of every other player. (A check of the car's place as a decimal number, added after, refused every place west or
south of the stage's origin: see "Network race messages with a car's place below zero were refused".)

## A modified player can send the lobby a car that does not exist

A player's data names its car and nationality as one byte each, and the
lobby drew the car's and the flag's picture straight from them: a car or flag past the tables ended
the game of every other player. Such a byte now becomes the first car or flag, with one line in the
log.

## Any player could pass for the host

The host's own messages (its calls to wait for everyone, its order for a
chat line, its race messages for the computer drivers) were taken from any player whose data said it
was the host, which a modified game can say as it likes. They are now taken only from the
session's real host.

## A chat line or a loading figure could show under the wrong player

A chat line waited for the lobby kept its author's place in the list, and a
loading figure was kept by place, so when a player left in between they showed against the next
player. Both are now kept by the player's identity, and a line whose author has left is dropped.
The list of players is also made aside and put in place at once, so a message that arrives while
the lobby lists the players is no longer dropped or misfiled.

## One long network message stops all network messages

Read in the code, then fixed with the rest of the network limits. The game can only take messages
of up to 256 bytes, and a longer one stayed first in the queue for good, so nothing behind it was
ever read. Our network layer now drops messages the game could not take.

## Some collision faces name an object that was never loaded

Seen in play: the game ended with "an object kind past the 0x4B0 material records" on stage 22. A
scan of every stage found the cause on stages 22, 34, 52, 61, 63, 64, 65, 66, 67 and 68: faces naming an
object slot that holds nothing. The original reads their material from the bytes before the table,
gets a contact kind of 0 or 255 and does nothing, so the faces have no effect in play. That read triggered
our check. The unloaded slot's value now reads the same bytes, and any other bad value still stops
the game.

## A network client's cockpit does not animate

Seen in play, on the machine that joined: the driver's arms did not move and the windscreen glare was
missing, while the host looked right. The same car in single player was also right. Many places in the
game use the first car's block when they mean the player's car, and on a joining machine the first car
is the host's. The cockpit effects, the mud and the sound listener now follow the local car. The original
has the same fixed addresses, but its network mode could not be run here to see it.

## Cars warp and jerk in network races

**What it is:** a position message snaps a remote car to the place received when it is too far from where the car is. The limit compared with is 10.0, but places are in 1/65536 of a metre, so the limit was 0.00015 m: after a car's first 1000 steps (ten seconds) every message, about three a second, snapped it instead of gliding it. A snap also left a glide under way running on a field that then held a place.

**In game:** the other player's car jerked, and now and then jumped tens of metres back along the road for a third of a second. Moved from outside the physics, the car's probe points crossed face edges; the contact rounds ran out and the car was reset to the line, on that machine only, until the next message.

**Seen or read:** seen with two copies racing (a logged jump of 42 m, none before step 1000) and read in the disassembly at 0x4647A8. The original's own network could not be run for comparison.

**Fix:** the limit is ten metres, and a snap ends any glide. Measured with two copies: largest gap from 13.5 m to 1.5 m, jumps over 3 m from 123 to 0.

## A network client's dashboard is blurred

**What it is:** the game loads car 0's second set of textures, the cockpit's, at full size and every other car's at half size. In a network race a client's own car is not car 0.

**In game:** a client's dashboard and other cockpit textures were visibly blurred compared with the host's.

**Seen or read:** seen in screenshots of two copies racing, and read in `scene::init_texture_levels` (0x424001).

**Fix:** the car this machine drives, and any car of the same model, get the full size; away from a network race that is car 0 and its like. Two cars of one model need both: the cockpit stayed blurred with only the own car at full size.

## "Remove all" leaves the game's folder behind

**What it is:** the uninstaller removes only the files and folders its install script lists, then the folder itself. Anything else in the folder (the program's own log, files the game or the player added, and on Windows the running program and its libraries) keeps the folder from being removed.

**In game:** after choosing to remove everything, the game's folder was still there with a few files in it.

**Seen or read:** seen with the standalone in a test installation (a file added to the folder stayed), and read in `install::uninstall` (0x4134DF).

**Fix:** with "remove all" chosen, whatever is left of the installation's folder is removed once the listed files are gone; on Windows, what the running program still holds goes right after it ends. Only a folder that holds the installation's record and is neither a drive's root nor the home folder is removed this way. "Keep saved data" is unchanged: the saved games and settings stay.

## The second player's car is not repaired between split-screen stages

**What it is:** before each stage of a two-player split-screen single rally, the game means to repair both cars: it puts 0 and then 1 in a register and calls the repair twice. The repair does not read that register; it repairs the current player's car, and the current player is 0 both times.

**In game:** in a split-screen single rally, player one's car started each stage as new, while player two's kept the damage of the stages before (worn tyres, a bent body, broken lights).

**Seen or read:** read in `menu::single_rally_split` (0x48260C .. 0x48261B) and `service::repair_car` (0x486F63, which reads `g_currentPlayer`); not seen in play.

**Fix:** the current player is set to each of the two in turn for its repair, then back to 0 for the race, as the original has it.

## Four tables read past their end

**What it is:** four lookups take an index without checking it against their table and read on into whatever the program has after it: a car's kind in the menus' car carousel (35 entries; the original allows numbers up to 0x400), a kind's own place in the carousel (73 entries; the original allows kinds up to 0x88), a stage's duration on the stage panel (37 entries, the index read from the stage's entry), and a driver's name in the standings and the default best times (180 entries).

**In game:** none seen. With the game's own data every index is in range; a damaged or edited data file would make the menus show a number taken from an unrelated variable.

**Seen or read:** read in `scene::set_up_carousel`, `scene::draw_carousel_entry` / `draw_highlighted_object`, `screens::stage_panel` and the drivers' table (`g_driverNames` 0x741E88); not seen.

**Fix:** an index past its table is refused (the program stops, naming the table) instead of reading the memory after it.

## The installer's folder walk reads past the path

**What it is:** the installer makes each folder it copies into from a path with no closing `\`. Its walk looks for the next `\` after each folder name, and for the last name it runs past the path's end into the buffers stored after it in memory. Its first cut there leaves the path whole, so the last folder is still made; every `\` it meets after that only goes into the same folder again, until one is followed by a NUL.

**In game:** none seen with the original: the bytes after the path happened to hold a `\` soon enough. In the conversion, where the path has a buffer of its own, the walk reached that buffer's end and the Windows installer stopped while copying.

**Seen or read:** read in the installer's folder making (0x413A97) and seen in the standalone's trace (2026-10-20); the stop seen under Wine (2026-11-07).

**Fix:** the walk treats the path's end as its closing `\`: the last folder is gone into or made there, and the walk ends without reading past the path. Later the walk itself went: the installer makes a folder and those above it with the system's own call (`install::folders::make_folder`), so no path is read by hand.

## A championship's settings stay after it

**What it is:** a championship, started or loaded, works on the players' own records: the car chosen, the gearing, the controller and its set-up, the names. Loading a saved championship puts the saved records over the players' whole, and nothing puts the players' own back when the championship is over or left.

**In game:** after playing a championship, a single rally or the arcade starts with the championship's car, gearing and controls; leaving the front end then writes them into `var\ral.dat`, so they stay for good. Settings changed on the player pages before loading a championship are lost the same way.

**Seen or read:** seen in the original (2026-10-24, settings changed in one run were back in the next after loading a save) and read in `saves::load_savegame` (0x46E6E1).

**Fix:** the four player records and names are set aside before a championship starts or is loaded and put back when it ends or is left, on every way out. Inside the championship its own settings are used and saved as before. (Which of the save's or the player's controls and gearing a loaded championship uses is still `usesavegamekeys` in `var\ral.cfg`.)

## Course faces drawn with the last face's depth setting

**What it is:** course faces of mode 4 without texture animation (see-through overlays) are meant to be drawn without writing to the depth buffer, with depth writing back on afterwards. Each side of a face does that with its own texture and mode. But the code that draws a whole course face wraps its sides in the same switch a second time, judged by the previous face's texture and mode, before the face's own are set. And the switch back on is the wrong way round: it turns depth writing on only when it was not turned off.

**In game:** after a mode-4 face, the next face can be drawn without writing depth, and depth writing can stay off for a face longer than meant, so a shape drawn later behind it can show through for a frame. Rare and at most a few pixels; not seen. In the conversion it showed up as the drawing on several threads (each starting part-way through a list, without the previous face's leftovers) differing from the drawing on one.

**Seen or read:** read in `race::draw_course_face` (0x45232A), `race::face_depth_test_off` (0x452358) and `race::face_depth_test_on` (0x45237A); found 2026-11-08 by the multi-threaded drawing's comparison with the single-threaded one (replay 01).

**Fix:** each face's sides are switched by their own texture and mode only (the outer, stale switch dropped), and depth writing goes back on after a side that turned it off.

## The course's sounds placed from the mirror's camera

**What it is:** after the views are drawn, the game finds the course's sound spots (running water, crowds and the like) around the camera and places each one against it. It does this once for the whole frame, after every view, with whatever camera was drawn last. When the rear-view mirror is on, that is the mirror's camera, which looks backwards; with two players it is the second player's view (or its mirror). The race's sounds are heard around the first car.

**In game:** with the mirror on, the course's sounds are placed as seen from behind the car: what is on the left is panned to the right, and the spots chosen are the ones round the mirror's view. Subtle; not reported.

**Seen or read:** read in `race::draw_race_scene` (0x45C605 called after the views) and measured with the conversion's frame census (2026-11-08: the spots read the view matrix and grid the mirror left).

**Fix:** the sound spots are found right after the first view is drawn, from its own camera and grid.

## The race's sounds steer the race's random numbers

**What it is:** the game has one random number generator. The sounds draw from it (which of two nearby sounds is heard, the stage's random noises and their delays, a rare engine sound) in the same stream as the race itself (the cars' handling on some surfaces, the mud, the replay cameras, the camera's shake). So how many numbers the sounds draw changes every number drawn after them.

**In game:** what the sounds do changes, in a way nobody could notice, what the race does next: the mud thrown, the replay's camera choices, and in a race the computer cars' handling on some surfaces. In the conversion it showed up when the sounds were changed on purpose (the fix above): replays drew different mud and cameras although the cars were the same.

**Seen or read:** read in `sound::thin_spot_voices`, `sound::stage_sounds`, `sound::repeat_spot_voices` and `drive::duel_sound_levels`; measured 2026-11-08 (the cars the same tick by tick, the random state different).

**Fix:** the sounds have a generator of their own, started from the same seed. Nothing the sounds do changes the race or the pictures any more. (The race's own random numbers therefore differ from the original's after the first sound draw: the same kind of numbers, but not the same sequence.)

## The pictures steer the race's random numbers

**What it is:** the same single random number generator also serves the drawing: the mud thrown onto the car's textures and the shimmer of some objects draw numbers from it every frame they are drawn. The race draws from it too, for the camera's shake and for the chance of a course face being marked when a car touches it. How many numbers the drawing takes depends on how many frames are drawn, so the race's numbers depend on the frame rate.

**In game:** on a faster or slower machine, or when a frame is slow, the camera shakes a little differently and different faces get marked. Nobody could tell, but it means the same drive is never the same twice.

**Seen or read:** read in `race::throw_mud_texel` (0x44A2A2), `race::splash_mud` (0x44A35F) and `scene::set_object_material` (0x45170E), against `physics::camera_frame` (0x44FF1B) and `physics::touch_face` (0x45E9E0); found 2026-11-08 by the conversion's frame census and a driven race replayed with a held clock.

**Fix:** the drawing has a generator of its own, started from the same seed. The race's numbers no longer depend on what is drawn or how fast.

## The race's sounds placed from the mirror's camera

**What it is:** the sounds the cars make (the engine, knocks and hits) are placed against the camera, turned by the view's matrix. The game uses whatever matrix the last view drawn left behind. With the rear-view mirror on, that is the mirror's, which looks backwards, while the listener faces forwards. With two players it is the second player's view (or its mirror).

**In game:** with the mirror on, the car's sounds are turned half round: what is to the left is placed to the right, and in front is placed behind. Subtle, since the player's own car is close to the listener; not reported.

**Seen or read:** read in `physics::place_car_sound` (0x45CC5C), `physics::car_sound_state` (0x45CACE) and the car's sound places (`physics::car_sounds`), which read `g_viewTurnMatrix` during the race's ticks; found 2026-11-08 by the conversion's frame census.

**Fix:** the first view's matrix is kept once that view is drawn, and the race's sounds are placed by it.

## An object with many faces writes over the object tables

**What it is:** before drawing an object the game lists the faces it will draw, 16 bytes each. The list has room for 1,024 faces, but the check before adding one allows 4,096. From the 1,025th face on, the entries are written over what follows the list in memory: the material's timing, the list of textures, and each object slot's first point and point count.

**In game:** only an object with more than 1,024 faces facing the camera at once would do it; none of the game's own objects came near it in the drives and replays measured. If one did, the objects drawn after it would take their points and textures from the wrong places until the stage was loaded again: broken or missing objects.

**Seen or read:** read in `scene::list_object_face` (0x4504CB), `scene::sort_listed_faces` (0x45098C) and `scene::draw_object_faces` (0x450A4B); found 2026-11-09 by the conversion's survey of the drawing's working state.

**Fix:** each object's drawing has its own list, with room for the 4,096 faces the check allows. Nothing past it is touched.

## Each view lit by what the view before it left

**What it is:** the game draws its views one after another (the main view, the rear-view mirror, the second player's). Three values the drawing of a view reads were left by the view drawn before it: the light added to the view's own car was that of the last car the previous view drew; the sky's extra light was that of the previous view's last object; and the cars' shine started from the previous view's last car's, not from the stage's.

**In game:** barely visible: only the snowflakes' tint, by at most one step in 255, in a few frames with the mirror on. Not reported.

**Seen or read:** read in `race::view_light` (0x455896), `race::draw_sky` (0x455540) and `race::draw_race_scene`, which sets the shine once a frame; found 2026-11-09 by the conversion's survey of what each view leaves to the next.

**Fix:** each view takes its own car's light colour, the sky's extra light is 0, and the shine starts from the stage's at each view. A view now depends only on its own inputs.

## The reverb can be chosen from a half-made sum

*No longer in the game: it has no reverb now.*

**What it is:** the game chooses its reverb (the EAX room) from how much of the course is close to the player's car: each nearby face adds a weight, summed again for every view drawn. The sum is made in place in a variable that the sound thread reads whenever it runs. If the sound thread runs while the sum is being made, it takes a partial value, as low as zero.

**In game:** at most a moment of the wrong reverb, then the right one again on the next turn. Not reported; probably not audible. The port's own reverb has since been taken out, so nothing reads the sum any more (see [Sound and music](Sound-and-music)).

**Seen or read:** read in the choice of the reverb (0x45C7EE) and the sound thread's voice update; found 2026-11-09 by the conversion's work on what each view hands on.

**Fix:** the weight is summed apart and handed to the sound whole, at the end of each view. (Later the weight was not worked out at all any more: nothing heard used it.)

## The mirror's backdrop drawn with whatever the last polygon left

**What it is:** before the rear-view mirror's scene, the game draws a dark rectangle behind it. It sets the rectangle's corners, texture place and colour, but not their depth and two other values: those are whatever the polygon drawn before it left in the same memory.

**In game:** nothing visible: fog is off for that rectangle, the leftover depths were close enough to the front to pass, and its colour is the same at every corner, so the other values cannot change a pixel. It would only have mattered had the polygon before left a depth behind what the main view drew there.

**Seen or read:** read in `race::draw_view_backdrop`; found 2026-11-10 when the mirror was first drawn on a thread of its own, where the leftovers were different ones.

**Fix:** the three values are set (to 0) with the rest, so the rectangle no longer depends on what was drawn before it.

## The rain's streaks given an absurd depth value

**What it is:** each raindrop is drawn as a thin four-cornered streak. The game sets its corners' perspective value (1/w) from a constant meant to be 256, but reads the constant's bytes as a whole number instead of as the decimal number they hold, so every streak gets 1,132,462,080.

**In game:** nothing on the original's Direct3D, nor in our PC builds: all four corners share the value and the depth buffer is off for the rain, so it cannot change a pixel. On the handheld's OpenGL ES the value made the streaks vanish entirely: the rain could be heard but not seen.

**Seen or read:** seen on the handheld (2026-11-10); traced to `effects::run_rain` (0x4C16F9), whose `fild` loads the float constant at 0x8C5F91 as an integer, where the windscreen drops and flakes load a true integer 256.

**Fix:** the constant is used as the decimal number it holds (256), as for the drops and flakes. The rain shows on the handheld; nothing changes on the PC.

## A car's lights chosen by the other player's camera

**What it is:** before drawing a view, the game decides which of the shown car's lights to draw from that view's camera (from inside the car some are not drawn). But it reads the camera values before the view has set them, so it takes whatever the view drawn before left there.

**In game:** with one player, after a camera change the car's lights follow the old camera for one frame. In split screen, the first player's view takes its car's lights from the second player's camera, drawn last in the frame before. Not reported.

**Seen or read:** read in `race::car_light_modes` (0x455B70) and `race::camera_view`; found 2026-11-10 when each view was given its own camera values.

**Fix:** the lights follow the shown car's own camera settings, read from the car itself.

## The reverb chosen by the mirror or the other player

*No longer in the game: it has no reverb now.*

**What it is:** the race's reverb (the EAX "room": open road, forest, tunnel...) is worked out while each view is drawn, from the course around that view's camera. Every view drawn sets it, so the rear-view mirror's, or in split screen the second player's view, replaced the first player's; the sound took whichever was set when it ran.

**In game:** with an EAX sound card of the time, the reverb could follow the mirror's view or the other player's surroundings instead of the player's own. The port had a reverb of its own for a time, which followed each player's own view; it has been taken out (see [Sound and music](Sound-and-music)).

**Seen or read:** read in the choice of the reverb (0x45C7EE) and the frame's views; found 2026-11-10 while drawing the views on several threads.

**Fix:** the reverb comes from the first player's main view only. (Later the weight was not worked out at all any more.)

## Tyre wear on snow, ice, water, dust and grass taken from the wrong surface

**What it is:** the tyres' life comes from a table of figures per tyre type and surface. Each surface has two figure columns, blended by how much of a "surface noise" the ground has there. The game picks the first column by the surface, but looks the second one up as if the first column's number were a surface. Tarmac, gravel, mud and rough ground come out right by chance; on snow, water, ice, thick snow and snow gravel the second figure is the one for dust and grass (half the tyre life), and on dust and grass it is the snow one (double).

**In game:** nothing. The blend comes from each stage's surface noise, and every stage of the game has its noise scale and floor at 0, so the second column always has no weight. It would only show on a stage made with surface noise.

**Seen or read:** read in `physics::damage_wear` (0x4AC7C9: `dword_75B8C4[column * 8]`); checked 2026-11-10 with a build that worked out both figures on six rallies' stages (the blend was 0 everywhere) and by reading every stage's LOCALDAT.

**Fix:** both columns are taken from the surface's own pair.

## The lamps a view starts from taken from whichever view was drawn last

**What it is:** while a view is drawn, the game gathers the lamps (car lights and lit objects) that light the scene. The view's light and the sky read the lamps left from before, which in the original were the previous view's, as the views were drawn one after another. With the views and mirrors drawn side by side in the port, the previous one was whichever had finished last, a matter of timing.

**In game:** nothing seen: the old lamps matter only for a frame's tint on stages with lit objects of one kind (0x3B), and the held races came out identical.

**Seen or read:** read, in `race::draw_view_scene` and `ViewScratch::begin`, 2026-11-12.

**Fix:** each view and mirror keeps its own lamps from frame to frame and starts from them, so the result no longer depends on the order the views finish.


## Divisions by zero in the effects that left NaNs ("not a number")

**What it is:** several pieces of the effects' code divide by a length, a height or a count without looking at whether it is 0, and on the x87 a 0 / 0 gives a NaN (an infinity times 0 too). The places found:
- `effects::view_motion` (0x4C4D40): the view's step since the last frame made length 1 even when the view has not moved (`scene::vector3::normalise` on a zero vector), its "facing" then a NaN; and that step divided by the frame's ticks when there are none (the stage's first frame).
- `effects::view_heading` (0x4C4CEC): the view's forward direction's level part made length 1 when there is none (its matrix not set yet on the stage's first frame), so `scene::vector3::angle_between_vectors_plain` compared NaNs sixteen times and the heading came out of that.
- `effects::span_edges` (0x4BE315): an edge pair of no height (two corners of a mask's triangle at the same height) given slopes over a height of 0.
- `effects::scale_corners` (0x4C6420): the slope of a corner record with both sides 0 (the stage's unused records).
- `effects::kind_values::set_kind_values`, for the first and the second set (0x4C7322, 0x4C7FA4): the slope of the needle / shadow angle's line above its split for the cars whose line has no length (`high` equal to `low`).
- `effects::measure_lines` (0x4D0EB4): a sum's share of a total of 0, whose NaN `fistp` stores as the integer 0x80000000.

**In game:** nothing. The facing, the heading and the per-tick step are read by nothing in the game (only the port's debug overlay shows them); the spans' slopes are kept and never read, and their rows are none; the corner and needle slopes would only be read on paths none of the test races or replays reached. The 0x80000000 a share of nothing leaves as its sum stays. The NaNs mattered for the port: their exact bits depend on the processor (an x87, an x86-64 and an ARM processor each make a different NaN), so they made the results platform-dependent in principle and kept a costly NaN rule in the x87 emulation under discussion.

**Seen or read:** found 2026-11-13 by counting the NaNs the x87 emulation met in held races (Langton, rain, snow) and the four replays: 3,800 to 14,000 a race, all from these places, at a stage's load and in a replay's first seconds (the camera still).

**Fix:** each degenerate case is handled before the division, keeping what the game did: a view that has not moved faces no way (facing 0) and a frame of no ticks keeps its step whole; a view with no level direction keeps its heading; a half of no height has slopes 0; a corner record of no size has slope 0; a line of no length is flat (slope 0); a share of nothing is 0x80000000 without the division. The same races and replays now meet no NaN, and their results are the same as before to the byte.

## A reflective face's shine scaled by the previous polygon's fog

**What it is:** an object's face with a reflection (the cars' paint and glass, shiny scenery) is drawn twice, the second time with the reflection map, whose strength is the face's shine times the stage's shine times the face's fog. The game took that fog from the first slot of the polygon work table before the face's own points were projected and fogged, so it read the fog the previous polygon drawn had left there.

**In game:** the reflection of the first reflective face of an object (the player's car's first one each frame) was a little stronger or weaker depending on what was drawn just before it: on Langton, the car's own light flares or the scenery behind it, whose fog bytes were 201 to 208 of 255. That is about one step of the reflection's 256 levels of alpha on a few of the car's polygons. The faces after the first one read the face drawn just before them on the same car, close to their own fog, so they were nearly right.

**Seen or read:** found 2026-11-13 while drawing the player's car on a thread of its own: the car drawn alone differed from the car drawn after the scenery in one alpha step of one reflection fan, and the cause was narrowed to the work table's entry 0 fog byte (`scene::draw_object_face`, 0x450BDA, reading it before `scene::fog_polygon`). Read in the port; the disassembly was not checked in this step.

**Fix:** the face's shine is scaled by its own fog, the fog `scene::fog_polygon` gives its first vertex once the face is projected (the same table and depth). Nothing else changes: held races keep every tick and sound turn; only the reflection pass's alpha on reflective faces differs.

## A gear outside the gearbox read past the HUD's sprite table

**What it is:** the HUD draws the gear from its sprite table at entry 0x41 plus the gear. The game did not check the gear, so a gear outside -1 to 7 read a rectangle from the fields after the table.

**In game:** never in ordinary play: the physics keeps the gear between reverse and seventh, and every gear change refuses one outside. Only a replay file damaged or edited by hand can carry such a gear; the game then drew a sprite from whatever bytes followed the table. Before this fix the port ended with "a HUD sprite's rectangle past the rectangle table".

**Seen or read:** read in the port (2026-11-12) while bounding the HUD's tables; not seen in the original.

**Fix:** the gear is clamped to -1 ..= 7 where its rectangle is chosen (`hud::layout_common::gear_rect`), and the game log says once a race which gear was read and which one is shown ("hud: gear 40 outside -1 ..= 7 (a damaged replay?), shown as 7"). Gears in range draw exactly as before.

## A loading-bar frame that could not be drawn ended the game

**What it is:** while a stage loads, the game draws a loading bar frame over the loading picture. When a frame could not be drawn (the window not the active one, its surfaces lost, or the frame's lock refused), the original called its surface restore routine and went on from there. The Rust version had not ported that routine and ended the program ("not ported") instead.

**In game:** switching away from the window or losing the display surfaces during a stage load would have ended the game instead of only pausing the bar.

**Seen or read:** read, not seen. The standalone keeps its window flag active and never marks the surfaces lost, so a headless run could not make the case happen; found 2026-11-14 reading `race::loading_bar_frame`.

**Fix:** the frame is skipped (nothing is drawn or presented that frame), the load goes on, and the next frame tries again (`race::loading_bar_frame`). The platform restores the window and its surfaces by itself.

## A race frame that could not be shown ended the game

**What it is:** as with the loading bar, when a race frame could not be drawn or shown (its lock refused, the present failed), the original called its surface restore routine. The Rust version had not ported that routine and ended the program ("not ported") instead.

**In game:** a display hiccup during a race would have ended the game.

**Seen or read:** read, not seen; the same case as the loading bar's, found 2026-11-14. A test switch in remote builds (`RC2K_LOSE_FRAMES=n`) now loses every n-th frame's lock, so the path can be run.

**Fix:** the frame is skipped and the next one tries again (`drive::race_frame`, `race::show_frame`). The race's results never depend on what was drawn: held races with frames lost match normal ones tick for tick.

## The first intro film's pictures late against its sound on the handheld

**What it is:** the film player timed its pictures by the wall clock, counted from before the first picture was shown, and never caught up when late. On the handheld the GPU renderer's start with the first picture took about a second while the sound was already playing.

**In game:** the first intro film (`MFLOGO.MPG`) ran up to a second behind its sound on the handheld; the second film was in step.

**Seen or read:** seen (reported on the handheld, measured: +1,020 .. +573 ms late).

**Fix:** the film's sound starts once the first picture is on the screen, and from then on the pictures follow the sound's played position (`film::Clock`). Both films stay within about 20 ms of their sound, with no frames skipped.

## The drive page with 25 drives lists an item that is not a drive

**What it is:** the drive page's largest menu holds 26 items: two fixed ones and 24 drives. The page counted every drive from `a` to `y`, so with 25 drives (letter `a` among them) it counted 27 items, one more than the menu holds, and read the 27th item from the bytes that follow the menu.

**In game:** a garbage item at the end of the drive list, with text that is not a drive. Not seen; found by reading the code (a PC with 25 installable drives is very unlikely).

**Fix:** the page lists at most 24 drives, the first 24 in letter order, so with 25 drives `y` is left out (`drives::kept`, `install::list_drives`).

## A scene object whose kind slot was never filled ended the game

**What it is:** a course's scene objects name an object slot, and the slot's kind is set only when that slot's file is loaded; every other slot holds -1 after the objects are reset. The original indexed its table of 1200 object-material records with that -1 and read the record before the first, which is the last bytes of the texture-info table in front of it (the game's own tables are laid out one after the other). The Rust version refused a kind past the 1200 records and ended the program.

**In game:** the game ended in the middle of a long stage (Ulster Rally stage 2, the last rally's stage 2, arcade level 2: every object with an unloaded slot reached it). Found by the championship and arcade runs; a single stage started directly did not reach it.

**Seen or read:** seen (headless championship and arcade runs); the original reads the same bytes and carries on.

**Fix:** a kind of -1 reads the record before the first (`scene::polygon::material_run_byte`) in the object's matrix, its contact material, its contact sound and the lit faces' animation, as the original does, so nothing ends the game.

## A computer named "andrew" could not set the best tyre-change time

**What it is:** at start the original asked for the computer's name, and on a machine whose name begins with "andrew" (in any case) the tyre change's gauge ignored a press made in the top band of the gauge: it ran on until the band was left. A developer's machine was kept off the record that way.

**In game:** on such a computer the fastest tyre changes could not be made, so the tyre-change record could not be beaten with a near-perfect press.

**Seen or read:** read.

**Fix:** the name is no longer looked at; a press ends the gauge on every machine (`rc2k_core::race::tyre_change::turn`).

## The first logo film played only on 16-bit screens

**What it is:** at start-up the original played `allogo.avi` only when the screen had 16 bits a pixel; on a 32-bit screen it went straight to the second logo.

**In game:** with the menus at 32 bits (every saved set of options of today) the first logo was never seen.

**Seen or read:** read (and seen: the film never played in 32-bit runs).

**Fix:** the screen always has 32 bits a pixel now, and the first logo always plays before the second (`rc2k_core::menu::films::play_films`); `nofmv` still skips every film.

## A sound that could not be started would have slowed the audio thread to one turn a second

**What it is:** the original watched for sound buffers that Windows had taken away for another program: a failed call set a flag, and while the flag was set the audio thread waited a second each turn before it tried to restore every buffer. Buffers are never taken away here, but the flag was also set by any failure to start the primary buffer, and then nothing cleared it unless the restore ran with the window active.

**In game:** after such a failure every audio turn would take a second instead of 20 ms: sounds late by up to a second, and every wait for the audio thread (a stage's start, a race's end) a second or more.

**Seen or read:** read, not seen (the platform's play call fails only for a buffer that is not there).

**Fix:** the lost-buffer flag and its restore are gone (`audio::restore` removed). A play that fails is written to `rc2k.log` and that sound stays silent.

## The menus took the last race's mipmapping

**What it is:** the number of texture levels the menus' scene was made with came from a race setting that only a race's start wrote, from the mipmapping option. The menus never set it themselves.

**In game:** the menus' textures had one level when the game started and three after any race (until the credits ran, which put it back to one), so the menus could look slightly different after racing.

**Seen or read:** read.

**Fix:** the menus' set-up puts the setting back to one level each time (`scene::set_up_front_end_scene`); races still take the option as before.

## A key blinks on for ever after Escape on the "redefine keys" pages

*Original*: `menu::redefine_key` (0x47D472).
*Fixed*: 2026-11-17.

- **What**: choosing a key to redefine marks its place; a new key clears the mark, but Escape ended the redefining without clearing it.
- **In game**: after pressing Escape instead of a key, the chosen key's slot kept blinking, on every player's page, until some key was stored somewhere.
- **Seen or read**: seen, 2026-10-14.
- **Fix**: Escape clears the mark too (`src/menu/redefine_keys.rs`).

---

## Typing a replay's name changed the saved games' list

*Original*: `menu::edit_replay_name` (0x46F4E7).
*Fixed*: 2026-11-17.

- **What**: the replay name editor's clear key, backspace and its "name too wide" cut acted on the highlighted name of the saved games' list while the typed length they changed was the replay's.
- **In game**: clearing or deleting a letter of a replay's name left the name as it was on screen and cut or blanked the name of the saved game in the same slot.
- **Seen or read**: read in the code.
- **Fix**: all three act on the replay's own name (`src/menu/edit_replay_name.rs`, `backspace_name`).

---

## Race messages lost their bytes when they arrived out of order

*Original*: `net::store_received` (0x419677).
*Fixed*: 2026-11-17.

- **What**: a race message from another player is filed in sequence order. One arriving after a newer one moved the newer records up and was then filed with length 0 and none of its bytes. With the inbox full (0x40 messages), the new message was written one record past the end, over the neighbouring fields (the oldest and newest sequence bytes, the time, the copy handed to the race).
- **In game**: in a network race a late message was applied as an empty one (a lost update of the other car); a long stall of the race step could corrupt the inbox's bookkeeping.
- **Seen or read**: read in the code, and found by testing the Rust port against it.
- **Fix**: a message keeps its bytes wherever it is filed; into a full inbox the oldest record goes and the new one is filed in order (`rc2k_core::net::inbox::store`, unit-tested).

---

## The best times file left open, and a short write passed

*Original*: `saves::load_best_times` (0x4AB155), `saves::save_best_times` (0x4AB236).
*Fixed*: 2026-11-17.

- **What**: a `hst.dat` whose head was wrong was not closed after reading; the writes of the best times were never looked at.
- **In game**: nothing visible. A file left open could keep the next save from opening it on some systems; a full disk lost the best times with no word.
- **Seen or read**: read in the code.
- **Fix**: the file is closed on every path; a write that falls short is logged in `rc2k.log` (`src/saves/load_best_times.rs`, `save_best_times.rs`).

---

## A saved game or set-up that could not be written kept its name in the list

*Original*: `menu::edit_savegame_name`, `service::edit_setup_name` (the writers' result was not looked at).
*Fixed*: 2026-11-17.

- **What**: the name typed is put into the slot list before the file is written, and nothing took it out again when the write failed (for example because the `savedata` folders did not exist, which the original never made).
- **In game**: the list showed a saved game or set-up that was not there.
- **Seen or read**: seen, 2026-10-10.
- **Fix**: the standalone makes the `savedata` folders at start (it already did), and a slot whose file was not written gets the name from before and a line in `rc2k.log`.

---

## The windscreen Pong's bat never moved

*Original*: `effects::move_pong_bat` (0x4B82B0).
*Fixed*: 2026-11-17.

- **What**: the hidden Pong game over the race (cheat "blarby garby", seen from the in-car views) has code that moves the bat up and down by keys, but two jumps right after the bat's place is kept skip all of it.
- **In game**: a ball and a bat are drawn and the ball bounces, but the bat stays where it is: the game cannot be played.
- **Seen or read**: seen in the standalone and read in the disassembly.
- **Fix**: the bat follows player 1's steering (left up, right down; keys, pad or wheel as the race reads them), 32 units a frame within the original's walls (`rc2k_core::effects::pong::Court::move_bat`).

---

## A lobby kept showing after its session was gone

*Original*: `net::lobby_loop`.
*Fixed*: 2026-11-17.

- **What**: when the host's session ended while a joined machine sat in the lobby, the lobby's loop never looked at the link again.
- **In game**: the joiner stayed in a lobby that no longer worked (a frozen list of players) instead of going back to the join screen.
- **Seen or read**: seen in a two-copy trial (a joiner put out by the host's `/kick`, which takes the same path as a host that leaves).
- **Fix**: the lobby ends when the network link has been closed (`net::lobby_loop`); the joiner is back at the join screen.

---

## Filled rectangles drawn nothing on a 32-bit screen

*Original*: `gfx::fill_rect` (0x406869).
*Fixed*: 2026-11-17.

- **What**: the function that fills a rectangle with one colour skipped the fill for a 32-bit surface (its depth test jumped past it), and on an 8-bit one it filled with the byte and then ran on into a second fill of dwords that started below the rectangle and wrote four times its width.
- **In game**: with the screen at 32 bits (every saved set of options of today) the back of a message box was never filled, the installer's copying page never cleared the percentage before writing the next (the numbers piled up until the bar's glyphs covered them), and the tyre change's texts were written over the last ones without the area being cleared first.
- **Seen or read**: seen in the standalone's installer at 32 bits (the percentage), read in the disassembly for the rest.
- **Fix**: the rectangle is filled, clipped, at every depth the game's surfaces have (8, 16 and 32 bits), with the palette's colour (the byte itself on 8 bits) (`rc2k_core::gfx::raster::fill`, `gfx::rect::fill_rect`). The message box's back, the installer's percentage area and the tyre change's panel are cleared as they were meant to be.

---

## The drivers were never shuffled at a championship's start

*Original*: `menu::shuffle_drivers` (0x470AB9).
*Fixed*: 2026-11-17.

- **What**: at the start of an event the four driver tables are meant to be shuffled: two entries chosen at random swap places, once for each driver of the class. The original worked out the two entries' offsets but never added them to the tables' bases, so every swap exchanged the first entry with itself.
- **In game**: the computer drivers' order in the championship was the same at every event; the random numbers were still drawn, so the rest of the event's random numbers were not affected.
- **Seen or read**: read in the disassembly, not seen.
- **Fix**: the two chosen entries swap places as meant (`menu::shuffle_drivers`), with the same two random draws per swap as before: the random state after the shuffle is unchanged, but the order of the computer drivers in a championship now differs from event to event.
## A replay's camera taken over by the recorded change-view key

*Original*: `drive::read_car_controls`.
*Fixed*: 2026-11-17.

- **What**: while a replay played, the change-view presses the driver made while racing were read back from the file and changed the camera again.
- **In game**: a camera chosen in the replay viewer (for example the roadside camera) cut to the bumper, cockpit and chase views at the moments the driver had pressed the key, then came back.
- **Seen or read**: seen (a replay recorded with view changes, played with a roadside camera).
- **Fix**: while a replay plays, the recorded change-view bit is ignored (the lights' bit still acts); the camera stays as the viewer set it.

## A network replay's car could not be changed

*Original*: `menu::replay_viewer::mark_items`, `menu::replay_viewer::action`, `drive::choose_shown_cars`.
*Fixed*: 2026-11-17.

- **What**: the replay viewer's view item (which car is shown) was greyed for every one-player replay, and a network race's replay is one (the header's players is 1, with a car for each machine). The replay always opened on the first car. A network game still open (the lobby) also made the viewer show the lobby machine's own car whatever the view said.
- **In game**: in a replay of a network race the second car could not be watched, whichever player had saved it.
- **Seen or read**: seen (a replay saved after a two-player network race).
- **Fix**: the item works for a replay with two cars or more and goes round the four views (first car, second car, both, both the other way); a network race's recording opens on the saving machine's own car; the viewer's view wins over the open link.

## The tyre change's title cut at both ends

*Original*: `race::draw_tyre_change`.
*Fixed*: 2026-11-17.

- **What**: the tyre change screen's title is drawn into a strip of its texture 256 pixels wide, centred in a box of 248. The Portuguese title ("MUDANÇA DE PNEUS") is about 276 pixels wide, so its centred drawing began and ended outside the strip.
- **In game**: the first and last letters of the title were half drawn, cut straight at the strip's edges, at every screen size.
- **Seen or read**: seen (the roadside tyre change on a stage after a puncture, in Portuguese).
- **Fix**: the title has a texture of its own (texture 0x3F0, 256 by 256, pixel kind 3), drawn with the font's own letter spacing. A title that does not fit one 256 strip (box of 248) is drawn across two strips of that texture, its left half in the first row and its right half in the second, and shown as two quads side by side centred where the single strip was; a title that fits is one strip as before. The old strip's title row is left empty. The prompt ("PRIMA BOTÃO PARA PARAR" with the button's picture, when the player has one) has strips of its own in the same texture, two for each half of the screen, drawn the same way with the font's own letter spacing and shown centred where the prompt was; the letters are no longer drawn up to 3 pixels closer to make it fit.

## The second car of a network race's replay made no sound

*Original*: `race::set_up_race_sound_objects` (`race::viewer_load_stage`).
*Fixed*: 2026-11-17.

- **What**: a network race's replay is a one-player one by its header (with a car for each machine), so the replay viewer set up the sound of one car only.
- **In game**: with the replay's second car shown (the viewer's view item), the engine and the other car sounds were silent; the first car had them.
- **Seen or read**: seen (a replay saved after a two-player network race); read in the sound set-up.
- **Fix**: a replay whose header names two cars or more but one player gets the sound objects of a two-player race for its first two cars (the second car's kind from the header), as a two-player replay has.

## The players' results page: a cut time, extra rows and a stray sprite

*Original*: `screens::draw_players_results_points`, `screens::draw_players_results`, `screens::draw_players_standings`.
*Fixed*: 2026-11-17.

- **What**: the results page with points drew the third row's time 50 pixels further left than the others (under the car's picture); it drew four rows for two players (the last two from whatever the order table held), and tested its first row's "no time" differently from the rest. The page without points drew an extra picture over the third row's car, taken from a variable another screen had left. The players' standings page also drew four rows for two players.
- **In game**: in a three-player single rally the third row's time started under the car and was cut ("37.49" instead of "01:37.49"); with two players the page showed two more rows of someone else's data; the third row's car had another sprite on it.
- **Seen or read**: the cut time was seen (a three-player single rally); the rest was read in the code.
- **Fix**: every row's time is at the same place, one row is drawn per player (one to four) on both pages and the standings, and the extra picture is gone. The first row's "no time" test keeps its signed comparison, which matches the others for every time the game makes.

## A time trial's top speed drawn over the best time's car

*Original*: `screens::best_scores::draw_record_times`.
*Fixed*: 2026-11-17.

- **What**: the time trial's copy of the two record rows put the top speed's car picture at the first row's height instead of the second's.
- **In game**: the best time's row showed two car pictures on top of each other and the top speed's row none.
- **Seen or read**: read in the code.
- **Fix**: the car picture goes on the top speed's row, as on the stage panels.

## The fastest line missing from a record page with fewer than ten times

*Original*: `screens::draw_record_times`, `screens::draw_stage_results`.
*Fixed*: 2026-11-17.

- **What**: a best-times list that ended before ten rows jumped past the page's last line. In the stage results page the same jump left the stack astray (the original crashed there; the Rust version ended the game with a refusal).
- **In game**: the "fastest" line at the bottom of a record page was left out when the list was short; a time trial's stage results page for such a list ended the game.
- **Seen or read**: read in the code.
- **Fix**: the rows the list has are drawn and the fastest line is always drawn.

## A spaced-out empty menu text drew what the line buffer held

*Original*: `screens::draw_menu_items`.
*Fixed*: 2026-11-17.

- **What**: a menu item with spaced letters and an empty text drew its terminator and went on through the line buffer, past the empty text, up to the next zero byte.
- **In game**: an empty spaced item could show stray characters of an earlier line (none of the shipped menus has one).
- **Seen or read**: read in the code.
- **Fix**: an empty text draws nothing.

## The overall rally results judged a player's row by the stage time

*Original*: the drawing of the overall rally results.
*Fixed*: 2026-11-17.

- **What**: a player's row on the overall rally results was marked "retired or not finished" by the stage's time where every other row, and the class page, use the rally's.
- **In game**: a player who had no time in the last stage but a rally total (or the other way round) was shown with the wrong text in place of the total.
- **Seen or read**: read in the code.
- **Fix**: every row is judged by the rally time.

## A class with only the fourth player in it had no results page

*Original*: `menu::class_rally_results_pass`, `menu::class_stage_results_pass`, `menu::class_championship_pass`.
*Fixed*: 2026-11-17.

- **What**: the passes that show a results page for each class in which a player took part looked for players 1 to 3 only.
- **In game**: with four players, a class holding only the fourth player's car was skipped in the class results.
- **Seen or read**: read in the code.
- **Fix**: players 1 to 4 count.

## The network lobby's total drawn at the wrong height

*Original*: `net::lobby_frame`.
*Fixed*: 2026-11-17.

- **What**: for a player with no race time the total was drawn at the height the "no time" text left (its row plus the font's offset), not at the row's.
- **In game**: the totals of players still to finish sat a few pixels lower than the others'.
- **Seen or read**: read in the code.
- **Fix**: every total is at its row's height.

## Escape on the sessions list said the session failed

*Original*: `net::start_link`.
*Fixed*: 2026-11-17.

- **What**: leaving the list of sessions with Escape was handled as a failure to join.
- **In game**: the message "session failed" came up after backing out of the list.
- **Seen or read**: read in the code.
- **Fix**: Escape goes back to the menu without a message.

## The upper player's needle sign followed the lower player's

*Original*: `hud::layout_2`.
*Fixed*: 2026-11-17.

- **What**: in the two-player HUD with the players one above the other, both players' needle signs were chosen from the second player's start value (the one-row layout uses the first for the first).
- **In game**: the upper player's needle sign could be the lower player's.
- **Seen or read**: read in the code.
- **Fix**: each player's sign follows that player's own value.

## Right-aligned buttons drawn as two

*Original*: `screens::draw_button`.
*Fixed*: 2026-11-17.

- **What**: a right-aligned plain button wider than two pieces continued as a left-to-right button from its second piece, ending with a second right end; with a width that is a multiple of 32 it also drew a second, centred button.
- **In game**: wide right-aligned buttons had a second end piece and an extra button drawn over or beside them.
- **Seen or read**: read in the code.
- **Fix**: the pieces run right to left to the left end, as the highlighted button's do.

## The menus' tune not restarted after a saved replay

*Original*: `race::viewer_load_stage`, `menu::replay_item_c`.
*Fixed*: 2026-11-17.

- **What**: the replay viewer sets up the race sounds, which stops the music, and nothing started the menus' tune again when a saved replay chosen from the menus was left.
- **In game**: the menus stayed silent after watching a saved replay.
- **Seen or read**: heard (the original, 2026-10-21).
- **Fix**: the menus' tune starts when the viewer returns to the menus.

## A replay that filled its index ended the game

*Original*: `race::write_replay_block` and `race::close_replay`.

- **What**: a replay's index has room for 1800 blocks of 100 frames. When the last one is written the replay is closed, and closing pads the block in progress out to 100 frames; but the block just written still counted as 100 frames in progress, so the padding filled a block past the index's last and wrote its place beyond the index.
- **In game**: only on a stage that lasts about an hour of race time (a car stuck and never retired): the original wrote past the index; the conversion refused it and the game ended with an error.
- **Seen or read**: seen 2026-11-18 in a long test run (a computer-driven car stuck for 180,000 ticks).
- **Fix**: the written block is counted as done before the replay is closed, so the replay ends at its 1800 blocks and the race goes on (`race::replay`).

## A large figure counted as "300 or more" in the value notice

*Original*: `physics::value_notice`. *Fixed*: 2026-11-18.

- **What**: the notice that fires when a car's turn count reaches 300 compared the figure by the sign of `figure - 300`, so the figures 0x80000000 to 0x8000012B (negative as a signed number) counted as at or past 300.
- **In game**: nothing seen; a count never gets that far.
- **Seen or read**: read in the code.
- **Fix**: the figure is compared as a signed number against 300 (`Notice::value_notice`), so a negative figure is below it.

## The camera's pitch jumped when already past its target

*Original*: `physics::ease_pitch_up` and `physics::ease_pitch_down`. *Fixed*: 2026-11-18.

- **What**: the camera's pitch eases half the way to its limit each step; the half was taken as an unsigned number, so a pitch already past its limit gave a step of about 2^31 instead of a small step back.
- **In game**: nothing seen; the ground-avoiding camera never starts a step past its limit.
- **Seen or read**: read in the code.
- **Fix**: the halving is signed (`easing::ease_up`, `easing::ease_down`), so a value past its target eases back.

## A physics setting of 0x80000000 went to the top of its range

*Original*: `physics::apply_patches`. *Fixed*: 2026-11-18.

- **What**: each `patch` setting is held to its range by the sign of the difference with the range's ends only, so the most negative number (0x80000000) passed the lower test and was held to the top of the range instead of the bottom.
- **In game**: only with a `ral.cfg` value of -2147483648 for a patch setting; nothing else reaches it.
- **Seen or read**: read in the code.
- **Fix**: the settings are compared as signed numbers (`patches::apply_patches`).

## The replay's far cameras read unrelated numbers for what they hide

*Original*: `race::face_hidden` (the views' hide table). *Fixed*: 2026-11-18.

- **What**: a camera view has an entry in a table saying whether faces that the ground under the car marks (such as the top of a hedge or a tunnel's roof) are hidden. The table had 34 entries, but the replay viewer's cameras go up to view 0x33, so views 0x22 to 0x33 read the variables after the table (a one, zeros, a float, the number 0x180), and whether faces were hidden for them depended on those.
- **In game**: a handful of edge pixels (a hedge's top fringe, in replay 1 at the views 0x23 to 0x28 and 0x2C) differ; the replay viewer's camera that follows behind the car (views 0x27 and 0x28) showed the marked faces where the same camera at the other views hid them.
- **Seen or read**: seen in the replay viewer by forcing each view and comparing with the entry at 0 and 1 (the differences are a few pixels at most); the table's overrun was read in the code.
- **Fix**: the table has an entry for each of the 52 views: the cameras behind the car (0x23 to 0x29, 0x32, 0x33) like the views 4 to 6 behind the car (hide), the fixed cameras (0x2A to 0x31) like the fixed views 7 to 10 (show), and 0x22, a copy of the views 0x1A to 0x21, as they are (`race::view_vars_store`).

## The music volume's "up" key in a race set a stale number plus four

*Original*: `race::race_keys`. *Fixed*: 2026-11-19.

- **What**: during a race the key that raises the music volume (the second view's volume-up key) took its starting volume from the menu's saved music level instead of the music's current volume, so the volume jumped to that level plus four. The key that lowers it used the current volume.
- **In game**: after the music's volume had been changed in the race, raising it set it to the saved level plus four, not to the current volume plus four.
- **Seen or read**: read in the code, not seen in play.
- **Fix**: both keys step from the music's current volume, held to 0 .. 0x40 as before.

## Enter did nothing on a player's name now and then

*Original*: `menu::handle_keys`, `menu::begin_player_name`. *Fixed*: 2026-11-19.

- **What**: pressing Enter on a player's name item starts typing the name, unless a flag set by Enter says to skip it. The flag was made from a byte of the milliseconds since the screen was set up, so it was set when that byte was 4: Enter pressed 1.024 to 1.28 seconds after the page appeared, and again in the same window of every 65.536 seconds, did nothing.
- **In game**: Enter on a name item occasionally seemed ignored; pressing it again worked.
- **Seen or read**: read in the code, not seen in play.
- **Fix**: the flag is gone; Enter always starts the name entry.

## The course grid's edge and the last course record

*Original*: `race::course_grid`, `race::gather_visible_faces`. *Fixed*: 2026-11-19.

- **What**: the road drawn around the view is found through a 32 x 32 grid of course records. With the largest view reach the grid's span reached one cell past its edge: a record in the far column was stored at the first cell of the next row and one in the far row past the end of the grid. Separately, the last course record's faces were gathered once more after the grid's, so when the grid held it, its faces were drawn twice.
- **In game**: the picture could show a record's faces at the wrong place at the grid's edge with the largest reach (the usual reach never gets there), and the last record's faces drawn twice (the same pixels again, so nothing to see, a little time lost). The reference replay pictures are the same before and after.
- **Seen or read**: read in the code, not seen in play.
- **Fix**: a record outside the 32 columns or rows is left out of the grid, and the last record is gathered only when the grid did not hold it (`grid_cell`, `visible_records`).

## The overall rally results held a large field to the wrong number

*Original*: `menu::show_overall_rally_results`. *Fixed*: 2026-11-19.

- **What**: the page's figure (how many entries it counts) is held to 0xAB, but a figure above that was replaced by 0x51, the limit of another page, so a very large field showed fewer entries than the page can hold.
- **In game**: with a field of more than 171 entries the page counted 81.
- **Seen or read**: read in the code, not seen in play.
- **Fix**: a figure above 0xAB is held to 0xAB, like the pages beside it (`results_pages::held_figure`).

## Lobby chat lines of narrow letters could fill the chat's buffer

*Original*: `net::add_chat_line`. *Fixed*: 2026-11-20.

- **What**: the lobby chat keeps eight lines in 768 bytes, but a line of narrow characters can be 127 bytes long and still fit the screen's width, so six such lines are more than the buffer holds. The scrolling then wrote past the buffer's end and the game stopped on that error.
- **In game**: another player in the lobby could end every machine's game by sending lines of narrow characters (a modified client; the stock one types at most 64 characters).
- **Seen or read**: read in the code, not seen in play.
- **Fix**: when the lines do not all fit, the oldest lines are emptied until they do (`rc2k_core::net::chat::scrolled`); the chat still has eight lines.

## A saved replay showed other places at the checkpoints than the race

*Original*: `physics::fill_rival_table`, `physics::rank_split_time`, `physics::compare_split_times`. *Fixed*: 2026-11-21.

- **What**: at each checkpoint a car's time is placed against a table of rivals: in a championship, the 90 drivers of the player's class (the standings summary; otherwise a default table of 12 seconds and one more per rival); in a time trial, the league table's ten drivers and their times at each split. A replay kept neither table, so a replay opened later placed the same times against whatever the game held then: the default table, or an empty league.
- **In game**: a car that passed a checkpoint 1st showed something like 46th there in the replay, with other rivals' names before and after it (a time trial's replay showed no place at all). Watched just after the race it was right, since the race's tables were still loaded.
- **Seen or read**: seen in play; the original's code places the same way.
- **Fix**: a replay of the own format keeps both tables in its extension, the 90 rivals (name, car, time) as a `RIVL` section and the league table as `LEAG` (`rc2k_core::race::replay_v2::Extension::{rivals, league}`), and plays back against them. A replay written before has neither and plays as before.

## The replay viewer's two-player pictures were the other way round

*Original*: the replay viewer's car item and its table of pictures by layout. *Fixed*: 2026-11-23.

- **What**: the viewer's car item shows a picture of the layout. Of a two-player replay's two layouts, the one that splits the screen side by side showed the picture of the box split across (1 above 2), and the one that splits it one above the other the picture split upright (1 left of 2).
- **In game**: choosing the two cars together, the item's picture showed the players the other way round from the screen.
- **Seen or read**: seen in play (a two-player replay, both layouts), and read in the table.
- **Fix**: the picture follows the split (`rc2k_core::race::car_item::car_picture`), as the pictures of the further players' pairs and groups do.

## A replay viewer's still frame ignored the layout until first played

*Original*: `menu::replay_viewer`, `drive::choose_shown_cars`. *Fixed*: 2026-11-24.

- **What**: the cars shown and the views follow the replay's layout only in the replay mode "playing", which the viewer set only when its play began. Opened from the menus (or after a race) the mode was still the race's (recording, or none), and the still frame, which steps and draws the replay's cars to the place shown, was laid out as that race: the players' own views (one), whatever the layout said. The stepping (moving the place shown before the first play) also acted on the players' recorded change-view presses, which a playing replay ignores.
- **In game**: until the replay was first played, the viewer showed the first car alone whatever the car item chose (the second car, the two cars together, and here the further players, the pairs and the groups in each of their arrangements); a replay played once in the session, or launched with `--replay`, showed the choice at once.
- **Seen or read**: seen in play (a replay opened from the menus at the game's start and after a race, the car item gone round while paused); the original's own viewer read in the converted code, which kept its order (not run in the original).
- **Fix**: the viewer puts the replay mode to playing once the replay is opened and its stage loaded (`rc2k_core::drive::replay_frames::VIEWER_MODE`), so its still frames are stepped and laid out as its play; the layout's rule is `replay_frames::draws_replay`.

## The replay viewer ignored the graphics options

*Original*: `race::viewer_load_stage`, `race::copy_settings_in`. *Fixed*: 2026-11-25.

- **What**: a race takes the graphics options (lens flare, reflections, car shadows, the cars' see-through windows, the headlights option "all cars") into the race's own variables when it is set up; the replay viewer loads its stage without that step, so it drew with whatever those variables held: their first values (no see-through windows, the players' lamps alone) when no race had been run since the game started, else the last race's, with reflections forced on by the menus' 3D.
- **In game**: the same replay looked different opened at the game's start and after a race: with the headlights option "all cars" and see-through windows for all cars, at the start the cars were dark and flat (no other car's lamps on them, no windows) and the road dimmer; after a race they were lit and detailed.
- **Seen or read**: seen in play (a night replay opened at the start and after a race); read in the original's order, kept by the converted code.
- **Fix**: the viewer sets the race's graphics options from the player's options when it loads the replay's stage (`RaceVars::set_graphics_options`, the same as a race's set-up), so a replay looks the same however it was opened.

## A stage with no pace notes could not be loaded

*Original*: `race::init_pace_notes`. *Fixed*: 2026-12-08.

- **What**: the pace notes start at the first checkpoint whose face is of kind 2, and read the tables an earlier stage left when a stage has no note. The original's stages all have the face and a note; a stage of a mod may have neither, so the walk ran past the checkpoints and read faces that are not in the course.
- **In game**: loading a stage made with a road line or New stage ended the game with "a pace note face outside the course memory" (some roads and looks happened to load).
- **Seen or read**: seen on a short stage of a mod with three looks; read in the walk.
- **Fix**: a course with no kind-2 face, or with only the start and no note, has no pace notes (`rc2k_core::race::pace_notes::Notes::init`); the stages of the game are as before.

## A long course's co-driver called wrong after its 1024th note

*Original*: `race::init_pace_notes` (its tables). *Fixed*: 2026-12-18.

- **What**: the pace notes' tables hold 1024 notes and 0x4000 bytes of calls, one table after the other, and the load writes on past a table's end with no check. None of the original's stages comes near (397 notes at most), but a connected rally joins six stages into one course: Kielder forwards has 1476 notes, backwards 1611, Scotland backwards 1049. Past the 1024th note each note's start was written over an early note's end, its end over an early note's end code, and so on, so the load went through without a word and the tables were wrong.
- **In game**: in those connected rallies the groups of the first few hundred notes were called at the wrong checkpoints (the starts of the notes after the 1024th, far down the course, where two groups at one checkpoint are called as one), and the notes after the 1024th were given distances and "into" from the groups' checkpoints written over their gaps.
- **Seen or read**: read in the walk, then measured over every connected rally's joined course (`race::pace_notes_check`).
- **Fix**: the tables have room for 4096 notes and 0x10000 bytes of calls (`rc2k_core::race::pace_notes::ROOM`), more than any course can hold at the game's own density of notes (a course of the most checkpoints there is room for would have about 2460); a course with more notes or calls than that is refused with the reason, never written past the room. Every stage of the game loads the same notes, groups and calls as before.

## A network race's debug log told a finished player silent

*Fixed*: 2026-12-14.

- **What**: the log's "no message from player N for ... s" warning went on, every second, for a player whose own race was done and who therefore sends no more race messages (the race totals' longest silence, which counts gaps between messages, said otherwise).
- **In game**: nothing; the log and the debug window's Network tab only.
- **Seen or read**: seen in a joiner's log after the host finished (73 s of warnings).
- **Fix**: a player whose record says its race is done is no longer watched for silence (`rc2k_core::net::health::Health::set_finished`).

## Other players were hidden under the own marker on a network race's progress bar

*Fixed*: 2026-12-14.

- **What**: the markers of the other players on the stage bar took the car each view shows, which in a network race is the own car, so they were drawn under the own marker.
- **In game**: only the own arrow showed on the progress bar.
- **Seen or read**: seen in a race with a friend; read in `race::frame_draw::panel`.
- **Fix**: marker `n` is car `n`'s distance in a network race.


## A far lamp flashed the whole scene bright for a few frames

*Fixed*: 2026-12-15.

- **What**: a lamp's light on the view is ((0x200000 - its distance) x its strength) >> 17, held to 0 .. 255. The product was kept in 32 bits, so for a lamp far off (about 2.5 km, in the draw distance) with a strength of 13 or more it wrapped to a large positive number and the lamp lit the whole view white. A lamp's strength falls over a few steps, so the flash lasted one to three frames each time such a lamp came into the view.
- **In game**: on Tholt-Y-Will the stage flashed between its normal dark shade and a lighter one for a frame or two, at irregular times; a paused frame always showed the lighter one.
- **Seen or read**: seen in a network race and in the replay's video export; measured in the frames (the lamp's light of 0xFFFFFF with a distance of 0xA047301 and a strength of 13), and read in the lamp light of the lit places.
- **Fix**: the product is no longer cut to 32 bits, so a far lamp gives no light (`rc2k_core::race::lights::lamp_grey`).

## One computer driver's stuck check sent every other bot reversing in a network race

*Fixed*: 2026-12-15.

- **What**: every computer driver shares the first entry of the driver's per-car arrays (the game's own slip): the steps since its last stuck check, the place that check saw, and the count of reversing steps. The check falls on whichever car the shared step count lands on. While six cars are driven the check lands on a different car each time and finds none stuck; once some bots have finished (standing at the line) or rolled over (not driven), a driven count that divides 200 (four, five, two, one) lands it on the same car each time, a car standing at the finish, which is "stuck": the shared reverse count was set, and every bot still racing went into reverse gear and brake for a quarter of the time, into walls and off the road.
- **In game**: in a network race with bots, once the host or some bots had finished or rolled, the bots still racing drove backwards into walls or stood still (seen on two stages).
- **Seen or read**: seen in a race with a friend; read in `drive::drive_computer_car` and measured in the client's replay (the bots' last checkpoints and tilts), the cause worked out from the code.
- **Fix**: in a network race each bot's stuck check and reversing are kept in its own slot (`rc2k_core::drive::computer_driver::recovery_turn`, tested: with a slot each a car that drives on is never sent reversing). Single-player and replays are unchanged: a network replay records the bots' states and does not drive them.

## A streamed sound played what follows its data in the file

*Fixed*: 2026-12-29.

- **What**: a streamed sound (one played from its file as it goes, as the menus' speech is) is read from where the WAV file's `data` chunk starts to the end of the file, not to the end of the chunk. Whatever chunks follow the data (a `LIST` of tags, a cue list) were played as sound.
- **In game**: not known with the game's own files. A mod's WAV file saved by a sound editor that writes its tags after the data ended with a click or a short burst of noise.
- **Seen or read**: read in the stream's start and its refill (`audio::stream`); not seen in the game.
- **Fix**: the stream takes the `data` chunk's own length from the file's header and reads no further (`rc2k_core::audio::samples::stream_data_length`, `AudioStream::take`, both tested). Raw data with no header is still read to the file's end.

## Polish letters could not be typed and were lost on this version's own pages

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. Every text was taken as Windows-1252, but the Polish release's fonts have the Polish letters at places of their own (0x80 to 0x9A). A typed letter Windows-1252 has not was dropped, and a game text passed through a page of this version, or handed to a mod's program, had its Polish letters turned into other signs, which came back as `?` or not at all.
- **In game**: names, saved games and chat could not hold Polish letters, though the original took them; a mod's HUD that showed a player's name or the car's notices left the letters out, or was refused for a character the fonts have not.
- **Seen or read**: seen by typing "Łukasz Żółć" as a player's name in the Polish version; the rest read in the code and seen in the game's pages.
- **Fix**: the letters are those of the installed language's fonts (`rc2k_core::strings::letters`), for whatever is typed, shown, kept in the options file or handed to a mod; paths stay Windows-1252. The on-screen keyboard's accents page has the Polish letters, and names an older version saved are read as they were meant.

## A save code's question showed a slot with a game saved with mods as empty

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. Before a save code is taken in, a question shows what the code holds beside what is here. The saved games here were read from the slots' files of the original's format alone; a game saved with mods that change play has only its own-format file (`svgameNN.rc2s`), so its slot was shown as holding nothing, and taking the code in then wrote the code's game into the slot and removed that file.
- **In game**: a player with a modded game in a slot who took in a code with a game for the same slot lost the modded game without having been shown its name.
- **Seen or read**: read in the save code's gathering and its writing (`save_code::gather`, `save_code::apply`); not seen in the game.
- **Fix**: the question's "now" column lists every slot's game, the own-format ones by their names too (`rc2k_core::saves::code::with_own_games`, tested). What a code carries is unchanged.

## Auto-saved games with mods that change play kept one game and showed none

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. A game saved with mods that change play has only its own-format file (`autoN.rc2s`). The auto files' list read the original format's files alone, so every file read as empty: the next save always took the first, and the page had no name to show.
- **In game**: one auto-saved game instead of ten, on a row with no name.
- **Seen or read**: read in `saves::auto_save` and the saved game's writer; not seen in the game.
- **Fix**: the list takes each file's head by the slot reader's rule, the own-format file's unless the original's is from a later minute (`rc2k_core::saves::own_savegame::head_to_take`, tested).

## A save code part with a letter outside ASCII in its head ended the game

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. A part's head is twelve characters cut by bytes into its numbers; a head holding a letter of more than one byte was cut inside that letter, which ends the program.
- **In game**: nothing with codes the game makes; a crafted code shown to the camera or pasted ended the game.
- **Seen or read**: read in `rc2k_core::saves::code::parts`.
- **Fix**: a head that is not plain ASCII is no part (tested).

## A joiner could mark itself the host and set the race for everybody

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. Who sets the race was read from a mark in each player's own record, which every computer writes for itself. A welcome from the host that gave the joiner the host's own number was also taken.
- **In game**: only with a program changed to do it.
- **Seen or read**: read in `net::list_players`, `net::set_up_race`, `net::bots` and `net::dp_session::peer`.
- **Fix**: the mark is taken off the record of any player who is not on the host's machine as the session knows it (`rc2k_core::net::record::Record::as_guest`, tested), and a welcome with a number below 2 is refused.

## A joiner waiting for the race's start stayed on the loading screen when the host left

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. The wait for the start looked for a key, a called-off race and the start, never whether the session was still there.
- **In game**: a still loading screen after the host has gone.
- **Seen or read**: read in `net::lets_rally` beside the lobby's loop, which has the check.
- **Fix**: the wait ends when the session is gone, as when the player gives up.

## Installing into the folder the game is installed from emptied every file

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. The folder to install into was never compared with the folder installed from; each file was then made anew as its own copy, which empties it before it is read.
- **In game**: the player's copy of the game's files destroyed.
- **Seen or read**: read in `install::install_files` and `install::installer::copy_file`.
- **Fix**: such a folder is refused as a folder that cannot be used, and a file is never copied onto itself, by whatever path it is named (`installer::same_place`, tested).

## A names file with many long driver names ended the game as it started

*Fixed*: 2026-12-29.

- **What**: the original's block for the drivers' other names holds 4,152 bytes, and 180 names of 30 letters need 5,580. The original wrote past the block; this version refused the file and ended.
- **In game**: the game not starting with such a names file.
- **Seen or read**: read in `settings::read_driver_names` and the names' block (`strings::owner`).
- **Fix**: the block has room for every driver's name at its full length (a test holds the sum).

## A race stopped or moved by the debug window counted

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. A race the computer drove or in which the car was teleported was kept out of the records; one that was frozen (Ctrl+F12), in which the Kstar tab's "Go" put the car at a kept place, or in which the Network tab held the messages back, was not. The arcade gave its points, time bonus and extra for any of them.
- **In game**: a stage stopped before each bend to look ahead could take the best time.
- **Seen or read**: read in `debug::overlay`, `debug::kstar`, `debug::network` and `menu::arcade_steps`.
- **Fix**: each of them marks this machine's cars (`drive::pilot::note_tool`; which cars in `rc2k_core::drive::computer_at_wheel::own_cars`, tested), as the teleport does, and an arcade stage of a marked race scores nothing (`rc2k_core::menu::standings::ArcadeScore`, tested). The player is told once, when the menus are back.
- **Programs of mods**: they are told the time the car drove, and with it that the race does not count (`counts` in `rc2k_program::results`), as of a race the computer drove.

## A mod's new version started all its records again

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. The records of a mod's rally were kept under one hash of all the mod's files that decide times, and replaced when it changed.
- **In game**: an update that corrected one stage, or added one, emptied the best times of every rally of the mod.
- **Seen or read**: read in `rc2k_core::mods::rally_records` and `saves::mod_records`.
- **Fix**: each stage's records have a key of the files and rules that reach that stage (`rc2k_core::mods::record_keys`, tested). Records under a key no stage has now are kept in the file (`[[rally.old]]`) when a player has a time in them, and found again by their key. The same goes for other values of the mod's settings and for other mods in force. A file of an older version is read by the old hash.

## Installing into a folder with other files let the removal delete them

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. The installer took any folder, and the removal of everything deletes the installation's folder whole, with what was in it before.
- **In game**: a folder of the player's own files gone after an uninstall.
- **Seen or read**: read in `install::install_files` and `install::uninstall`.
- **Fix**: before a byte is written the folder is looked at (`rc2k_core::install::destination`, tested), and one that holds anything but what the game's own installer or removal left there is refused on the folder page. The installer marks its folder at the start of the copy, so that a copy that was cancelled, failed or was cut off can be begun again. The mark was written into the folder installed from when that had a `var`, which then no longer opened the installer; it is no longer put there.
- **Not changed**: a game installed earlier into a folder with other files. Move those files out before removing everything.

## A big picture was drawn in other colours than the game's own size

*Fixed*: 2026-12-29.

- **What**: this version's own mistake. A race's textures (the stage's and the cars') are graded as a race loads them: made brighter or duller, and more or less colourful, by two settings of the stage. The game's copy of a big picture was graded, the big picture itself was not.
- **In game**: with big pictures on, the stage and the cars darker and stronger in colour than with them off: an orange of 255, 136, 27 drawn as 255, 118, 36.
- **Seen or read**: seen on one car exported with its pictures at 256 x 256 and at 512 x 512.
- **Fix**: a big picture remembers the grading its texture is read with and is graded as it is decoded (`rc2k_core::gfx::pixels::Grade`, tested against the game's copy).

## A replay opened by its path was saved with another race's seconds

*Fixed*: 2026-12-30.

- **What**: this version's own mistake. Saving a viewed replay reads its blocks from the last race's file (`var/tmprpl`), where a slot's replay is copied when it is opened. A replay file named on the command line is opened where it lies and was never copied there.
- **In game**: a replay opened with `--replay <file>` and saved into a slot, or made into a video from the viewer, held the last race's seconds under its own stage and cars, or could not be saved.
- **Seen or read**: read in `race::save_viewed_replay`.
- **Fix**: the viewer keeps which file it opened (`ReplayViewBlock::viewed_file`), and saving reads that one.

## A car choice with a single car showed no car

*Fixed*: 2026-12-31.

- **What**: the carousel draws a lone entry at the place its caller gives, and the caller gave the number of texture slots in use, a number that has nothing to do with places. The entry stood far to the right of the screen.
- **In game**: only the car's name and the background. None of the game's own events offers one car (the page in an event shows a single car twice, to have a ring).
- **Seen or read**: seen on a category with one car.
- **Fix**: a lone entry stands in front, where the front car of any carousel does (`rc2k_core::scene::carousel::drawn`), and left and right do not turn it (`rc2k_core::menu::navigation::turn`).
