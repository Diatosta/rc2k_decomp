# career_test

A small career built on the interface programs' API: money, a car with upgrades, a calendar of five rallies with
fees and prizes, repairs. It is a test, not a game mode. It shows that the pieces a career needs work together.

## What the player sees

Switch the mod on, then pick **Career** in the rally modes menu. The pages are the program's own: home, garage,
events, a question, the repair page between stages and the results page. The player starts with 20000 to spend,
buys a car, upgrades its power, grip and brakes, enters a whole rally, and is paid a prize by the final place.
The damage the car ends with is kept for the next rally. The full walk-through is in
[Sample: career test](../../wiki/Sample-career-test.md).

## Structure

```
career_test/
  mod.toml                          the manifest: one interface program
  lang/en.toml, lang/pt.toml        the career's texts
  programs/career_test.wasm         the program (built, not kept in git)
tools/programs/career_test/
  Cargo.toml, build.sh              the crate and its build
  src/lib.rs                        the crate's root
  src/rules.rs                      the arithmetic: prices, prizes, places, repair costs (tests run on the host)
  src/career.rs                     the saved state, in the program's store
  src/program.rs                    the calls: menu, pages, races, events (WebAssembly only)
```

## How it works

**Handlers.** The program gives a function for eight events:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    handlers.menu_pick(entry_picked);
    handlers.page_build(build_page);
    handlers.page_event(page_changed);
    // The races the career started: `race_started` charges the entry fee, `rally_finished`
    // pays the prize, `rally_service` shows the career's own repair page.
    handlers.race_started(Races::Own, race_started);
    handlers.rally_finished(Races::Own, rally_finished);
    handlers.rally_service(Races::Own, rally_service);
    // The car choice screen the career opened was left: `car_picked` is told which car.
    handlers.car_picked(car_picked);
    Ok(handlers)
}
```

**The store.** `career.rs` keeps the player's money, car, upgrade levels, damage and last result with
`store_get`, `store_put` and `store_delete`, one key for each part. A value that does not read as it was written
is refused with its key's name, so a broken save is never quietly replaced.

**Starting a race.** When the player picks an event on the events page, the program answers the page event with `Action::StartRace`. The action carries a rally,
the car's upgrades as modifiers (power, grip and brakes), the damage of the last race as the start state, and
1 to 7 rivals with a skill. The game runs the rally as it runs the championship: the stages in order, the service
between them, the results.

**Paying.** `race.started` charges the fee at the first stage. `rally.finished` tells the final place and total,
or why the rally ended early, and the program pays the prize and stores the damage. It answers with an
`OpenPage` for its results page.

**The rules** (`rules.rs`) have no game in them: `START_MONEY`, `car_price`, the prize by place, the repair price
for each part. They are tested with `cargo test` on the host. To change a price, change a figure and rebuild.

## What it teaches

- What a mod with state needs: a store, pages to show it, and events that change it.
- How a mod starts a race, with a car's upgrades, a damage state and rivals, and hears how it ended.
- How to take over the service area between stages with a page of your own.
- Keeping rules apart from glue so the rules can be tested without the game.
- Game-wide concepts such as money and careers belong to a mod. The game only offers the generic pieces.

## Make your own

1. Set up the toolchain: `rustup toolchain install 1.100.0 --target wasm32-unknown-unknown`.
2. Start from a page ([widgets_gallery](../widgets_gallery/README.md)): one entry in the rally modes menu, one page.
3. Add a store key and show it as a `Fact` on the page. Change it with a `Button` and write it with `store_put`.
4. Add `Action::StartRace` for one rally. Give `handlers.rally_finished(Races::Own, f)` a function and read the result.
5. Put your arithmetic in a module with no game in it, with `#[test]`s.
6. Build: `tools/programs/career_test/build.sh` (for this mod), or `tools/programs/build_mods.sh` for all.
   Test the rules with `cd tools/programs/career_test && cargo test`.
7. Run through [Testing a mod](../../wiki/Testing-a-mod.md).

## Wiki

- [Sample: career test](../../wiki/Sample-career-test.md)
- [Interface programs](../../wiki/Program-interface.md): the store, pages, whole rallies, modifiers
- [Starting races, pages after them](../../wiki/Program-race-examples.md)
- [Mod programs](../../wiki/Mod-programs.md), [The API](../../wiki/Program-API.md)
- [Mod texts](../../wiki/Mod-texts.md)
