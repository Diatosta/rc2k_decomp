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

- **A replay needs only the mods its race used**: a new replay keeps the mods whose files or settings decided its race (its stage, rally, course builder, cars, and mods every race reads; a setting only where a file of the race binds it), so changing, switching off or removing a mod it did not use no longer stops it. An older replay passes over an installed mod that decides nothing its race used. A mod the race used that is missing or has other files is asked about ("Watch it anyway?") instead of refusing, unless the race's stage or car is gone from it; a race on a built course plays a kept build of that very course when one is there, whatever changed in its builder since ([Mods in play](Mods-in-play#replays-and-saved-games)).
- **A damaged part comes off at the same moment in the race and in its replay**: a part of the body broken off by its dents came off at the first step after a frame was drawn, so the frame rate decided when; it now comes off by the race's steps alone, and a replay plays it off where the race did ([Fixed bugs](Fixed-bugs#a-damaged-part-broke-off-when-a-frame-was-drawn-not-by-the-steps)).
- **A replay needs only the mods its race used**: a new replay keeps the mods whose files or settings decided its race (its stage, rally, course builder, cars, and mods every race reads), so changing, switching off or removing a mod it did not use no longer stops it. An older replay passes over an installed mod that decides nothing its race used, and asks before it is watched without a mod that is not installed ([Mods in play](Mods-in-play#replays-and-saved-games)).
- **A mod whose stage was changed after it was timed stays on**: a stage's times made for splits its course no longer has (and pace notes its road no longer takes) are left out, with a notice naming the mod, where the whole mod used to be refused; the stage editor's save leaves such times out itself and says "time the stage again" ([Mod stages](Mod-stages#the-computer-drivers-times-times), [Stage details](Stage-editor-stages#stage-details)).
- **A save that is cut never costs the file that was there**: saved games, car set-ups, the best times and the options are written under a name beside the file and then put in its place, so a crash, a power cut or a full disk while saving leaves the old file whole (before, the file was emptied first and then written).
- **One file that cannot be saved no longer costs the others**: when the options, the best times or a mod's records cannot be written (a read-only folder, a full disk), the game says which file with a notice and still saves the rest; before, the options file failing at exit ended the program with the best times unsaved.
- **A best time is kept from the moment it is shown**: the best times and scores are written after their page at the end of a stage; before, they were written only when the game was left (and at an arcade level's end), so a crash or a power cut cost every record of the session.
- **Network races on a course a mod's program builds**: a host can choose a rally such as the connected rally for a network game; every machine builds the course itself while the loading screen shows each player's progress, and the race starts only when every machine built the same course, else it is called off with the reason and everyone is back in the lobby. Before, every machine raced the rally's first ordinary stage without a word ([Network play](Network-play#a-course-a-mods-program-builds)).
- **A player who leaves while a network race loads is not waited for**: the race starts without them and their car is taken out at the start. Before, everyone stayed on the loading screen for good ([Fixed bugs](Fixed-bugs)).
- **What the editor saved over a zipped mod counts as that mod's file**: it is in the mod's fingerprint and sent with it in a network game, so a host races what it sees offline and a joiner with another saved copy takes the host's mod for the session, its own files untouched ([Mods in play](Mods-in-play)).
- **Joining a Steam game with the host's mods works**: the mods now go over Steam at the pace of the line, where a transfer of more than half a megabyte used to end the connection at once ("the connection to the host was lost"); when a Steam connection does end, the notice and both logs say Steam's reason. Steam started after the game is now found when the network pages open again, and the list of connections says why Steam is missing ([Network play](Network-play#playing-through-steam)).
- **A change of look along a course goes one way**: where a course made of sections (a mod's stage, a connected rally) changes from one stage's look to the next, the fog, and with it the sky, went from light to dark and back several times (four times between the connected Jim Clark rally's fourth and fifth stages); it now goes once from the one look to the other, each sky seen as in its own look and the two cross-faded. The change starts half way along a connected rally's stage (it started at three quarters). It is drawn only: races and replays play as before ([Course sections](Course-sections)).
- **A busy computer no longer stops a mod's HUD or editor mode**: the time limits of a mod program's calls count the processor time the game's thread gives the call, not the clock, so a machine busy with other programs (a build, a download) or a short stall of the whole game no longer makes a HUD piece's call "take too long", restarts the program or slows its HUD; a program that itself runs too long is stopped as before. In the browser, which gives no thread's processor time, the clock is still the measure ([Interface programs](Program-interface#calls-allowances-and-what-stops-a-program)).
- **A race with a teleport keeps its replay, and it plays exactly**: the debug window's teleport (and the computer driver's jump past a place it stalls at twice) now waits for the car's last step before the replay's next second, at most a second, and the replay keeps where the car was put, so the viewer puts it there on the same step; such a race's auto replay is saved like any other. Replays saved before play as they did ([The debug window](The-debug-window#teleport-the-car-put-on-the-line)).
- **A mod's stages keep their record holders**: beating a stage's top speed in the arcade (on a mod's level), in the time trial or in a program's run of a mod's rally makes you its record holder, kept in `var/mods/records.toml` with the rally's times and shown on the stage page, the arcade's and time trial's pages and the info menu's Best times, after a restart and after the mod is switched off and on again (a rally whose race files changed starts again from made-up holders): [Mods in play](Mods-in-play#records).
- **A replay shows "get ready" only at its start, and only with the messages on**: a replay played from the middle no longer starts with the race's "get ready" over it, and a view whose HUD (or its message display) is switched off in the viewer shows no message at all, at the start either. A race is unchanged ([Fixed bugs](Fixed-bugs)).
- **No needle from a face to the car**: the back of a two-sided triangle seen from behind no longer draws a thin face from it to the car ([Fixed bugs](Fixed-bugs)).
- **A race the computer drove shows "no time", not ten hours**: when the computer drove a race for you (the debug window's "computer drives", or a stage left to it), the stage and rally result pages, the duel page and the class and overall results show the game's own "no time" mark in place of `10:00:00.00` and leave the top speed out, instead of `0.0 km/h`. Saved files and replays are unchanged.
- **A mod's HUD piece that costs too much is switched off alone**: a piece of a mod's HUD that keeps running over what a frame may spend, or fails, is switched off with a notice that names the mod and the piece, and the game's own piece it stood in for comes back; the rest of the mod (its menus, pages, other pieces and its stage editor mode, such as the connected rally's join editor) goes on. Before, the whole mod's program stopped until the mods were read again. A piece's larger jobs once in a while are still allowed, and a program made again after a long call has room to redo its first work ([Interface programs](Program-interface#hud-pieces-at-the-limit)).
- **A mod's kept championships are on the load screen**: when a mod's program keeps championships to go on with (the sample championship does), the load screen has a page **Mods** after its Auto page, in the game's own look: a row for each, and under the list the same panel as for a saved game (where it goes on, each player's flag, name, car and places, and when it was kept); Enter goes on with it, and after it the screen is left as after a saved game. With no such championship the screen is as it was. A mod switched off shows none ([Saved games](Saved-games), [Interface programs](Program-interface#the-load-screens-mods-pages)).
- **A mod's championship shows its new best scores at its end**: when a mod's championship keeps best scores of its own, its end shows the page of each class a player got into and then the overall page, the new rows marked, on the game's own best scores screens, as the game's championship shows its own ([Interface programs](Program-interface#series-best-scores)).
- **The mods page has a page selector and an actions button**: with more than ten mods the page selector (the game's own range button, "1-10 of 23", an arrow at each end) turns the list's parts with left and right; the button under it, "add or remove", opens the rows that make a new mod, add a mod or a folder, look in the mods folder again and remove a mod, so the list holds only mods ([Mods](Mods#adding-and-removing-a-mod-from-the-page)).
- **A time trial puts you against the drives of your own car's class**: at each split your time is compared with the best drives in your class only, not with faster classes' (an A7 car is no longer timed against A8 drives), and a stage of a mod has made-up rivals in each class at that class's pace; a mod stage's rival times follow its road's bends and straights, and the stage editor's "Time the stage" times it with the game's driver in a car of each class ([Racing and the HUD](#racing-and-the-hud), [Mod stages](Mod-stages#the-computer-drivers-times-times)).
- **A mod's rally can run a stage at night, in fog, in rain or in snow, and the stage page says so**: a stage of a mod's rally may take another stage's look (its light, fog and lamps) and rain or snow falling the same all along it; the stage page's weather line then says what you will drive in ("Night. Dry road.", "Dusk. Thick fog. Light snow."), worked out from the look itself, and a program's career may do the same for a whole rally (the sample "Sample Mix" has a stage in rain, one at night and one in snow; the career test's events two to four). It is drawn and heard only: the road grips as it does in the stage's own weather. A rally's weather is its own, so such a race counts in that rally's best times (never the game's own stages'); weather a program's career gives keeps its races out of the best times. The replay plays in the same weather ([Rallies and cars](Mod-rallies-and-cars#a-stage-in-another-look-in-rain-or-in-snow)).
- **A mod's stage shows its own name everywhere**: the name in its `stage.toml` ("Mod Track") is what the stage choice, the stage page, the itinerary, the results, the best times and the records pages show for it, not the name of the game's stage it is driven as, and `--stage "Mod Track"` finds it; two stages with one name are refused as ambiguous with their numbers listed ([Mod stages](Mod-stages), [Running and options](Running-and-options)).
- **A replay shows the car's messages, such as the wear warnings**: the notices the car raises while it is driven (a worn tyre, a hot or damaged part and the rest) show on their banner at the same moments in a replay as they did in the race, when the message bar is on in the viewer's HUD pieces (the player's own settings, or the last race's). Nothing in the replay files changes ([Replays](#replays)).
- **The stage editor lays every junction as one middle piece the roads end at**: where road lines meet, each road ends at a line across it a little before the junction and one piece fills the space between, with one height for every corner, the surface most of the roads have there, in the picture most of those roads have, running through it and the roads of another picture fading into it, and the kerbs, sidewalks and verges going round the corners by the kerb radius; each arm follows its road as it bends, and forks of a few degrees, forks on the inside of a bend and crossings on a bend are laid so too (a stage made so is saved in the extended course format; the game's own stages are unchanged; see [Editor changes](Editor-changes)).
- **A mod's pages are easier to read and keep their place**: a mod's page sits on a clean backdrop with its rows set in from the edge, the page selector says the screen's name or "Page 2 of 3", a page you back out of is found again with the same screen and the highlight on the same row, a gauge is drawn as the service area's condition bar, and the "more" button is gone (the page selector turns the screens) ([Interface programs](Program-interface#the-page-screen)).
- **Other players' cars move smoothly in network races**: a remote car is carried forward by how old its last message is (the link's delay from the round trip, and any lateness beyond the steady rhythm of the messages) along its velocity and turn, and the rest of the difference is taken out by a critically damped spring instead of the old fixed glide; in a synthetic test with a 130 ms round trip the car's mean distance from where it really is falls from 2.4 m to 0.2 m on a straight, and the surges after a late message (a 60 ms jitter made the old car lurch 60 times in 18 s) are gone ([Network play](#network-play)).
- **The stage editor saves in the game's own course format unless something needs the extended one**: a Format line under Save says which, and lists what forces the extended format (textures past 256, a texture's place or mirrored repeat, object slots ...) with what to do to drop it. See [Editor changes](Editor-changes).
- **The stage editor lays junctions at any height**: a side road or a crossroads stands on a road 2.4 m below the flat ground or 20 m above it (a fork too: its ground hangs from both roads' edges, so there is no step beside its verge at any height), a road line's points may fix heights up to 32 km either way, and the ground beside a high or deep road comes down by a bank of up to 63 degrees: [Stage editor](Stage-editor-lines#the-road-line), [Editor changes](Editor-changes).
- **The stage editor builds a road with a flaw and rings it**: a ford too near a junction or too short, two junctions too close, a road running along another, a bend too tight for its verge and the like are no longer refused: the stage is built as asked and every flaw is an amber ring in the view, listed under Apply, to mend by hand: [Stage editor](Stage-editor-lines#the-road-line), [Editor changes](Editor-changes).
- **The stage editor's road line can blend a change of picture**: tick *Blend into this section* on a section and a section that switches the road (or verge, or sidewalk) from one picture to another, tarmac to gravel, fades the new picture in over a few metres instead of cutting ([Editor changes](Editor-changes)).
- **The ending scenes are sharp**: the scene after a championship or an arcade level, and the credits' demonstration, are drawn at the window's size like a race, not at 800 x 600 ([Fixed bugs](Fixed-bugs)).
- **A mod's entry in the rally modes menu can choose its object**: the entry a mod's program adds to the rally modes menu may stand on the ring as one of the game's own menu objects, as a car (standing and turning as on the car choice), as a 3D model the mod adds, or as a picture of the mod's, in place of the time trial's object every such entry had ([Interface programs](Program-interface#the-object-of-an-entry)). The game's own entries are as before.
- **A mod's program can change what it handles while it runs, and is held to plainer rules**: a program may add, take away or replace its handlers at any time (the game checks the new list as it checks the first); a HUD piece whose handler gives up on a frame is skipped for that frame as a late one is (the third in 120 calls switches that piece off) instead of stopping the program at once; a program whose menu entry is picked and that has no handler for picks is stopped with the reason instead of doing nothing; the reason an entry is locked may be a text of the mod in the player's language; and the programs told of every race hear of a rally's service too ([Interface programs](Program-interface#changing-the-handlers-while-the-program-runs)).
- **A mod's program can show the game's own question, welcome picture, choice of players, ring of objects, stage choice, stage page, itinerary, results table, result page, banner, players' results, best times, best scores and review menu**: with `ShowScreen` it asks a yes or no question on the game's "are you sure?" screen in its own words, shows a picture of its own over the game's welcome screen (no speech, Escape leaves at once), offers some of the single rally's numbers of players on its ring of helmets, turns a ring of its own objects on the rally modes menu, offers the stages of some rallies on the single rally's stage choice (map, surface, best times as the game shows them), shows the page before a stage for stages of its choosing with its own heading, start, weather and description (several stages turned with the page's arrows), lists a rally of its own on the game's itinerary, or shows its own drivers' times on the game's results table (its own title and lines over it, ten rows a page, the player's row marked, the pages turned as on the game's own; or its own standings, with a points column of its own in the place of the gaps), shows a driver's result (time and top speed) on the single rally's result page, its own words on the arcade's "level lost" banner (one line or two, as the game's own), or its players' times, top speeds and points (under its own head) on the time trial's and single rally's results of one stage, or its own list of times on the time trial's best times, or its own list of scores on the championship's best scores, or the single rally's review menu after a race it started with its own next and leaving items around the game's replay and options items (the replay items acting on the program's own race only); the screen carries the mod's name under its title ("mod: ..."), so it never passes for the game's, and the program is told the answer (`screen.closed`). Nothing of it is in a replay or the game's records, and the game's own choices are left as the player had them ([Interface programs](Program-interface#showing-the-games-screens)). The game's own screens are as before.
- **A mod's program can open the game's own car choice screen as a picker**: with `PickCar` it names the cars (the game's and mods'), a short note beside each (any words) and whether each may be chosen, with the reason shown when not; Enter on a car that may not be chosen tells the reason, Escape leaves, and the program is told the car chosen (`car.picked`). ([Interface programs](Program-interface#the-car-choice)). Every other car choice is as before.
- **A mod's championship can be played by two to four players in turn or on one split screen**: a championship a mod's program runs on the game's championship screens (a series of its own rallies) takes one to four players, who drive each stage in turn, each alone on the screen, as in the game's own championship of two, three or four players; each has a row in the results and tables. The car choice a program opens names the player who chooses in its title ("player two chooses car"). Two to four players may instead race each stage together on one split screen, as in the game's own split screen championship of two (which has no three or four): each one's time counts in the results and tables as in turn. The sample championship asks how many play, and how, on the game's players screen ([Interface programs](Program-interface#a-series-of-rallies)).
- **Safe mode: `--no-mods` starts the game with no mod at all**: nothing of the `mods` folder is read, a notice says so, and the mods page shows your list switched off for the run, unchanged for the next start; what needs a mod (a modded replay or saved game, the editor, a network game whose host plays with mods) is refused with its reason: [Mods](Mods#safe-mode).
- **The results pages' arrows do nothing when everything fits on one page**: the stage, rally and championship results pages (overall and class) no longer page into empty tables or a caption such as "4294967294-7" ([Fixed bugs](Fixed-bugs)).
- **A mod's HUD can speak the player's language**: a `text:<key>` in a program's HUD draw list or `TextWidth` ask is replaced by the mod's text in the game's language, so a plate behind a label fits the words; the sample Damage HUD's labels come in English, Portuguese, French, German, Italian and Spanish ([Mod texts](Mod-texts)).
- **A mod's program can do the service between the stages of its rally**: a program that handles `rally.service` shows a page of its own (for example each part with its damage and time, the tyre and the setups, the penalty for going over the time building up as the work is chosen, the game's rule of 10 seconds a minute over) instead of the game's service area, and repairs the car's parts and sets its setups with `RepairParts` and `SetSetup` ([Interface programs](Program-interface#a-whole-rally)).
- **A mod's program page can have a slider, a header and texts with figures**: a `Slider` widget is drawn as the game's own setup bars are and moved with the left and right keys, the widgets before a `Divider` stay on every screen of a long page, and `text:<key>|figure|figure` puts figures into a text's `{0}`, `{1}` so a program can speak the player's language ([Program interface](Program-interface)). The career test's repair page uses them, and its Portuguese is written with its accents.
- **A mod's program page has the game's page arrows and its yes or no question**: a page of more than one screen has the range button with the rows on show ("1-10") as the results pages have, on the right between "more" and "back", where the cursor goes and its left and right keys turn the screens, and left and right on a row that takes neither turn them too; an `Ask` question is drawn as the game's own "leave?" question is, the answer on the arrow button below it ([Program interface](Program-interface#the-page-screen)); the picture may be a PNG with an alpha channel, and may also be a stage's route map as the stage page draws it.
- **A mod's program page can have a carousel of pictures**: a `Carousel` widget shows a few pictures (a PNG of the mod, a car's slide, a stage's map) turning on the game's own ring as the cars of the car choice do (a carousel item can also be one of the game's cars, drawn as a 3D model there, mixed with the pictures), the chosen one in front, with its caption on the game's caption button, turned with the left and right keys ([Program interface](Program-interface#the-page-screen)).
- **A mod's program table can show times and speeds in a right-aligned column, and a mod's cars**: a `Figures` column ends its cells at its right edge, and a `Car` column shows the small results picture a mod's car gave itself ([Program interface](Program-interface#the-page-screen)).
- **A mod's pages go one page back with the back button, keep a table whole across the ten-row paging, and leave the menus' black title band and bottom bar in place behind their backdrops**: the button works as Escape does; a table with its heading that a screen's end would cut starts the next screen; a two-column page starts under the title band ([Program interface](Program-interface#the-page-screen)).
- **A mod's program page can be laid out as the game's results pages or two-column pages**: a `Layout` widget (`Results` or `Columns`) sets the page's rows where those pages have theirs, with their backdrop, the rows' tables running along the screen ([Program interface](Program-interface#the-page-screen)).
- **A mod's program page can have the game's see-through backdrops**: a `Backdrop` widget (`Panel` or `Frame`) tints the page as the game's service and two-column pages are, the page's pictures lying over it ([Program interface](Program-interface#the-page-screen)).
- **A mod's program page can show a picture**: a `Picture` widget lays a PNG of the mod's own folder or a picture of the game's car slideshow over a few rows of the page, fitted into them ([Program interface](Program-interface#the-page-screen)).
- **A mod's program can draw accented text**: the text of a program's HUD and its `TextWidth` query take the Latin-1 letters and signs (`é ç ã ü ñ ß ¿` ...) as well as ASCII, drawn in the game's own font; a character the font has not (`ž`, Cyrillic, the euro sign, a combining mark) is refused with its code: [Interface programs](Program-interface#texts-and-shapes).
- **Faces a hand apart keep their order across a wide window**: a fence and the banner hung on it, or the car's shadow and the ground, no longer swap places near the screen's edge, and the headlights no longer change it ([Fixed bugs](Fixed-bugs)).
- **The car's shadow has no holes on long road faces**: a triangle of the road under the car that lay between corners more than 16 m away no longer lost the shadow ([Fixed bugs](Fixed-bugs)).
- **A mod's car can have its own engine sounds, announcer line and menu pictures**: a new car's file may name, in `[sounds]` and `[pictures]`, the engine's two loops, the line said in the car choice, the service area's background, the car choice's four pages and the small car in the results rows; each one left out is the model's. The test car mod's Box Racer has a made-up set of all of them. [Car files](Car-files#new-cars)
- **A mod can add a car with a model of its own**: a new car's file may carry a `[model]` section (body, crumpled body, collision hull, eight pictures, wheels' places) made in Blender with the add-on `tools/blender/rc2k_car.py` (File > Export > Rally Championship car; it imports a mod's car or a game car of your install too, and a sample `.blend` shows the layout); the car is in the car choice, drives and loses its parts with its own shape, and replays play with it. At most 6 such cars at once. A new car may also give its own race icon (`icon`, `icon_mask`), and a car's hull needs no wheel points: the game adds them. [Making a car](Making-a-car)
- **A mod's program can run a whole rally with its own field**: `StartRace` with a rally's id (the game's or a mod's) runs the rally the way the championship does (the stages in order, the service between them, the stage results of the player and the rivals ranked, the overall standings after each stage), with the program's opponents as the drivers, and the program is told the final place and total at the end ([Interface programs](Program-interface#a-whole-rally)). A single stage of a program's field shows the player's place at each split and in its results the same way.
- **The stage editor, the join editor and the connected rally's builder have a page of their own**: everything new in the editors (tabs and windows, lines, roads, junctions, streams, walls, maps, rallies, Time the stage) is on [Editor changes](Editor-changes). This list keeps what you meet playing.
- **A mod stage with no drawn face is refused when the mod is read**: a stage whose faces are all markers is named in the mods page's refusal at once, and no longer ends the game when its race loads. [Mod refusals](Mod-refusals#stages).
- **A mod's program menu entries only add**: `menu.entries` can add rows to the mod's page and the rally modes menu; the hide and replace answers are gone from the program API (no program used them). [Interface programs](Program-interface#places-and-menu-entries).
- **A mod's program can add an entry to the rally modes and show pages of its own**: the "start rally" menu (the one with the single rally, the simulations, the arcade and the time trial) shows the entries of the mods' programs, as many as they give, as more objects of its carousel after the game's own (left and right turn through them one at a time), and an entry opens the program's pages on a list screen in the menu's own style, with the mod's name always on it, ten rows to a screen, worked with the keys or the pad; what a race comes to can be shown on the page when the player is back from it, instead of a message over the next race: [Interface programs](Program-interface#pages), [Sample: career test](Sample-career-test).
- **A mod stage's page shows its own length, total time and road surfaces**: a stage that sets no `length_m` is as long as its route (not the base stage's), and the page's total (and so the finish time) is no longer the base stage's: a stage's `stage.toml` may set `duration` (`"0:25"` or minutes), and left out it is made from the stage's class times the way the game's totals follow theirs. The four road surface shares, when `surfaces` is not set, are the shares of the stage's own route on tarmac, gravel, mud and snow, worked out from its faces. The stage editor's Stage details has a Total time box and a **Fill from the road** button ([Mod stages](Mod-stages), [Stage editor](Stage-editor-stages#stage-details)).
- **A mod can speak the player's language**: a mod's name, description, rally and car names and its program's page texts may be keys into `lang/<code>.toml` files, so the same mod reads in Portuguese or English as the game does ([Mod texts](Mod-texts)). The title of a mod program's page is drawn at the same right edge as the game's own menu titles.
- **A mod's program has a store of its own**: an interface program keeps keys and values (at most 64 KB) in `var/mods/<mod id>/store.rc2m`, written whole or not at all and refused with its reason if damaged, so a mod can keep its own progress between sessions ([Sample: career test](Sample-career-test) is a sample that uses it); a numbered instance has its own. The file names the mod that wrote it, and if a mod of another name but the same id opens it the game says so once: [Interface programs](Program-interface#the-programs-own-store).
- **A mod's program is told only of the races it started**: its `race.started`, `stage.finished` and `race.finished` events come for the races it asked for with `StartRace`, not for the menus' races, another mod's or a championship's, unless it asks for all races (`Races::All`): [Interface programs](Program-interface#race-events).
- **The info menu's best times and best scores show the mods' rallies**: the Best times screen's rally counter goes on past the game's six rallies to each rally of the mods in force (with its stages, both stage sets and the time trial and alternative tables as for the game's), and the Best scores screen has a page after the game's eleven for each of them with its ten best arcade scores, named by the rally, then a page for each group of the best scores a mod's championship keeps (its own, in the mod's `var/mods/<id>/best_scores.toml`); a mod's pages appear only while the mod is in force, the game's own pages and their order are as they were: [Mods in play](Mods-in-play#records).
- **A mod's arcade level won says so**: a level of a mod finished in first place plays the winning tune and ends on the game's own words for a completed level (in Portuguese "Parabéns! Terminou este nível"); it showed the words for a lost level ("Perdeu / Para a próxima será melhor") after its results had the player first, since in the game only a lost level reaches that page (a won game's level goes on to its ending scene and its new car, as before). A level not won still ends on the "level over" words: [Mods in play](Mods-in-play#where-a-mods-rallies-show).
- **The arcade's level choice holds every level the mods make, and the mods' rallies go the other way round in the arcade**: every level the mods make is an object of the level choice's carousel after the game's six, turned through with Left and Right like the game's levels (`--level 7` on in the same order, up to 96 levels), where it showed only the first six. A rally of a mod's own stages is now driven in the arcade (and in the second stage set of the single rally and the time trial) the other way from its file, a forward stage backwards and a reverse one forwards, as the game drives its own stages; the first stage set goes as the file says. The game's own six levels are as they were: [Mods in play](Mods-in-play#where-a-mods-rallies-show).
- **A mod stage has its own co-driver calls**: a stage of a mod may give each direction's pace notes by name and place (`stages/<id>/pacenotes.toml`: metres along the route from the start line, a corner such as `auto` or `left 3`, words such as `over crest` or `finish`); the game puts them on the route as it loads the stage and calls them as it calls its own stages' ("into", the distances and the grades of `auto` corners are the game's, the voices its recordings). A direction the file does not list keeps the course's own calls; the game's stages are unchanged: [Mod stages](Mod-stages#pace-notes).
- **A mod rally sets its arcade level's rivals**: an optional `[arcade]` table in the rally's file gives the number of computer drivers (3 to 89: with fewer the race stopped as it started) and the pace of the first and last on the grid (0.6 to 1.0); left out, the game's level of the first stage's rally as before. The Rallies window of the stage editor has the fields: [Mod rallies](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level).
- **A mod stage's computer drivers' times fit its length, and splits can be placed**: the four class times of a stage of a mod are its base stage's scaled by its length over the base's (so the single rally's and the time trial's made-up best times fit a 1657 m stage instead of a long game stage's), and a stage's `stage.toml` may set the class times, the fastest rival's time at each timed place with a step between rivals, and single rivals' own times (`[times]`; its first ten rows are the stage's ten best times, with their times at each place). In the stage editor a point of the main road may be a **split** of its own (Split here), kept besides the spaced ones. The game's own stages are unchanged: [Mod stages](Mod-stages#the-computer-drivers-times-times), [Stage editor](Stage-editor).
- **A mod's rally may have 1 to 6 stages**: a rally file of a mod's own stages lists one to six `[[stage]]`s (it needed exactly six); the menus, the end of the rally, its results, the arcade level and its records follow its length. The game's own rallies are as they were: [Rallies and cars](Mod-rallies-and-cars#examples), [Mods in play](Mods-in-play#a-rally-of-one-to-six-stages).
- **The connected rally joins each stage at its start line and its finish line**: the run-in before a stage's start banner and the run-out after its finish banner (some 60 m each, more in Kielder) are no longer driven between two joined stages; the road between them begins on the line, and a stage's barriers, crowd and signs beyond the line are not in the joined course. The rally's first start and last finish are whole. A copied wall keeps the stage's cycle of pictures, and a blend from one ground to another is not repeated along a join ([The connected rally, internals](Connected-rally-internals)).
- **The co-driver calls the whole connected drive**: in a connected rally each stage's calls are said where the stage alone says them, its "finish" only at the drive's last finish line (a stage's finish call is taken out where a road leads on, and a call still open there is ended where the road begins); the roads between the stages have calls of their own, the bends the road kit's finder sees in their shape (`auto` corners graded by the game, squares, hairpins and crests), unless the mod's joins file says `road_calls = "none"`; a mod's stage in such a drive brings its `pacenotes.toml`. The bends past the 12 500th checkpoint of a long drive are graded where they are, not from that checkpoint ([Fixed bugs](Fixed-bugs)): [The connected rally, internals](Connected-rally-internals#the-co-drivers-calls).
- **Every connected drive has its map**: Ireland driven backwards (the arcade's "Connected 2") had no map of its own. Its stage page showed only its first stage's picture and the map in its race was black, because the maps round one of its roads show too little of one kind of ground (open land or woodland) for that kind's colour to be measured there. Such a road's ground of that kind now takes its colour from the stages' maps at the road's two ends, so every drive, each way, has a map of its whole route on its stage page and in the race ([The connected rally, internals](Connected-rally-internals)). A course a mod builds that still has no map of its own is told by a notice naming the mod, the course and why, and is raced with its first stage's map ([Mods](Mods#when-a-mod-is-refused)).
- **Any mod can make a connected rally of its own**: the connected rally's road builder joins any list of 2 to 64 stages, of the game and of mods, in any order, as a rally file lists them (`[course]` with `program = "connected:course_builder"`, or the stages of a `[[drive]]`); a drive's join document is named from the drive (`document` in its `[course]`, else made of its mod, rally and place), not from the stages in it, so the six connected drives keep `wales_fwd` ... `jimclark_back` and your saved joins are unchanged, and the join editor opens any such drive on its automatic joins. The mod's page lists the documents of every drive the builder builds, as "Joins: <rally>: <drive>, forwards" (it said "Joins: Wales, forwards"). A stage may be in a drive more than once (not straight after itself) and each stage of a drive may go its own way (`reversed = true`), for example Wales 41 forwards, 42 forwards, 41 backwards, 42 forwards; a join is named by its stage and end (`41 finish -> 42 start`), and the same join coming again is one join, with one set of hand work. A worked example: [Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds), [The connected rally, internals](Connected-rally-internals#the-connected-rallys-join-editor).
- **A mod's program is never told that a file it cannot read is missing**: when a file a program asks for is there and cannot be read (your saved joins of the connected rally, a link or an oversized file in the mod's `programs/` folder, a damaged zip entry or packed file), the call ends and the race (or the page) says why: `... was stopped: <file> could not be read: <reason>`. Before, the program was answered "not found" and the race was driven on the course without your edits, with its records and replays those of that other course: [Mod refusals](Mod-refusals).
- **A mod's program may give a car any power, grip and brakes modifier from 0 to 65535 thousandths** of the car's own figure (1000 is as it is), where the game once took 800 to 1250: the game stays sound over the whole span (finite figures, no crash, replays identical) and the races go wild at the ends (no power starts no car; a tenth of the grip slides; many times the power only spins the wheels): [what each does](Program-interface#what-the-modifiers-do-from-low-to-high).
- **A mod's course program builds the stages as they will be raced, and the game says which mods' edits are in the build**: a course builder (the connected rally) used to read the game's stages without the edit lists of the mods in force; it now reads them with those lists applied, the stage page (under the description and in the "being built" panel) and the stage editor's Item panel and status line say `Built with the edits of: <mod> (stages 41, 43)` (nothing when there are none), and switching such a mod on or off, or changing its list, builds the course again: [Course builders](Program-course-builders#the-stages-as-they-will-be-raced).
- **A mod's course program that fails to give its plan, or gives one the game refuses, is refused with the reason**: the race (or the stage page's map) says "The course of <rally> could not be built: ..." instead of the game quietly building the course in one go: [Course builders](Program-course-builders#a-builder-and-the-stage-editor).
- **A mod's picture the PC cannot hold names its mod**: when the memory for a mod's big picture cannot be had, or the picture is bigger than the graphics card's textures, the game draws its own copy and shows a notice once with the mod, the picture and the reason, so that the mod can be switched off ([Adding models and pictures](Adding-models-and-pictures)).
- **A rally of a mod's own stages run whole by a program enters its stage times in the mod's own best times**, shown on the best-times page after each stage as the game shows its own; the game's best times are never written by it: [Program interface](Program-interface#a-whole-rally).
- **A mod's rally keeps its records when only looks change**: the best times of a mod's rally are kept under a hash of the files that decide the race (courses, data, car and scenery models, course programs) and not of every file, so changing a picture, sound, text or menu leaves them; they start fresh only when the race itself changed: [Mods in play](Mods-in-play#a-mods-rallies).
- **Mods can add models and pictures, not only replace the game's**: a mod (an asset pack, or any mod) lists them in `assets.toml`; each has an id `mod/name` that every file names it by (the game numbers them itself, the same on every machine for the same mods), the stage editor's New object tool lists the models and its texture browser has a collection a mod, and a base stage's edit list or a mod's stage uses them by id; a model takes the hit record of one of the game's object kinds (`behaves_like`) and may name what a touch does by name (`hit`, `reach`, `sound`, `fades_at`; a `group` puts it in a tab of the Objects window; shown and, for a mod's own models, edited in the stage editor's Item panel), and a Blender add-on exports a mesh and its images as a pack and imports packs, models (the game's too) and a stage's objects: [Adding models and pictures](Adding-models-and-pictures).
- **Replays of any length**: the own replay format's index has room for 90 minutes (5400 one-second blocks); a longer race (the connected rally's, about 96 minutes) now records in full and plays to its end, with an index sized from the race, and its viewer shows the real total time. A replay of 90 minutes or less is written exactly as before: [Replays](#replays), [Replay files](Replay-files#the-file).
- **Sample mods come with the builds**: `mods/` beside the program holds a sample track, rally and car, a damage HUD, the connected rally, a 2048 x 2048 test-card texture and an asset pack (`rc2k_test_pack`), ready to switch on at options, mods (their sources are the reference for modders: `mods/README.md`, [Making a mod](Making-a-mod)).
- **Wide screens and any resolution**, 32:9 included, a window you can resize freely, with full
  screen and borderless modes (Alt+Enter): [Graphics and the screen](#graphics-and-the-screen).
- **Replacement textures of any size**: a texture's picture replaced by a larger one (`TX0900.png`, or the PCX itself at a larger size) drawn by the GPU renderer: [Graphics and the screen](#graphics-and-the-screen).
- **The progress bar follows the HUD area setting and its band fills the whole top edge**: with a 4:3, 16:9 or 21:9 box on a wide window the bar and its clocks keep to the box and the dark band runs on to both edges of the screen; a mod's piece that replaces the bar is told where the screen's edges lie in its units and does the same, and the clocks on the bar's ends stay over a replacing bar; the replacing bar's parts (the connected rally's rolling bar) take the width the game's own bar's parts take, caps and all, at every HUD setting: [Graphics and the screen](#graphics-and-the-screen), [Interface programs](Program-interface#hud-pieces).
- **A gap of ten minutes or more on the progress bar shows as MM:SS**: the gap clocks at the bar's ends had room for one digit of minutes, so 10:30.00 showed as 0:30.00; from ten minutes they now show minutes and seconds, without the hundredths (see [Fixed bugs](Fixed-bugs)).
- **A mod's settings page has a "defaults" button, and a replacing HUD piece only chooses its players**: the button, beside "mods" at the foot of the mod's page and its HUD page, sets every setting and HUD choice of the mod to its default after a question; stepping a setting that only the rules read no longer reads the game's files again; the connected rally's route bar has no size or place rows (it sits where the game's bar sits): [Mods](Mods).
- **A mod can replace any piece of the game's HUD and draw pictures in it**: the rev counter, the gear, the speed, the stage clock, the clocks of the rivals on the progress bar, the map, the car and place panel, the messages, the pace notes, the start lights and the progress bar each give way to a mod's piece that says so (the player's own switch for the game's piece goes on working for what stands in its place); a mod's HUD draws its own PNG pictures, the game's HUD pictures, pictures its program paints (a dial for the car in use) and text in a font file of its own; two mods that replace the same piece are told apart on the Mods page, where the later one is refused. The sample mod `dash_hud` shows it: [Interface programs](Program-interface).
- **Mods can draw HUD pieces** over the race for each player (flat shapes, anchored to the screen's corners and edges at any width, switched, scaled and moved on the mod's page): [Racing and the HUD](#racing-and-the-hud).
- **A rally whose course a mod's program builds from its six stages** may time up to 255 places, keeps what each car crossed, shares the car's wear over the stages (or full damage), counts standing still in a row, can change the tyres for each stage and has its own map, its stages' pictures blended softly where they overlap ([Course sections](Course-sections#a-course-of-several-stages)); the game's own stages and rallies are unchanged.
- **Mod stages, and the game's stages a mod edits, can be cut into sections** with their own look (sky, light, fog, rain or snow, changing gradually from one place to another) and their own times and progress bar parts: [Course sections](Course-sections).
- **A course a mod's program builds is kept on disk and recorded in replays**: the second start of a rally whose course a program builds reads the kept build instead of running the program (up to half a minute saved), and a replay of such a race plays back on the same course or is refused with the reason: [Course builders](Program-course-builders#the-kept-build).
- **Mods can add entries to a page of the mods list** (a message, a change of the mod's own settings, a way to its settings), listed on the mod's page under "menu entries": [Interface programs](Program-interface#places-and-menu-entries).
- **The stage page of a mod's rally of one drive says what the whole drive is**: its length, time, road surfaces, description and records, not the first stage's; the rally file may have a `description`: [Mods](Mod-rallies-and-cars#course-a-course-a-program-builds).
- **A rally may be made of courses a mod's program builds, and a mod may have settings of its own that change the car's wear**: described with the mod that does it, [The connected rally, internals](Connected-rally-internals#player-facing-features).
- **The cars' headlights light the connected rally's stages as they light the game's own**: the game gives three of its stages (the Isle of Man's first, Kielder's second, Ireland's fourth) a full headlight colour as it loads them, because their own files give none or part of it; the rally's builder now does the same to those stages' preferences, so the first Isle of Man stage no longer stays dark ahead of the car with the lights on: [The connected rally, internals](Connected-rally-internals#the-connected-rallys-builder).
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
  rendering is a desktop feature: phones and the web build show no render button.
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
- **Rallies from the game's stages in mods**: a mod's `rallies/<id>.toml` adds a rally of six of the game's stages (any order, each way) to the stage choice of single rally and time trial, with records of its own in `var/mods/records.toml`: [Mods](Mods).
- **Mod rallies in the arcade, and cars changed by mods**: the arcade's level choice lists the first six levels of the mods' rallies after the game's six levels (a rally of drives has a level for each drive), with scores of their own; a mod's `cars/<NN>.toml` changes figures of one of the game's cars, and a `cars/<id>.toml` adds a car (up to 14, in every car choice, the network game's included while the session's mods have them, in a replay or a saved game by its id): [Mods](Mods), [Car files](Car-files).
- **Mods that change play keep out of the game's records**: with a car patch, a new car or other play-changing files in force, times, scores and holders go to `var/mods/records.toml` (a set of their own for each combination) and the game's `hst.dat` is left as it was; a network game is played with the host's such mods, which a machine that lacks them can take from the host with its player's consent, and the player's own come back afterwards: [Mods](Mods-in-play#network-games), [Mods](Mods-in-play#the-games-own-records).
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
- **Mods** (the options menu's last item, before "back": its own page, with the advanced page's look): one row for each folder in `mods`, with its state (on, off, refused with the reason, folder missing), a page selector ("1-10 of 23", left and right) when there are more than ten, and a button, "add or remove", that opens a page of rows that make a new mod (a form for its id and name), add a mod from a zip or a folder, look in the folder again and remove one (with what the game keeps for it in `var/mods/<id>/`: its settings, HUD places, saved data and editor documents; its records stay); Enter switches a mod (one that offers settings opens their page instead: a row for the mod itself and one for each setting, left and right step a value, at once), left and right move it in the order its files are looked in, at once (what the mod's files were read for is read again); a picture, sound or model the game could not use refuses the mod with the file's name: [Mods](Mods).
- **Stage editor** (the last row of the advanced page's first part, on the builds with the debug window): Enter shows a list of the stages (the game's, the mods', "new stage") on the replay slots' screen, and the one chosen opens in the editor: [Stage editor](Stage-editor).
- **A mod's settings page shows a long label whole**: when a setting's label is wider than the room before the arrows (about 370 pixels of the 800 wide page), the arrows and the value column move to the right just far enough for the widest label, as far as the widest value still fits; only a label that still does not fit is cut between words with `..`. It was cut at 30 characters, with the arrows over its end.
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
- The texts this game adds are checked against the characters the game's fonts draw: a test fails when a translation uses one the fonts lack (the fonts draw every accented letter of Western European languages, `ª` and `º`, but not for example `€`, `…`, curly quotes or dashes), so none can vanish on screen. The Portuguese Mods page's help line now reads "1ª linha".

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
- A **time trial compares your time at each split with the best drives of your car's class only** (an A7 car with
  the A7 drives, an A8 with the A8): the original compared it with the stage's ten best times whatever their cars, so
  an A7 car was placed and timed against A8 drives. The place and the gaps at a split count only the drives of your
  class (a class with none in the list shows no gap); the best times lists themselves are unchanged. A stage of a mod
  that sets its rivals' times ([Mod stages](Mod-stages#the-computer-drivers-times-times)) has made-up best drives in
  every class, each at its own class's pace and in a car of that class. A replay made before plays its splits as its
  race did.
- The **windscreen Pong** can be played: the bat follows player 1's steering.
- The **computer drivers are shuffled** at a championship's start as the game meant, and a
  race's other **hidden slips** were put right ([Fixed bugs](Fixed-bugs)).
- A race can start straight from the command line ([Running and options](Running-and-options)).
- A **mod's HUD pieces** are drawn after the game's own HUD, for each player's view (the whole screen, or the player's part of a split screen), anchored to the view's corners, edges and middle so they keep to them on any screen; the mod's page lists each piece with who sees it, its size and its place ([Interface programs](Program-interface#hud-pieces)). Without such a mod the frame is the game's alone.

## Replays

- **The replay viewer greys its "another replay" button while it shows the last race's replay.** Opening another replay copies it over the last race's (`var/tmprpl`), so while the replay just driven is shown (the viewer opened after a race) the button cannot be chosen, as in the original: the arrow keys and the pad pass over it. The original left it out of the panel then; the button is now drawn in grey, as the other buttons that cannot be used are, so the gap in the row is explained. Save the replay first, then open another from the replays menu.
- **A replay plays its stage the way it was driven.** The original's viewer loaded a stage the way the last race of the session had run, and the course's own way after a start of the game (its replays kept the way only in their enciphered part), so an arcade replay without the reverse cheat, or a championship replay with it, was played on the other way's checkpoints after a restart (the car drove right, being put back where the race had it every second, but its progress, the replay cameras along the racing line and the one-way scenery were the other direction's). A replay now records the way and the viewer loads the stage that way. Older replays are read from their enciphered part; an old network replay whose player had chosen another stage is refused with the reason. [Replay files](Replay-files#the-sealed-part), [Fixed bugs](Fixed-bugs#a-replay-of-a-reversed-stage-played-the-stage-forwards).
- **A replay calls the pace notes where its HUD is on.** The original's viewer called none: no co-driver's voice and no arrows in any replay. Now a replay (of any stage, a mod's, a course a program builds, an old one too), watched or rendered to a video, calls them as the race did for each car shown in a view whose HUD is switched on: the arrows with that view's pace-notes piece, the voice with the player's co-driver settings (language, volume, style) and only for a car whose sounds are heard, a split screen as the race does. With the HUD off, while the replay stands still and at half or a quarter of the speed, nothing is called; the notes are passed over in silence, so none comes late in a burst when they are heard again, and after a jump the calls start from the new place (the old place's arrows gone). Nothing of the car's driving changes and the replay files are the same.
- **The car's messages are shown in a replay.** The original drew none while a replay played. The replay's physics runs as the race's did, so the damage and wear warnings (and the other notices a car raises) come at the same moments, and the banner shows them when the viewer's HUD pieces include the message bar (the player's own settings, or those the last race took in). Damage a car already carried into the stage raises its warnings at the stage's start, in the replay as in the race. Replays are unchanged and still compatible both ways.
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
  `ffmpeg` on the path (H.264 with AAC sound when it has them). The video shows the HUD pieces of
  the mods that are on as the viewer does (the connected rally's route bar in place of the game's
  progress bar, the damage panel); `--no-mod-hud` leaves them out.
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
  on every machine. **Every player's marker is on the progress bar**, each in the colour of that player's marker on the map disc (the bots', which the disc does not show, are not on it).
- **A player who leaves a race** before finishing has their car taken out of it on every other machine and the others are told ("<name> left the race", in the style of the car's warnings: the race's message font with its outline, no box, blinking); a finished player's car and time stay. The map disc shows the other players' cars (not the bots'). The loading screen's list of progress is a framed box inside the picture, at the left and half way down; a machine whose load is done keeps following the others' figures in it until the race starts ([Network play](Network-play)).
- **Smoother other cars**: the other players' cars are shown where they are now, not where their last message left them: each message's age is worked out (half the round trip, plus how late it came against the steady three a second), the car's place and heading are carried forward by that age on its velocity and spin, and the small difference left is corrected over about a third of a second by a spring that keeps its own speed from one message to the next, so a late message no longer makes the car trail and then surge. A car ten metres or more off is still put at its place at once. Only the receiving machine changes: nothing sent differs, and players on this build and an older one play each other.
- **A computer driver's car in a network race that rolls over or gets stuck is put back on the road**, as a player's car is by the reset key and by the game's own stuck count: after seven seconds turned over (driven wheels off the ground) or not moving (under 2 m/s: pushing against a hay bale, a wall or another car). A car that is only slow but moves on is left alone, and so are the arcade's and a single machine's computer cars, which stay where they lie as in the original. Every machine counts for the copies of the computer cars it drives, so they also go on after the host's own race is done.
- **A network race's replay is saved on its own** when "auto-save replays" is on (the advanced page), on each machine whose car finished, as a single race's is (the same twenty auto replay files).
- **`/kick <name>`** in the chat: the host puts a player out.
- The lobby has a "settings" button and, after a race, "save replay".
- **The lobby names the session's mods** above the players' table ("mods: a, b"), and says "no mods"
  when the session has none, also when no mod is installed: [Mods in play](Mods-in-play).
- **A rally whose course a mod's program builds can be raced over the network**: every machine builds the course itself from the host's order while the loading screen shows each player's progress, and the race starts only when every machine built the same course (by its hash); otherwise it is called off, everyone back in the lobby with the reason ([Network play](Network-play#a-course-a-mods-program-builds)).
- **The lobby's stage name** is on the line of the table's headings, in their font, not over the picture at the top left.
- **Computer drivers in network races**: the host's "bots" button in the lobby adds up to seven computer-driven cars to the race, as the arcade has them, from the grid or, with the "start" button, spread on the course like the arcade's opponents, half a sector apart; they are not on the map disc, the stage bar or the players' table (a label in the lobby tells every player how many there are); they keep driving while a machine is paused ([Network play](Network-play)).
- A port in use is said so; the failure of any start is written to the log.
- **Steam is looked for again**: until Steam has started, the game looks for it each time the network pages open (Steam started after the game is found), and the list of connections says on a line why Steam is not listed (not running, its library missing, or the library's reason).
- **Steam transfers wait for the line**: a large transfer (the host's mods) waits while Steam's send buffer is full instead of ending the connection, and a Steam connection that ends is logged on both machines with Steam's reason, which a joiner's notice carries.
- **Steam invitations**: accepting one (or "Join game" in the friends list) joins that lobby from any menu; during a race or replay it waits for the menus, and in a network game it is ignored.
- **Steam Input and the pad** (Windows): with Steam Input on for Spacewar (the application network play runs as), Steam replaces the pad with its own virtual one, which may send nothing the game uses. When an XInput slot reports Steam's virtual gamepad the game says so once; the fix is in Steam (the controller settings of Spacewar, or Steam Input off for it). The log lists every XInput slot and joystick for ten seconds after Steam starts.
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
- **The mods' kept states on the load screen.** After the Auto page the load list has a page "Mods" (more than ten:
  "Mods 1/2", ...) with the states the programs of the mods in force keep to go on from, such as a mod's
  championship; they are the mods' own (in `var/mods/<id>/`), never the game's saved games, and the screen cannot
  delete them (a mod lets one go on its own page). With none, there is no such page.
- Every file the original wrote keeps its format: replays, saved games, car set-ups, best times,
  `var/ral.cfg`. Saved games, car set-ups, the best times (`var/hst.dat`), the options (`var/ral.dat`, `var/rc2k.toml`) and the menus' changes to `var/ral.cfg` are written whole or not at all (a name beside the file, then put in its place), so that a crash, a power cut or a full disk leaves the file that was there, never a cut one. A file of these that cannot be written when the game saves (the options, the best times, a mod's records) no longer ends the program before the others are saved: a notice names the file, `rc2k.log` has the reason, and the rest is written. The best times and scores are written as soon as their page was shown after a stage (the championship's, the time trial's, the arcade's), not only when the game is left.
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
