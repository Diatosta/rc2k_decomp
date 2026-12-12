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
| A race with the car's upgrades, the damage it carries and a field of rivals | `StartRace`: power, grip and brakes [modifiers](Program-interface#start-state-modifiers-and-opponents), a start state, 1 to 7 rivals of a skill |
| The fee, the prize, the damage | `race.started` and `race.finished` with the race's token (the event's number) |
| The result on show | `race.finished` answered with `OpenPage`: the results page is shown when the player is back from the race |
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
3. **Events**: five single stages (the first stage of five of the game's rallies, raced as a single rally), each with an
   entry fee, 300 and 200 more at each, rivals that are 3 at the first, one more at each, and a skill that rises 15 at
   each (20 to 80). Raising the fee, the skill and the prize makes a calendar. The fee is paid when the race starts.
4. After the race: the **prize** by place (five fees for a win, then three, two, one, none), the damage the car ended
   with kept for the next race (it is the next race's start state), and the page's lines (**Money**,
   **Condition**: what the repairs would cost, **Last race**). **Repair the car** (the body gauges) and **New tyres** are
   paid from the money and clear that part of the damage.
5. **Continue**: nothing to do; the store is read again when the page opens, so the career is where it was left.
   **Start a new career** asks first, and then clears the store.

The place is worked out by the program, not read from the game: the results of a race of one car say position 1, and
the rivals are not cars of the results, so the program ranks the player's time against its own field's times, made
from the stage's length (a query), the event's skill and the rival's number. A race left, retired or crashed out pays
nothing. The program answers the race's end with `OpenPage` for its **Results** page (the event, the result, the prize, the repairs and
the money): the game shows it, on top of the career's pages, when the player is back from the race, and **Back to the
career** goes to the home page. The home page's **Last race** line keeps the result between sessions; the results page
is only for the session's last race.

## The files

| File | Holds |
| --- | --- |
| `mods/career_test/mod.toml` | the manifest: one interface program, `api = 2`; its name and description are keys |
| `mods/career_test/lang/en.toml`, `pt.toml` | the program's words in English and Portuguese: the program sends `text:<key>` and the game puts the player's language in ([Mod texts](Mod-texts)) |
| `tools/programs/career_test/src/rules.rs` | the arithmetic (prices, modifiers, prizes, places, repair costs), pure, with tests |
| `tools/programs/career_test/src/career.rs` | the career in the store: one key for each part (`career`, `money`, `car`, `ups`, `damage`, `last`, `races`, `wins`) |
| `tools/programs/career_test/src/program.rs` | the entry, the pages, what a change on a page does, `StartRace`, the race events |
| `tools/programs/career_test/build.sh` | builds `mods/career_test/programs/career_test.wasm` (the game's pinned toolchain) |

It comes with the game's builds, in `mods/career_test` (`./build.sh` builds its program). To try it from the source:
`tools/programs/career_test/build.sh`, copy `mods/career_test` (with its `programs/`) to the game's `mods` folder, and
switch it on at options, mods, then pick Career in the rally modes menu. The career is saved in `var/mods/career_test/program.rc2m`; take that file away to
start from nothing.

## What it leaves out

No profiles (one career for the install), no championship, no service between stages, no sponsors, no pictures, no
standings; a car's mass and durability have no figure in the game to change, so the upgrades are the three that have.
