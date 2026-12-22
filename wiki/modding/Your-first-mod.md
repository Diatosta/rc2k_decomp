# Your first mod

*Category: [Modding](Modding)*

A mod that changes one picture, made with a text editor and a paint program, switched on and seen in the
game. Every other mod is this one with more files in it.

## 1. Find the `mods` folder

It is in the game's folder, beside `files` and `var`. Make it if it is not there.

| System | The game's folder | Putting a mod there |
| --- | --- | --- |
| Windows | the folder chosen at the installer | copy it, or the mods page's "add a mod" rows |
| Linux, Steam Deck | `~/.local/share/rally-championship` (or the folder the game was put in) | copy it, or the "add a mod" rows |
| macOS | `~/Library/Application Support/Rally Championship` | copy it, or the "add a mod" rows |
| Android | the app's own storage | the mods page's "add a mod" row, with a `.zip` |
| iOS | Files, On My iPhone, Rally Championship | copy a folder or a `.zip` into `mods` there, then "look in the mods folder again" |
| Handheld | the game's folder on the card | copy it, then "look in the mods folder again" |
| Web | the page's storage | the mods page's "add a mod" row, with a `.zip` |

The rows named here ("add a mod", "look in the mods folder again", "new mod") are on the mods page's second
screen: the button **add or remove**, between the page selector and "back".

A game built from the source has its `mods` folder filled with the [sample mods](Modding#the-sample-mods).

## 2. Make the folder and the manifest

A mod's folder is named by its id: lower-case letters, digits, `_` and `-`, at most 32 characters, and not a Windows device name such as `con` or `nul`.

```
mods/
  my_reskin/
    mod.toml
    files/
      a/
        TX0740.PCX
```

`mod.toml` says what the mod is. Four keys are needed:

<!-- example: manifest -->
```toml
id = "my_reskin"          # the folder's name
name = "My reskin"        # what the mods page shows
version = "1.0.0"         # three numbers
author = "Your name"
```

Every other key is on [mod.toml](Mod-manifest). A key the game does not know refuses the mod, so type them
as they are.

## 3. Put a file in the game's place

Under the mod's folder the tree is the game's own. The game's picture `files/a/TX0740.PCX` is replaced by the
mod's `files/a/TX0740.PCX`: the same path, with the mod's folder in front. Names are matched whatever their
case.

1. Copy `files/a/TX0740.PCX` out of the game's folder into `mods/my_reskin/files/a/`. It is the picture of
   the two small forest signs that stand at either side of the road some 15 m past the start line of the
   first stage of Wales (the first stage of the first rally).
2. Open the copy in a paint program, change it, and save it as a PCX of the same size.

Pure magenta (red 255, green 0, blue 255) is not a colour of a texture: it is the part that is see-through
(the signs' picture is magenta around the board). Paint with any other colour, or what was painted is not
seen ([Textures (PCX)](Textures-PCX#see-through-textures)).

The picture must be a PCX the game takes: 8 bits a pixel with a palette, or 24 bits. A picture the game
could not use refuses the whole mod, with the file's name and the reason
([the checks](Mod-folder#the-checks-of-pictures-sounds-and-models)).

A PNG works too, at any size and with its own transparency: save it as `files/a/TX0740.png` in the mod
([Replacement textures](Replacement-textures)).

## 4. Switch it on

1. Start the game. A mod found for the first time is listed **off**: a mod is never switched on by itself.
2. Open the options and their last item before "back": **mods**.
3. The row reads its place in the list and `My reskin` on the left and `1.0.0 - off` on the right (with more
   than ten mods, turn the pages with the page selector under the rows). Press Enter on it: `1.0.0 - on`.
   The change counts at once.
4. Start the first stage of Wales (a single rally, the first rally's first stage; from a command line
   `rc2k --stage 1-1`) and look at the two signs ahead of the car.

With the game already running, the row **look in the mods folder again** (under **add or remove**) finds a mod copied in
by hand, and reads a changed mod again. There is no watcher: after changing a file, choose that row or
start the game again.

If the row says `refused`, the reason is under the rows. [Why a mod is refused](Mod-refusals) lists every
reason and its cure.

## 5. See what the game made of it

The program's log, `rc2k.log` in the game's folder, has a line for the mods found at the start. The debug
window's Console tab (in a build with the debug window) lists each mod with its state, what it holds and
its fingerprint ([Testing a mod](Testing-a-mod)).

This mod holds one picture, which is a *look*: it does not change how the game plays. Its fingerprint is
the empty one, the game's records stay in use, and a replay made with it plays without it
([looks and behaviour](Mod-folder#looks-and-behaviour)).

## 6. Give it away

Zip the **contents** of the folder, so that `mod.toml` is at the zip's root, and name the zip by the id:
`my_reskin.zip`.

```
cd mods/my_reskin
zip -r ../../my_reskin.zip .
```

The zip is used as the folder is: put in `mods`, or picked with the mods page's "add a mod" row. Keep only
one of the two in `mods`: a folder and a zip of one id are both refused.
[Packaging and sharing](Packaging-a-mod) has the rest. Give away only what is yours: a changed copy of one
of the game's pictures is still the game's picture.

## Where to go next

- More files of the game's: [Replacing the game's files](Replacing-the-games-files).
- A switch on the mods page that chooses between two pictures: [Settings and variants](Mod-settings).
- A stage, a car, a rally: [Making a mod](Making-a-mod).
- A program: [Mod programs](Mod-programs).
