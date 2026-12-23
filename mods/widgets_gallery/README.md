# widgets_gallery

A sample mod with one program: an entry in the rally modes menu that opens a page with every widget a program's
page can show. Look at it beside the game's own pages to see what each widget is.

## What the player sees

An entry "Widgets" in the rally modes menu (main menu, start rally). It opens a page with a switch, a choice, a
number, a text entry, a question, a slider, a table, a list and buttons, each labelled with what it is. Three
buttons open three more pages: a table laid out as the game's results, rows in two columns, and a carousel of
pictures. A fourth button opens a page whose buttons show the game's own screens with the mod's words, picture and
offer: the game's yes or no question, the game's welcome screen with a picture of the mod's own, the single rally's
choice of players offering two to four, the rally modes menu's ring with five objects of the mod's (one of them
locked), the stage choice with two of the game's rallies, the page before a stage with the mod's own words over
one of the game's stages, the same page turning through three stages, the itinerary of a rally of the mod's own, and
the results table of that rally (fifteen drivers, the player's row marked, opened on its page of ten), the
same table as the mod's standings (a points column of the mod's own in the place of the gaps), the
player's result page after that rally's stage (time and top speed), the arcade's banner with the mod's words (two lines), and
the results of three players of that stage (as the time trial's, and with a points column of the mod's own), and
the time trial's best times with the mod's own list (the player's time marked), the championship's best scores
with the mod's own list (the player's new score marked), and the single rally's review menu: "Drive a stage" starts
a time trial of the game's stage 41, and the review after it offers "Drive it again" (the stage again), the game's
replay and options items (acting on that race) and "Back to the gallery"; the second review button has no next item.
The last button reads the game's own best times of its stage 41 (the time trial's) with a query and shows them on
the best times page.
Each says "mod: Widgets gallery" under its title (at the top left on the stage choice, the stage pages, the
itinerary and the result pages), and
the page then shows how it was closed ("Last answer": the answer, the number of players, the ring's item, or the
stage by its number and way). A change made on
one page is kept while the game runs: the same switch, number and slider are on the page with two columns.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/widgets_gallery` into the game's `mods`
   folder. A built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Widgets gallery" on.
3. Go to the rally modes menu (the main menu's start rally) and pick "Widgets".
4. Change a widget and press the buttons. The line "Times it was pressed" counts the presses of the button.
5. Press the four buttons that open the other pages, and go back with Escape.
6. On the page "Game screens", press the buttons: answer the question (left and right turn the answer, Enter
   gives it), leave the picture with Enter or Escape, take a number of players, an item of the ring (the locked
   stopwatch plays the "closed" sound) and a stage (left and right on the rally row turn between the two rallies);
   on the turned stage page, left and right turn the stage; on the results table, Down then left and right turn
   its pages; leave the stage pages, the itinerary and the results table with Enter or Escape. The line "Last answer" says what the program was told.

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
