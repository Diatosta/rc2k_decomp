# widgets_gallery

A mod with one program: an entry in the rally modes menu that opens a page with every widget a program's page
can show. Look at it beside the game's own pages to see what each widget is.

## What the player sees

An entry "Widgets" in the rally modes menu (main menu, start rally). It opens a page with a switch, a choice, a
number, a text entry, a question, a slider, a table, a list and buttons, each labelled with what it is. Three
buttons open three more pages: a table laid out as the game's results, rows in two columns, and a carousel of
pictures.

## The files

```
mods/widgets_gallery/               the mod: what the game loads
  mod.toml                          the manifest: the mod's name and its one program
  lang/en.toml                      every text of the pages, by key
  programs/gallery.png              a picture of the mod's own, shown in the carousel
  programs/widgets_gallery.wasm     the program (built; not kept in git)
tools/programs/widgets_gallery/     the program's source
  Cargo.toml                        the crate: its name and its one dependency, the API crate rc2k_program
  src/lib.rs                        the whole program
```

## How it works

### The manifest

`mod.toml` names the program. The mod's name and description are keys of `lang/en.toml`:

```toml
id = "widgets_gallery"
name = "text:name"
description = "text:description"
default_language = "en"

[[programs]]
file = "programs/widgets_gallery.wasm"
api = 1
kind = "interface"
```

`kind = "interface"` is a program that adds to the game's menus, pages and HUD. `api = 1` is the version of the
API it was written for.

### The program, top to bottom

`src/lib.rs` is read from the top. It has five functions the game calls, and one for each page.

**1. `init`: which function the game calls for what.** The game calls `init` once, when it starts the program.
The answer is a `Handlers`, with one line for each event the program handles:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When one of my pages is to be shown, call `build_page` for its widgets."
    handlers.page_build(build_page);
    // "When the player changes a widget of one of my pages, call `page_changed`."
    handlers.page_event(page_changed);
    Ok(handlers)
}
```

Each of the four functions is right below `init`, in the same order. The last line of the file,
`rc2k_program::interface_program!(init);`, connects `init` to the game.

**2. `rally_modes_entries`: the menu entry.** The game calls it each time it builds the rally modes menu. The
answer adds one entry: its key (`gallery`, the program's own name for it) and its label (`text:entry`, a key of
`lang/en.toml`).

```rust
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new("gallery", "text:entry"));
    Ok(entries)
}
```

**3. `entry_picked`: the pick.** The game calls it when the player picks an entry of this program. The answer is
an `Action`, what the game does next: here, open the program's page number 1.

```rust
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenPage(WIDGETS_PAGE))
}
```

**4. `build_page`: the page.** The game calls it each time it is about to show a page of the program, with the
page's number (the one `OpenPage` named). The answer is a `Page`: a title and a list of `Widget`s from the top
of the screen down. `build_page` only picks the function of the page asked for; `widgets_page`, `results_page`,
`columns_page` and `pictures_page` are further down, each a plain list of widgets with a comment on each.

A page is described, not drawn: the game lays it out in its own style, and it works with keys, pads and the
mouse as the game's own pages do. A widget the player can change has a `token`, a number the program chooses:

```rust
Widget::Toggle {
    token: TOGGLE,
    label: "text:toggle".into(),
    on: ON.get(),
},
```

**5. `page_changed`: a change.** The game calls it when the player changes a widget or presses a button, with
the widget's token and its new value. The program keeps the value and answers what happens next:

```rust
match (change.token, change.value) {
    (TOGGLE, PageValue::Bool(on)) => ON.set(on),
    ...
    (OPEN_RESULTS, PageValue::None) => return Ok(Action::OpenPage(RESULTS_PAGE)),
    ...
}
Ok(Action::Nothing)
```

After `Action::Nothing` the game calls `build_page` again for the same page, which reads the new value back:
that is how the page follows the change.

### Where the values are kept

The program is started once and stays in memory while the mod is on, so its statics keep their values between
the game's calls. The gallery keeps what its widgets show in `thread_local!` cells near the top of the file
(`ON`, `CHOSEN`, `LAPS`, ...). They start again each time the game starts; what must be there the next day goes
in the program's store ([career_test](../career_test/README.md)).

### The texts

Every label is a key: `"text:toggle"` is shown as the words `toggle = "..."` has in `lang/en.toml`, or in the
file of the player's language when the mod has one. Add `lang/pt.toml` with the same keys to translate the
page.

## Building this sample

The sample is part of the game's repository: its `Cargo.toml` names the API crate by its path, and
`tools/programs/build_mods.sh` builds it with the other samples and copies it to
`mods/widgets_gallery/programs/widgets_gallery.wasm`. Then copy `mods/widgets_gallery` into the game's `mods`
folder (a built game has it already), switch it on at options, mods, and open the rally modes.

## Make your own

1. In the game's folder run `rc2k --new-mod my_page --mod-name "My page" --program`. It makes the mod
   (`mods/my_page/`) and a Rust project for its program (`mod_sources/my_page/`).
2. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
3. The new program draws a line of HUD. To make it a page instead, replace the handler in its `init` with the
   four of this sample (`menu_entries`, `menu_pick`, `page_build`, `page_event`) and copy the four functions
   with one widget, the `Button`. Take the `[[hud_pieces]]` table out of the mod's `mod.toml`.
4. Run the build script again. A page the game does not take stops the program with the reason, on the mods
   page and in `rc2k.log`.

## Wiki

- [Interface programs](../../wiki/Program-interface.md): menus, pages and every widget
- [Mod programs](../../wiki/Mod-programs.md)
- [The API](../../wiki/Program-API.md)
- [Mod texts](../../wiki/Mod-texts.md)
