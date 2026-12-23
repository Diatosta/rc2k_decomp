# championship_sample

A sample mod with one program: a championship of three rallies of the mod's own, run as the game runs its
own championship and on the game's own screens. The rallies, their stages and service areas, the points and
the pictures are the mod's; the screens, the drivers, the service, the results and the tables are the game's.

## What the player sees

An entry "Sample championship" in the rally modes menu ("Continue (names) (n/3)" while a championship is in
progress), and on the mod's own page of the Mods list "New championship", and "Continue" and "Forget" for each
group of players with a championship in progress.

1. The game's players screen asks how many race, one to four; then the game's car choice opens with the A5 cars
   only, once for each player ("player two chooses car"). With more than one player, the players drive each stage
   in turn, as in the game's own championship of two, three or four players, or, chosen on the split screen
   items, all at once on one split screen (two, three or four players), each time counted as in turn.
2. The championship's welcome picture (the mod's) with its speech, then the first rally's welcome picture with
   the co-driver's words naming the rally (the mod's own sounds, spoken by espeak-ng, in English).
3. For each rally, as in the game's championship: the rally's stage details (its stages and service areas,
   with the times of day), the next stage's page, the service area with the time the mod gives it, the stage,
   the class and overall results of the stage, from the second stage on the class and overall standings of
   the rally, and the review menu (replays, options, the leaderboards).
4. After each rally: the class and overall championship tables, with the mod's rally logos over the columns
   and the game's points (20 for the winner down to 1), the finish ramp when the player won the rally, and the
   review menu, whose "continue championship" goes on with the next rally.
5. After the last rally: the finish ramp when the player leads the championship, and the end review. The
   players' points go into the mod's own best scores (`var/mods/championship_sample/best_scores.toml`, never the
   game's), which the info menu's Best scores screen shows after the game's pages: a page for the A5 class and one
   for the overall. When a player got into the table, the championship's end shows those pages, the new entry
   marked, as the game's championship end shows its own best scores.

The field is the game's own championship drivers of every class, A8 to A5; the players race in A5. The car is
repaired at the start of each rally; within a rally the damage stays from stage to stage, and the service
area's rules (the time allowed, the penalty for going over) are the game's.

Where the game's championship saves (before a service, at the end of each rally, and the review's "save
rally"), the program keeps the championship for its players (at most three championships). The rally modes
menu's entry then reads "Continue (names) (n/3)" and goes on from that point; the Mods page goes on with any of
them, or starts a new one; and the load screen (the main menu's floppy) gets a Mods page after its Auto page, a
row for each championship kept ("Ana & Rui (2/3)"), whose panel shows the rally and stage, the date kept and the
players' flags, names, cars and places, as the game's rows do; Enter goes on with it. A championship that is finished is let go.

The stages are a mix: the game's own (Clocaenog, Penmachno, Langton, two Scottish stages) and the sample
track's "Flat Sample", forwards and backwards. The mod depends on `sample_track`, which must be switched on.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/championship_sample` and
   `mods/sample_track` into the game's `mods` folder. A built game (`./build.sh <target>`) has them already.
2. Start the game, go to options, mods, and switch "Sample track" and "Sample championship" on.
3. Go to the rally modes menu (the main menu's start rally) and pick "Sample championship".
4. Choose how many players, then a car for each. The championship starts.
5. Leave from a review menu ("main menu", then "yes") after a service or a rally's end; the rally modes
   menu's entry then reads "Continue ...". On the load screen, step the page past "Auto" to "Mods" and pick
   the championship's row to go on with it.

## The files

```
mods/championship_sample/                 the mod: what the game loads
  mod.toml                                the manifest: its name, its dependency on sample_track, its program
  lang/en.toml, lang/pt.toml              the menu entries, the car choice's title, the rallies' names
  programs/championship.toml              the championship: rallies, stages, services, points, classes, pictures
  programs/welcome.png                    the championship's welcome picture (800 by 600)
  programs/<rally>_welcome.png            each rally's welcome picture (800 by 600)
  programs/<rally>_logo.png               each rally's logo in the championship tables (48 by 96)
  programs/welcome_speech.wav             the speech on the championship's welcome (mono, 16 bits)
  programs/<rally>_speech.wav             the speech on each rally's welcome
  programs/championship_sample.wasm       the program (built; not kept in git)
```

`programs/championship.toml` is the file to change for a championship of your own: its comments say what
each key is. A stage is named by its id: `game:0` to `game:35` are the game's (six for each of its rallies,
in order), `sample_track:flat` the sample track's.

The program's source is `tools/programs/championship_sample/`. Its
[README](../../tools/programs/championship_sample/README.md) walks through the code.

## Wiki

- [Sample mods](../../wiki/modding/Sample-mods.md)
- [Interface programs](../../wiki/modding/Program-interface.md): "A series of rallies"
- [Starting races, pages after them](../../wiki/modding/Program-race-examples.md): "A championship of your own"
- [Mod texts](../../wiki/modding/Mod-texts.md)
