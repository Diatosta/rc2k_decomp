# widgets_gallery

An interface program with one page that shows every widget a program's page can draw. It is the reference to
look at beside the game's own pages.

## What the player sees

A menu entry "Widgets" in the rally modes menu (main menu, start rally). It opens a page of switches, choices,
numbers, sliders, buttons, a text entry, a question, a table, a list, a gauge and pictures. Each widget is labelled
with what it is. Three more pages hold the results layout, the two-column layout and a picture carousel.

## Structure

```
widgets_gallery/
  mod.toml                          the manifest: one interface program
  lang/en.toml                      every text of the page, as keys
  programs/gallery.png              a picture of the mod's own, shown on the pictures page
  programs/widgets_gallery.wasm     the program (built, not kept in git)
tools/programs/widgets_gallery/
  Cargo.toml, build.sh              the crate and its build
  src/lib.rs                        the crate's root
  src/program.rs                    the entry, the pick and the pages (WebAssembly only)
```

## How it works

The manifest has the program and nothing else. Its name and description are keys of the mod's texts:

```toml
name = "text:name"
description = "text:description"
default_language = "en"

[[programs]]
file = "programs/widgets_gallery.wasm"
api = 1
kind = "interface"
```

`init` gives the game four handlers, one function for each event:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // The rally modes menu asks `rally_modes_entries` for this mod's entry...
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // ...and the player's pick of it goes to `entry_picked`, which opens the gallery's page.
    handlers.menu_pick(entry_picked);
    // `build_page` gives a page's widgets each time the game shows it...
    handlers.page_build(build_page);
    // ...and `page_changed` is told when the player changes one.
    handlers.page_event(page_changed);
    Ok(handlers)
}
```

Each function is given its event's record and returns its answer; the crate does the rest.

1. `menu.entries` adds the entry "Widgets" to the rally modes menu (the label is `text:entry`).
2. `menu.pick` answers the player's pick with `Action::OpenPage(1)`.
3. `page.build` is asked for a page by its number and returns a `Page`: a title and a list of `Widget`s.
4. `page.event` is told what the player did (a toggle, a number, a button) with the widget's `token`, and the
   program changes its state. The game asks for the page again after each change, so the page follows the state.

A page is data, not drawing. The game lays it out in its own style under the mod's name. The program holds its
state in `thread_local` cells (the toggle, the laps, the slider and so on).

## What it teaches

- The menu entry, page build and page event are the three calls a page needs.
- Every widget has a `token`; the event says which token changed.
- A page is described, not drawn, so it looks like the rest of the game and works with keys and pads.
- A picture can come from the mod's own `programs/` folder, from a car's slideshow, a car's model or a stage's map.
- All the texts are keys, so the page can be translated by adding a `lang/` file.

## Make your own

1. Set up the toolchain as in [damage_hud](../damage_hud/README.md): `rustup toolchain install 1.100.0 --target wasm32-unknown-unknown`.
2. Copy `tools/programs/widgets_gallery/` to `tools/programs/my_page/` and rename the crate. Keep one widget,
   the `Button`, and its handler.
3. Make `mods/my_page/mod.toml` with a `[[programs]]` table. The path must be `programs/my_page.wasm`; the
   source folder's name and the file's name must be the same, since `build_mods.sh` looks for
   `tools/programs/<file name>/build.sh`.
4. Build: `tools/programs/my_page/build.sh`. For this mod: `tools/programs/widgets_gallery/build.sh`.
5. Switch the mod on and open Rally modes. A page with a mistake stops the program with the reason (the
   mods page and `rc2k.log` show it).

## Wiki

- [Interface programs, pages](../../wiki/Program-interface.md)
- [Mod programs](../../wiki/Mod-programs.md)
- [The API](../../wiki/Program-API.md)
- [Mod texts](../../wiki/Mod-texts.md)
