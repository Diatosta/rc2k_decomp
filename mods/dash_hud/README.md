# dash_hud

A sample mod that replaces seven pieces of the game's own HUD with its own: the rev counter, the gear, the
map, the pause notice, the question to retire, the tyre change and the overview map. Its program draws pictures of
the mod, a picture it paints itself, a text in a font of the mod, shapes cut to a circle and the game's own words on
plates of its own.

## What the player sees

- **Rev counter** (bottom left): a dial whose scale is the car's own. A car whose engine tops at 7000 revs a
  minute has a dial to 7, one that tops at 8500 a dial to 9, and the red zone begins where that car's does. An
  orange needle turns over it.
- **Gear** (bottom left): the game's own gear frame, with the gear written in the mod's font.
- **Map** (bottom right): the road round the car as a white line, turned so that the car points up, the other
  cars as dots, inside the game's own map ring. The road runs on under the ring. The other players' cars (a
  split screen, a network race) have the colours the game's own map and progress bar give them; the
  computer's cars are blue.
- **Pause notice** (top centre): the game's words ("paused ...") on a dark plate with an amber edge. Seen when
  the race is paused (the window loses its focus).
- **Question to retire** (top centre): the game's question on a plate with a red edge. Seen after Escape in a race.
  The keys that answer it are the game's own, and the game's pictures of the controller's buttons are not drawn.
- **Tyre change** (the whole screen): when a wheel has come off and the car has stood still for a while, the
  roadside change: a dark screen, a tyre with a mark that turns once in half a second, a green target straight up
  and the four wheels of a small car with the one being changed lit. The time shows when the button is pressed.
- **Overview map** (the free quarter of three players' screen): the whole course as a white line, each car a
  square in its colour.
- The game's own pieces are not drawn while the mod's are on.

## How to try it

1. Build the programs (`tools/programs/build_mods.sh`) and copy `mods/dash_hud` into the game's `mods` folder. A
   built game (`./build.sh <target>`) has it already.
2. Start the game, go to options, mods, and switch "Dash HUD" on.
3. Start any race. The dial, gear and map are at the bottom of the screen. Press Escape for the question to retire
   (n goes back to the race), or take the window's focus away for the pause notice. A race of three players has the
   overview map in its fourth quarter.
4. Race again with another car: the dial has that car's scale and red zone.
5. To hide the computer's cars on the map: options, mods, Enter on "Dash HUD", and turn "Show the computer's
   cars on the map" off. The players' cars still show. The switch only changes the drawing: records, replays
   and network races are the same either way.
6. To switch one piece off: options, mods, Enter on "Dash HUD", HUD. Each piece has one row: who sees it.
   Switched off there, the game's own piece is back. The game's own switch for the rev counter, the car info or
   the map (the player's HUD options) switches the mod's piece too.

## The files

```
mods/dash_hud/              the mod: what the game loads
  mod.toml                  the manifest: a setting, the program and the seven HUD pieces
  programs/dial.png         the dial's face with no scale on it
  programs/needle.png       the needle
  programs/digits.ttf       a small font: the digits and a few letters
  programs/dash_hud.wasm    the program (built; not kept in git)
```

The program's source is `tools/programs/dash_hud/`. Its [README](../../tools/programs/dash_hud/README.md) walks
through the manifest and the code, function by function, and says how to build it, how the pictures and the
font are made and how to start a mod like it.

## Wiki

- [Interface programs, HUD pieces](../../wiki/modding/Program-interface.md): the inputs, the drawing commands, the
  pictures, the pieces of the game's HUD
- [The manifest](../../wiki/modding/Mod-manifest.md): `[[hud_pieces]]`
- [Settings and variants](../../wiki/modding/Mod-settings.md): `[[settings]]`, and reading one from a program
- [`damage_hud`](../damage_hud/README.md): a piece that adds to the HUD instead of replacing
