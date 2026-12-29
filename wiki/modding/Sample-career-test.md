# Sample: career test

*Category: [Modding](Modding)*

`career_test` is a small career built on the [interface programs'](Program-interface) API, to copy from. It is not
balanced as a game mode. The game has no money and no career: the mod keeps them in its own store. Its mod folder is `mods/career_test` and its
source is in the repository's `tools/programs/career_test/`; the `README.md` there walks through it.

## The pieces it uses

| A career needs | The API piece it uses |
| --- | --- |
| Money, a car and upgrades that stay between sessions | the program's [own store](Program-interface#the-programs-own-store) (`store_get`, `store_put`) |
| A way in | one entry, "Career", in the rally modes menu (`menu.entries` for `rally.modes`, `menu.pick` answered with `OpenPage`) |
| Screens | the program's own [pages](Program-pages#pages): home, garage, events, a question, the last race's results and the repair page (`page.build`, `page.event`); the game asks for the page again after each change, so a figure follows the state |
| A whole rally with the car's upgrades, the damage it carries and a field of rivals | `StartRace` with the rally's id: power, grip and brakes [modifiers](Program-races#start-state-modifiers-and-opponents), a start state, 1 to 7 rivals of a skill; the game runs the rally [as the championship does](Program-races#a-whole-rally) |
| The fee, the prize, the damage | `race.started` (the fee at stage 1) and `rally.finished` with the race's token (the event's number): the final place and total, or why the rally ended early |
| The result on show | `rally.finished` answered with `OpenPage`: the results page is shown when the player is back from the rally |
| The cars and the events | the queries `Cars` and `Rallies` (once), and `ServiceTable` for the car's repair times |

## Where it is, and how it plays

Switch the mod on (options, mods), then pick **Career** in the rally modes menu (main menu, start rally: it is the object
after the time trial). The career's pages open on the game's list screen with the mod's name under the title; Escape
closes a page, and the **< Back** buttons do the same. A line that only tells something (money, the car, the condition)
cannot be chosen: the up and down keys skip it. A button or a list row that cannot be used is grey with its reason beside it.

1. **New career** (the first page, for a player who has none) gives 20000 to spend and no car.
2. **Garage**: buy one of eight of the game's cars, spread from the weakest to the strongest (a base price and more for the engine's bhp; a new car
   comes new, with no upgrades), and upgrade **power**, **grip** and **brakes** (3 levels each, 1000, 2000 and 3000;
   each level is 6 per cent of the car's figure, so at most 1180: the game takes any figure from 0 to 65535, [Program races](Program-races#what-the-modifiers-do-from-low-to-high)).
3. **Events**: five whole rallies (the first five of the game's, every stage of each), each with an
   entry fee, 300 and 200 more at each, rivals that are 3 at the first, one more at each, and a skill that rises 15 at
   each (20 to 80). Raising the fee, the skill and the prize makes a calendar. The fee is paid when the rally's first stage
   starts. The game runs the rally: the stages in order, the **service** between them (a page of the program's own, below:
   not the game's service area), the stage results of the player and the
   rivals and the standings after each stage, and the end at the rally's own final standings (no season championship pages).
   The second event is run in the **rain**, the third at **night** (the look of the game's stage 31) and the fourth in
   **snow** (the look of stage 44, with snow falling), every stage of the rally: the event's row says it before the rally's
   name ("Rain: Pirelli International Rally"), and so does the game's stage page before each stage, in place of the stage's own weather. The
   weather is the race's `environment` ([Program race examples](Program-race-examples)). It changes what the stages look and sound
   like, not how the car drives, and keeps the rally's times out of the game's best times.
4. After the rally: the **prize** by the final place the game ranked the player at (five fees for a win, then three, two, one, none; nothing for a rally that [does not count](Program-races#races-that-do-not-count), and the results page says so), the damage the car ended
   with kept for the next rally (it is the next rally's start state), and the page's lines (**Money**,
   **Condition**: what the repairs would cost, **Last race**). **Repair the car** opens the repair page (below).
   **The service between the stages** is the program's repair page (`rally.service`, [Program races](Program-races#a-whole-rally)):
   the stages done, the money, the time left (the game's own service time: 40:00 before the rally, 15:00 between stages) and the
   **penalty** (10 seconds for each minute begun over the time, as the game's service area charges it, added to the next stage's
   time; it builds up on the page as work is chosen, and each row shows the penalty it would add before it is chosen). **Repair all
   that fit** does the most damaged first within the free time; one row for each damaged part (engine, body, exhaust, electrics,
   turbo, lights, cooling, steering, clutch, suspension, differential, brakes, gearbox, tyres) with its damage, the time the game's
   service area would take and its price; a row that does not fit the money or goes past the time and its overrun is grey with
   the reason. The money, the time left and the penalty stay at the top of every screen of the page. Under the parts the **setups**, each
   with the time and the price of its change beside its name as the part rows have them: the gear ratio (a number row, 0 to 4), the
   tyre (a choice: the setting's name with the tyre's name on the right), and ride height, suspension stiffness, brake balance and
   steering sensitivity as sliders (the bars of the game's own service area; left and right move them, 0 to 100), which cost the game's time for their change (the gear ratio's is
   the gearbox's, the tyre's the tyres'; brake balance and steering are free) and the career's price once the setup is other than
   the service found it (150, 200, 100, 100, 0, 0: `SETUP_PRICE`, shown with the time), given back when it is put back. The price of a part is its
   damage points times the part's price per point, the table `REPAIR_PRICE_PER_POINT` in
   `tools/programs/career_test/src/rules.rs` (engine 6, body 4, exhaust 2, electrics 3, turbo 5, lights 1, cooling 3, steering 2,
   clutch 4, suspension 3, differential 5, brakes 3, gearbox 6, tyres 3): change a figure and build the program.
   **Repair the car** on the home page opens the same page between rallies (no stage to carry a penalty, so no setups and no
   overrun): the time is **2400 seconds, the 40 minutes of the first service of the game's rallies** (`GARAGE_SECONDS`; the
   between-stages service of 15 minutes is too short for a car that has run a whole rally), the times are the car's own table's
   (`ServiceTable` query: the game's figures by the damage) and the parts' wear is mapped from the career's stored 51 gauges
   by `part_damages`; repairing a part clears all of its gauges. The gauges that belong to no part (failed, brake fade, dampers'
   wear, heats) are left as they are, as the game does not keep them from a race to the next.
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
| `mods/career_test/mod.toml` | the manifest: one interface program, `api = 1`; its name and description are keys |
| `mods/career_test/lang/en.toml`, `pt.toml` | the program's words in English and Portuguese: the program sends `text:<key>` and the game puts the player's language in ([Mod texts](Mod-texts)) |
| `tools/programs/career_test/src/rules.rs` | the arithmetic (prices, modifiers, prizes, places, repair costs, the service's prices per part and what a repair or "repair all" does with the money and time), pure, with tests |
| `tools/programs/career_test/src/career.rs` | the career in the store: one key for each part (`career`, `money`, `car`, `ups`, `damage`, `last`, `races`, `wins`) |
| `tools/programs/career_test/src/lib.rs` | `init` and the eight functions the game calls: the entry, the pick, `build_page`, `page_changed` (a purchase, `StartRace` of a rally), the dealer's answer, the race events |
| `tools/programs/career_test/src/pages.rs` | the pages: one function for each, a list of widgets |
| `tools/programs/career_test/src/service.rs` | the repair page's state: the service between stages and the garage's |
| `tools/programs/career_test/src/catalog.rs` | the game's cars and rallies, asked of the game once |

A release has it in `sample_mods.zip` (unzip that into the game's `mods` folder); a build of your own has it in `mods/career_test` (`./build.sh` builds its program). To try it from the source:
`tools/programs/build_mods.sh`, copy `mods/career_test` (with its `programs/`) to the game's `mods` folder, and
switch it on at options, mods, then pick Career in the rally modes menu. The career is saved in `var/mods/career_test/store.rc2m`; take that file away to
start from nothing.

## What it leaves out

No profiles (one career for the install), no championship points between rallies, no sponsors, no pictures; a car's mass has no figure in the game to change, and its durability (`Modifiers::durability`, how well it stands wear and hits) is left as it is, so the upgrades are power, grip and brakes.
