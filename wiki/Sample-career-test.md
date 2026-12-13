# Sample: career test

*Category: [Modding](Modding)*

`career_test` is a small career built on the [interface programs'](Program-interface) API. It is a test, not a
game mode: it shows that the pieces a career needs work together, so that a modder can start from it. It is not
shipped with the game's sample mods (`mods/`): its source and its mod folder are in the repository's `tools/programs/career_test/`.

## What it shows

| A career needs | The API piece it uses |
| --- | --- |
| Money, a car and upgrades that stay between sessions | the program's [own store](Program-interface#the-programs-own-store) (`store_get`, `store_put`) |
| A way in | one entry, "Career", in the rally modes menu (`menu.entries` for `rally.modes`, `menu.pick` answered with `OpenPage`) |
| Screens | the program's own [pages](Program-interface#pages): home, garage, events, a question and the last race's results (`page.build`, `page.event`); the game asks for the page again after each change, so a figure follows the state |
| A whole rally with the car's upgrades, the damage it carries and a field of rivals | `StartRace` with the rally's id: power, grip and brakes [modifiers](Program-interface#start-state-modifiers-and-opponents), a start state, 1 to 7 rivals of a skill; the game runs the rally [as the championship does](Program-interface#a-whole-rally) |
| The fee, the prize, the damage | `race.started` (the fee at stage 1) and `rally.finished` with the race's token (the event's number): the final place and total, or why the rally ended early |
| The result on show | `rally.finished` answered with `OpenPage`: the results page is shown when the player is back from the rally |
| The cars and the events | the queries `Cars`, `Rallies` and `Stages` |

## Where it is, and how it plays

Switch the mod on (options, mods), then pick **Career** in the rally modes menu (main menu, start rally: it is the object
after the time trial). The career's pages open on the game's list screen with the mod's name under the title; Escape
closes a page, and the **< Back** buttons do the same. A line that is only told (money, the car, the condition) is
a fact: the moves pass it by, and a button or a list row that cannot be used is grey with its reason beside it.

1. **New career** (the first page, for a player who has none) gives 20000 to spend and no car.
2. **Garage**: buy one of the three cheapest cars of the game (a base price and more for the engine's bhp; a new car
   comes new, with no upgrades), and upgrade **power**, **grip** and **brakes** (3 levels each, 1000, 2000 and 3000;
   each level is 6 per cent of the car's figure, so at most 1180: the game takes any figure from 0 to 65535, [Interface programs](Program-interface#what-the-modifiers-do-from-low-to-high)).
3. **Events**: five whole rallies (the first five of the game's, every stage of each), each with an
   entry fee, 300 and 200 more at each, rivals that are 3 at the first, one more at each, and a skill that rises 15 at
   each (20 to 80). Raising the fee, the skill and the prize makes a calendar. The fee is paid when the rally's first stage
   starts. The game runs the rally: the stages in order, the **service** between them (the championship's own: the player
   repairs the car within the time it gives, so the program charges nothing for it), the stage results of the player and the
   rivals and the standings after each stage, and the end at the rally's own final standings (no season championship pages).
4. After the rally: the **prize** by the final place the game ranked the player at (five fees for a win, then three, two, one, none), the damage the car ended
   with kept for the next rally (it is the next rally's start state), and the page's lines (**Money**,
   **Condition**: what the repairs would cost, **Last race**). **Repair the car** (the body gauges) and **New tyres** are
   paid from the money and clear that part of the damage.
5. **Continue**: nothing to do; the store is read again when the page opens, so the career is where it was left.
   **Start a new career** asks first, and then clears the store.

The place is the game's: the rivals are the rally's drivers, and the final place is the player's by the rally's total among
their totals, told in `rally.finished` with the total. A rally left, retired from or crashed out of pays nothing (the stage
it ended at is on the results page). The program answers the rally's end with `OpenPage` for its **Results** page (the event,
the result, the prize, the repairs and the money): the game shows it, on top of the career's pages, when the player is back
from the rally, and **Back to the career** goes to the home page. The home page's **Last race** line keeps the result between
sessions; the results page is only for the session's last rally.

## The files

| File | Holds |
| --- | --- |
| `mods/career_test/mod.toml` | the manifest: one interface program, `api = 2`; its name and description are keys |
| `mods/career_test/lang/en.toml`, `pt.toml` | the program's words in English and Portuguese: the program sends `text:<key>` and the game puts the player's language in ([Mod texts](Mod-texts)) |
| `tools/programs/career_test/src/rules.rs` | the arithmetic (prices, modifiers, prizes, places, repair costs), pure, with tests |
| `tools/programs/career_test/src/career.rs` | the career in the store: one key for each part (`career`, `money`, `car`, `ups`, `damage`, `last`, `races`, `wins`) |
| `tools/programs/career_test/src/program.rs` | the entry, the pages, what a change on a page does, `StartRace` of a rally, the race events |
| `tools/programs/career_test/build.sh` | builds `mods/career_test/programs/career_test.wasm` (the game's pinned toolchain) |

It comes with the game's builds, in `mods/career_test` (`./build.sh` builds its program). To try it from the source:
`tools/programs/career_test/build.sh`, copy `mods/career_test` (with its `programs/`) to the game's `mods` folder, and
switch it on at options, mods, then pick Career in the rally modes menu. The career is saved in `var/mods/career_test/program.rc2m`; take that file away to
start from nothing.

## What it leaves out

No profiles (one career for the install), no championship points between rallies, no sponsors, no pictures; a car's mass and durability have no figure in the game to change, so the upgrades are the three that have.
