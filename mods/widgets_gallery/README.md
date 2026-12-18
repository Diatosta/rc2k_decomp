# widgets_gallery

A sample mod with one program: an entry in the rally modes menu that opens a page with every widget a program's
page can show. Look at it beside the game's own pages to see what each widget is.

## What the player sees

An entry "Widgets" in the rally modes menu (main menu, start rally). It opens a page with a switch, a choice, a
number, a text entry, a question, a slider, a table, a list and buttons, each labelled with what it is. Three
buttons open three more pages: a table laid out as the game's results, rows in two columns, and a carousel of
pictures. A fourth button opens a page whose two buttons show the game's own screens with the mod's words and
picture: the game's yes or no question, and the game's welcome screen with a picture of the mod's own. Each says
"mod: Widgets gallery" under its title, and the page then shows how it was closed ("Last answer"). A change made on
one page is kept while the game runs: the same switch, number and slider are on the page with two columns.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/widgets_gallery` into the game's `mods`
   folder. A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Widgets gallery" on.
3. Go to the rally modes menu (the main menu's start rally) and pick "Widgets".
4. Change a widget and press the buttons. The line "Times it was pressed" counts the presses of the button.
5. Press the four buttons that open the other pages, and go back with Escape.
6. On the page "Game screens", press the two buttons: answer the question (left and right turn the answer, Enter
   gives it), and leave the picture with Enter or Escape. The line "Last answer" says what the program was told.

## The files

```
mods/widgets_gallery/               the mod: what the game loads
  mod.toml                          the manifest: the mod's name and its one program
  lang/en.toml                      every text of the pages, by key
  programs/gallery.png              a picture of the mod's own, shown in the carousel
  programs/welcome.png              a picture of the mod's own, shown on the game's welcome screen
  programs/widgets_gallery.wasm     the program (built; not kept in git)
```

The program's source is `tools/programs/widgets_gallery/`. Its
[README](../../tools/programs/widgets_gallery/README.md) walks through the manifest and the code, function by
function, and says how to build it and how to start a mod like it.

## Wiki

- [Interface programs](../../wiki/modding/Program-interface.md): menus, pages and every widget
- [Mod programs](../../wiki/modding/Mod-programs.md)
- [The API](../../wiki/modding/Program-API.md)
- [Mod texts](../../wiki/modding/Mod-texts.md)
