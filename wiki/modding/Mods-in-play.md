# Mods in play

*Category: [Modding](Modding)*

What the game does with mods once they are on: where a mod's rallies show, where records are kept, what a
replay and a saved game keep of the mods, and what a network game does with them. A mod's author reads
this to know what a change to a released mod costs its players.

Everything here follows from one division: a mod's files are **looks** or **behaviour**
([What goes in a mod folder](Mod-folder#looks-and-behaviour)), and the behaviour files make the mod's
**fingerprint**.

## The short rules

| A mod with | Replays | Saved games | The game's own records | Network game |
| --- | --- | --- | --- | --- |
| looks only | play with or without it | play with or without it | in use | stays each player's own, never sent |
| rallies, stages or a course builder, and nothing else that changes play | need it, with the same fingerprint, when the race used one of them | need it, with the same fingerprint | in use; its rallies keep their own | the host's is every player's |
| a car patch or a new car | need it, with the same fingerprint, when the race had the car | need it, with the same fingerprint | put aside while it is on | the host's is every player's |
| any other behaviour file, or a setting that changes play | need it, with the same fingerprint | need it, with the same fingerprint | put aside while it is on | the host's is every player's |

Another `version` with the same behaviour files is the same mod to all of them. A new texture never spoils a
replay; a changed rally file, course, car or course builder spoils the replays of races that used it, and no other.

## Names of content

Content of the original game keeps its numbers. Content of a mod is named `modid:name`: the mod's id, a
colon and a name inside the mod (a rally's or a car's file name, a stage's folder), up to 48 characters of
the letters an id has. Replays, saved games and records name content this way, never by a slot. An added
model or picture is `modid/name`.

## Where a mod's rallies show

- In the stage choice of the **single rally** and of the **time trial**, after the game's six rallies, the
  same in both stage sets.
- In the **arcade**: the level choice's carousel has an object for each level the mods in force make, after
  the game's six and before the way back (the most is 96 levels). Left and Right (the pad's left and right)
  turn through them one at a time, as through the game's levels and the cars; the caption names the level
  in front. `--level 7` on starts the mods' levels in that order (`--level 13` is the seventh).
- Not in the **championship**, which is the game's own.
- In a **network game**, the rallies of the session's mods.

The stage panel's "stage 3/6" is the stage's place in its rally: for a rally of a mod, its place in the rally's file
over the stages the file lists (1 to 6: "stage 2/3"), not the number the stage has in the game's own rally. A stage goes the way the rally's file says in the
first stage set, and the other way in the second stage set and the arcade, as the game drives its own stages the other
way round there (a rally of drives goes the set's way, below).

A stage of a mod is driven as its base stage: its name, weather and pictures are the base's, and its
description, length, surfaces, temperature and start time too unless its `stage.toml` sets them
([Stages of a mod](Mod-stages)).

### An arcade level of a mod

- A rally makes one level, named as the rally.
- The level is open from the start, sets no "level won" mark and gives no secret car.
- Its stages are played in the order the rally has, each the other way from its direction in the rally's file
  (a forward stage backwards, a reverse one forwards), as the game's arcade drives its own stages the other way
  round. The cheat that turns the arcade's stages round turns them back.
- No level follows it. Won or lost, its results are followed by the menu where you can drive it again from its first stage, or watch and save its replay; leaving that menu ends the event.
- It is won in first place at the end of its last stage, as the game's levels are. A won level plays the winning
  tune and ends on the game's words for a completed level (it has no ending scene); a lost one plays the losing
  tune and ends on the words for a lost level.
- Its rivals and start shares are those of the game's arcade level of the rally its first stage is in, and its clock the game's, unless the rally's file sets the number of rivals (3 to 89), their pace or a share of the clock (`[arcade]`, see [Rallies and cars](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level)).

### A rally of one to six stages

A rally of the mod's own stages may list 1 to 6 (`rallies/<id>.toml`). The menus show as many stages as it lists:
the stage choice's counter and heading, the rally page and the results. A single rally or a time trial in it ends
after its last stage, and the totals and places are over the stages it has. In the arcade the stages count back
from the last of six: the rally's last stage is raced like a level's sixth, so a rally of one stage is one race fought
from the back of the field up the whole field (a course a program builds climbs it stage by joined stage, below). Its
stage times are
kept as the six-stage rally's are (six tables of times, the unused ones empty and never shown); a rally changed to
another number of stages starts with fresh records.

### A rally whose course a program builds

The rally's stages are what the program builds the course from, so the menus show the rally as **one drive**
([Course builders](Program-course-builders)).

- In the stage choice it has one stage ("stage 1/1", the rally's name in place of a stage's).
- In the arcade it is a level of one race, fought from the back of the field. How high the player can climb follows
  the joined stage the car is in, as it follows the stage in a level of the game's: the level's six steps (15th,
  10th, 7th, 5th, 3rd, 1st place) are spread over the course's stages, joined stage k of n (counted from 0) taking
  step 5k / (n - 1), rounded down. Six stages have the level's steps; the first stage always has the 15th place and
  the last the first place; fewer stages skip steps (three: 15th, 7th, 1st), more repeat them (a stage that comes
  again is another joined stage). Crossing the next stage's start line lifts the cap to its step, and the next rival
  is put ahead as the player catches up. The race's log (`rc2k.log`) lists the steps.
- A stage of a mod has an arcade clock of its own: the numbers its `[arcade]` sets, or the base stage's pace over the length of each of the stage's own legs, so a 1.6 km stage with six splits is not given the time of a 20 km stage ([Mod stages](Mod-stages#the-arcade-clock-arcade)). The race's log (`var/logfile.txt`, `rc2k.log`) says the numbers it was given.
- The arcade's clock is one for the whole drive, each stage giving what it gives driven alone: at its start line
  its start time with its difficulty's extra time (a share of the stage's seconds, as the game gives a stage of its
  level: 0 to 25%), at each split its extension, and for the road from its finish to the next stage's start the
  road's length at the stage's rate. The time left carries on from stage to stage, so the difficulty's extra time
  of every stage adds up over the drive (on the connected rally's Isle of Man, 488 of the 3148 seconds). The
  rally's `clock` (or the drive's) scales the whole clock ([Rallies and cars](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level)).
- The build takes 10 to 40 seconds the first time, with the loading bar showing the program's progress.
- The program reads the game's stages **as they are raced**, with the edit lists of the mods in force applied; a mod
  that edits a stage of the rally changes the built course, its name is on the stage page, and switching it on or off
  builds the course again and gives it records of its own (its edit list is in the course's key).

The stage page says what the whole drive is:

| Row | Shows |
| --- | --- |
| Length | The built course's, once it was built in this run of the game; the stages' own lengths added up before that. |
| Time | The stages' times, with the roads' share at the stages' pace when the length is the course's. |
| Road surface | The stages' shares, weighted by their lengths. |
| Description | The rally file's `description`, or a line naming its stages; under it, when mods in force edit the stages, `Built with the edits of: <mod> (stages 41, 43)` ([Course builders](Program-course-builders#the-stages-as-they-will-be-raced)). |
| Best time, top speed | The drive's own records; "none" until a drive has been recorded. |
| Weather | The first stage's. |

### A rally of drives

A rally of six `[[drive]]`s is listed as a rally of the game's is: six stages, each a built course.

- The stage set decides the way each drive goes: forwards in the simulation, backwards in the arcade.
- The file lists the drives in the simulation's order. The arcade and the second stage set list them the
  other way round (the last drive is stage 1), as the game's own lists go through its rallies. A drive
  keeps its records, map and pictures wherever it is listed.
- The menus list a stage by the first of its stages (its record, pictures and weather), with the
  drive's name as its heading and its own length, time and road surfaces.
- The stage page shows the course's map: the tiles the program made for the whole course, fitted into the
  room the game's maps are drawn in, with the start and finish markers.
- The page asks for the course when the stage is chosen. The kept build is read; with none the course is
  built there (a panel says "the route is being built, one moment..."; Escape stops it) and kept, so the
  race starts from it.
- The built courses are kept in `var/cache/programs`: one for every course played, for as long as its mod is
  installed (some 400 MB for the whole connected rally, both ways). The folder may be deleted to get the room
  back; the courses are then built again when they are next played
  ([Course builders](Program-course-builders#the-kept-build) has the rule).
- The arcade has a level for each drive, named "<rally> <n>" ("Connected 1" to "Connected 6"), n counting
  in the arcade's order. Each level is one stage, the whole drive, driven backwards.
- The progress bar of a race shows a part between every two places the course times (start, splits, finish),
  whatever its sections. When the course times more places than the bar's 64 parts, the bar keeps each stage's
  start and finish and spreads the splits evenly over the rest.

## Records

### A mod's rallies

`var/mods/records.toml` keeps, for each rally of a mod, under its content id, and in it for each stage under
the stage's own key (below):

- the ten best times of each stage, in the four tables the stage pages and races use;
- each stage's record holders: the fastest (the arcade's) and the time trial's top speed, and apart from
  them its fastest in the rally run whole (a program's run of the rally as a section of a championship);
- the ten best arcade scores.

A stage's record holders are kept as the game keeps its own stages': a top speed that beats the holder's
(the game's own rule) makes the driver the holder, in the arcade (on a level of the rally), in the time
trial, and in the rally run whole; the single rally, as in the game, sets no holder. Until someone beats
them the holders are the made-up drivers the rally starts with. The holders show where the game shows its
own: the stage page before a race, the time trial's and the arcade's pages, and the info menu's Best times
(its first page, with both switches off, shows the stage's holder in the rally run whole). A file written
before the rally run whole kept its own holders is read as it is: the run's holders are then the stage's
own.

A rally's stage times are its own, shared by the single rally, the time trial and the arcade, and apart
from the game's records of the same stages. A stage the rally's file runs in another look or in rain or snow
([Rallies and cars](Mod-rallies-and-cars#a-stage-in-another-look-in-rain-or-in-snow)) counts there like any other: the
weather is the rally's own, the same for every driver. A race a program changed (its cars, its field, or a look or
weather of the program's) counts in no best times.

**A new version of a mod keeps the players' times of every stage it leaves alone.** Each stage's records are
kept under a key: a hash of all that decides what a time on that stage means.

| In a stage's key | Not in it |
| --- | --- |
| The stage's own files (`stages/<name>/`), or for a stage of the game the mod's changes to it (`srclvls/level<NN>/`) | The rally's other stages, and the order they are in |
| How the rally lists it: which stage, its way, its `look`, `rain` or `snow` | The rally's name and description; the stage's `name` and `description` |
| For a course a program builds: the builder and its files, the arguments, the rules of damage and tyres, and all the stages it is built from | The builder, for a rally's plain stages |
| What every race reads or a car may have: the mod's data tables, car and scenery models, its car files, any file the game does not know | Pictures, sounds, tunes, films, maps, language texts, menu models, the pictures a mod adds, interface programs |
| The values of the mod's settings that change play | The rally's arcade levels (`[arcade]`), which count for the arcade scores only |
| The same of the other mods in force that change play, where they reach the stage: a car or a table always, a change to a stage of the game only on that stage | A change another mod makes to a stage this one is not driven on |

(The network's "same mod" check and replays use the fingerprint of all the files that change play.)

- A stage may move in the rally, or the rally gain and lose stages: its times go with it.
- **A stage that changed starts with fresh made-up records**, as the game does at its first run. The log
  names the stages: `mods: no records of the rally sample_rally:mixed for its stages 2, 5 (what decides their
  times changed since any were kept): made up`.
- **The old times are put aside, not lost**, when a player has set one of them (made-up lists are not kept):
  the file keeps the last 36 such stages of a rally. Going back to the old version of the mod, to the old value
  of a setting, or to the other mods that were on brings them back.
- The ten arcade scores are of the whole rally: they start again when any of its stages or its `[arcade]`
  changed. The last 6 lists are put aside in the same way.
- A file written before each stage had its key is read: its records are those of the version of the mod they were
  set with, and keep to it.

**A drive** keeps one set of the four tables, the two holders and the ten scores for the whole drive. With
each best time of the time trial it keeps the time the drive had at every place the course times (the
starts, splits and finishes of its stages), so the time trial compares the car at each place with the ten
best drives. The times made up for a drive are its stages' made-up times added up. A rally of drives
keeps this for each of its stages; of its arcade levels the file keeps the scores of the first only.

The game's own `hst.dat` and options are never touched by a mod's rally. The file is written with the
game's other records.

### Seeing a mod's records

The info menu shows them. On **Best times**, the rally counter (the arrows by the rally's name) goes on
past the game's six rallies to each rally of the mods in force, and the stage counter follows the rally's
own stages (a rally of drives shows its drives); the two stage-set switches and the time trial / alternative
switch work as for the game's rallies, and the stage's ten times and its record holder are those the rally
keeps. On **Best scores**, the pages go on past the game's eleven with a page for each rally, named by it,
that shows the rally's ten best arcade scores (a rally of drives shows those of its first level, the
ones the file keeps), then a page for each group of the best scores a mod's championship keeps in the mod's own
`var/mods/<id>/best_scores.toml` ([Series best scores](Program-races#series-best-scores)). The keys and pad turn
pages and rallies as they do on the game's. A rally or a table is there only while its mod is in force; the game's own
entries and their order do not change.

### The game's own records

A mod **changes the game's own play** when it holds a behaviour file that is not a rally file, a file of
one of its own stages or a course builder: a car patch, a new car, a course, a table, an edit list, a model
of a car or of the scenery, an asset pack, any file the game does not know.

While such a mod is in force:

- Nothing is written into the game's own record files (`var/hst.dat` and the record tables of the
  options).
- The best times, scores, championship rally times and record holders are the **set's own**, kept in
  `var/mods/records.toml`: one `[[game]]` table for each set, a set being the mods in force that change play,
  in order, with their fingerprints.
- A set that was never played starts with made-up records. A mod whose behaviour files changed is another
  set. The log says so: `mods: no records of the game's own stages for the mods sample_car as they are
  now: made up`.
- The game's own records come back, as they were, when no such mod is in force.
- Codes of the save-code page carry the game's own records.

A mod that only adds rallies and stages, or changes looks and sounds, leaves the game's records in use.
The table of a time keeps the car that set it, a new car included.

### The file

`var/mods/records.toml` is text; it begins with `version = 1`, and a file of another version is refused, never read.
Each `[[rally]]` has its `[[rally.stage]]`s (or one `[rally.route]` for a built course), each with its key as
`fingerprint`; `[[rally.old]]` and `[[rally.old_scores]]` are the records put aside. A program older than those does
not read a file that has them. Its tables of bytes are `z:` and the base 64 of the deflated bytes, or `b:`
and the base 64 of the bytes when deflating would not make them shorter. One set of the game's records is
some 260 KB before packing. The file is written whole in one go, and kept with the web build's saves.

## Replays and saved games

A replay or a saved game made with mods keeps them: each mod with its id, its version, the
fingerprint of its behaviour files and the areas it has files in. For a mod with settings that change
play it keeps their values too. Nothing is kept of a race made with no mod, so those files are as they
always were.

**Which mods a replay keeps.** Only those whose files or settings decided its race, by what the race was
set up with:

- the stage it was driven on: a stage of a mod, or the game's stage with the mods' courses, edit lists, sections
  and pictures of it;
- the rally of a mod it was in;
- the course builder that built its course, and the stages that course is made of;
- the cars in it: a car a mod patches or adds;
- a look a program gave it;
- every mod whose files are read by every race: a replaced table, a model, a sound, a picture of the game (any
  file not known to belong to one of the above);
- every mod a kept mod needs (`depends`).

A setting reaches a race only through the files that bind it (a rally's `@id`, the files of a variant). So a mod
is not kept for its settings in a race that used none of those: the connected rally's `damage`, bound in its
own rally, does not reach a race on a game stage.

A mod that only adds what the race did not use (another stage, a rally the race was not in, a car nobody
drove) is not kept: changing it, switching it off or taking it away leaves the replay playable. A replay
of a race that needed no mod is the game's own file. The race's log says which mods it left out (`mods:
the replay keeps the mods the race needed; not these, ...`).

Each file of a mod belongs to one part:

| Files | Part | Kept when the race |
| --- | --- | --- |
| `stages/<name>/`, `stage_lines/<name>/` | the stage `<name>` | was driven on it, or on a course built from it |
| `rallies/<id>.toml` | the rally | was in it |
| `srclvls/levelNN/` (a course, edit list, sections, pictures) | the game's stage NN | was on it, on a course built from it, or in its look |
| `cars/NN.toml`, and the sounds and pictures it names | the game's car NN | had that car, or a car a mod made from it |
| `cars/<mod>/<car>.toml`, likewise | the car `<car>` of the mod `<mod>` | had it |
| `cars/<id>.toml` and the car's sounds and pictures | the added car | had it |
| `programs/`, `documents/`, `editor/` of a mod with a course builder | its course builder | was on a course it built |
| interface programs, `lang/`, `mod.toml`, files the game never opens | none | never |
| anything else | every race | always |

A **saved game** keeps every mod in force, as before: the races still to come of its championship are not
known yet, so no mod can be called unused.

- A replay or a saved game is played with **exactly its own mods**. The mods it was made with are switched
  in for it, even if they are off, in the order it has; the player's other mods are
  switched out. Afterwards the player's own list is back.
- A replay is watched with the menus as they are; only the files of the race change. A saved game's
  championship switches the menus too. A replay watched in a loaded championship gives the
  championship's mods back when it is left; the player's own list comes back with the championship's end.
- A mod the race used whose behaviour files differ here is **asked about**: "What this replay's race
  had is not all here as it was: My Mod 1.3.0 (version 1.3.0 here, with other files). Watch it anyway?"
  (the mod's name as its page shows it, its id when it is not installed; the question is in the
  player's language, the log keeps the English with the mod's id).
  On Yes it is switched in as it is now and the replay is watched; the cars' states the replay keeps every
  second put them right, but what they drive on may differ. It is **refused**, naming the mod and what it
  lacks, only when the stage the race was driven on or a car of the race is gone from the mod. A mod of
  looks only that is not installed is left out.
- **A built course stands for its program's files.** A race on a course a mod's program built keeps the
  course's hash and the rules it was driven under. When all the race used of the builder's mod is its
  course and its rally, the mod counts as the same whatever else of it changed (the joins of another
  region, the program itself, the game's program host), and the replay opens **without a question**: a
  kept build of that very course is played when one is here (`var/cache/programs`, whatever program or
  files made it; the checker: "the course the race was built on is kept here"), else the course is built
  again and its hash decides (the checker: "built again, its hash decides"). Only a course built that is
  not the recorded one (the joins or other hand work of that course changed since) is asked about when it
  is built ("the course My Mod builds is not the one the race was driven on"); on Yes it is told in the log
  and played. A replay older than the records of built courses has no hash: its changed builder is asked
  about as above.
- **A replay made before** replays kept only the mods their race needed keeps every mod that was in force.
  Each is weighed when it is watched: one that is installed (on, off or changed) and whose files now decide
  nothing the replay names is passed over, neither checked nor switched in, so editing a stage mod does not
  stop the replay of a race on another rally. One that is not installed, or refused by its checks, cannot be
  weighed: the player is asked as above ("my_mod 1.0.0 (not here)"), and on Yes it is watched without
  them; the replay's own checks (the built course's hash, the states its
  frames keep) then tell if it plays differently. A mod the replay's race used must still be as it was.
- The values of a mod's settings that change play are the replay's own while it is played. A value the
  installed mod does not allow refuses it, naming the mod and the setting.
- A replay made on a stage of a mod, or on a stage a mod's edit list changed, is played with that mod in
  force even if the player's list has another mod that edits the same stage: the other is switched out for
  the replay.
- A replay of a race on a built course plays a kept build of its course, or builds the course again and
  compares it ([Course builders](Program-course-builders#replays)).
- A replay of a race with a mod that changes play has the version `0x00020001`, so an older game refuses
  it. A saved game with one is written in this game's own format only.
- A race on a mod's rally or stage keeps the content id (`mod:rally`, `mod:stage`).
- The HUD pieces of mods are not in a replay. It is watched with the HUD of the mods that are on now.

**The checker.** The replay viewer's **mods** button opens it: "Unmodified", or each mod with its version,
looks or play (and which areas), whether this install has the same one (installed, on or off), the rally
of a mod it was made in, the values set for it (`set to blue = true for the replay`), and what is missing
or different; for an older replay, the mods left out as unused by its race ("decides nothing this race
used: left out") and those not here to be weighed.

The bytes are on [Replay files](Replay-files) and [Saved games](Saved-games).

## Network games

Network games keep their rule (and the "same mod" fingerprints theirs): a session is played with all the
host's mods that change play, since its races are not known when it is joined.

A network game is played with **the host's mods that change play**: the mods in force on the host with
files or settings that decide play, and the mods they need, in the host's order and with the host's
values of their settings. Mods of looks only stay each player's own and are never sent.

At the join, host and client compare:

| The client | What happens |
| --- | --- |
| has the mod with the same fingerprint (any version) | It is switched in for the session. |
| lacks the mod, or has it with other behaviour files | The host sends it **if the player agrees**: a notice names each mod with its version and size, and asks. Refusing is not joining. |
| has other mods that change play | They are switched off for the session. |

- What arrives is kept in `mods/.received/<host>/<id>/`, apart from the player's own mods, which are never
  touched. It is checked like any mod, its fingerprint must be the one the host offered, and it stands in
  the place of the player's mod of the same id for the session only. Its program does not get the data the player's
  own mod saved: it runs on an empty store of its own, gone with the session
  ([The program's own store](Program-interface#the-programs-own-store)).
- A mod received once is not sent again while the host's files are the same. The folders of the eight
  hosts used last (joined with their mods, or sent a mod) are kept.
- The host sends a mod once to a connection. A machine that asks for it again is told the host does not send it; a
  machine that joins again may ask again.
- The player's own set (list, order and values) comes back when the session ends, however it ends.
- The lobby shows the session's mods ("mods: a, b", or "no mods") above the players' table.
- The cars the session's mods add are in the network car choice, and the rallies come from the session's
  set.
- When the host chooses a stage of a mod, it tells the stage's content id. Each machine puts the mod's
  course, edit lists and sections in force for the race and takes them away after it.
- When the host chooses a rally whose course a mod's program builds (a [course builder](Program-course-builders)),
  it tells the course's order: the rally, which of its stages, the stages with their ways, the builder's arguments,
  the rules of play as the host's settings make them, the program's hash and the building mod's fingerprint. Every
  machine builds the course itself at the race's load (the kept build when it is the same) and tells the others the
  hash of what it built; the race starts only when every machine built the host's course, and is called off
  otherwise, everyone back in the lobby with the reason ([Network play](Network-play#a-course-a-mods-program-builds)).
- The files a builder reads of its mod (its `programs/` files, such as a road builder's join corrections) are files
  that change play: they are in the mod's fingerprint and are sent with it, so a player whose copy differs takes the
  host's for the session and keeps their own. A document kept in the player's store for a mod that is an archive
  (`var/mods/<id>/documents/`) counts as that mod's file in its place, as the game reads it: it is in the mod's
  fingerprint and sent with it. So the host races what it sees offline, and a joiner whose saved copy (or none)
  differs takes the host's mod for the session; the joiner's own saved files are left as they are.
- A machine with an older game is refused at the join, with the reason.

Limits, which hold whatever a host says:

| Limit | Value |
| --- | --- |
| Mods of a session | 16 |
| One mod | 32 MB and 2048 files |
| All mods from one host in one joining | 96 MB |
| A piece of a transfer | 32 KB |
| Machines a host sends to at a time | 2 |

A mod over the limits is not sent, and a machine that lacks it cannot join; the notice says so. A file's
name is checked as a mod's file names are, and nothing is written outside the host's folder. Pieces out of
order, past the size announced or for a mod not asked for end the transfer.

So a mod that changes play and is meant for network games should stay under 32 MB.

