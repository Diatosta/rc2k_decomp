# Installing the game

*Category: [Getting started](Getting-started)*

The program, `rc2k`, is only the game's engine. The pictures, stages, cars, sounds and films
come from your own copy of *Rally Championship 2000*. The steps below put the two
together.

## What you need

- The files of the game's CD on your disk: the folder that holds the CD's `FILES` folder. A
  copy of the CD, or a download of it, both work.
- The program for your system: a build from the project's releases, or one you built yourself
  ([Building from source](Building-from-source)).

What each system needs to run the program is on [Platforms](Platforms).

### Which download, and where to read on

A release holds one zip per platform, and one for each mod ([The mods](#the-mods)):

| Platform | Zip | What is in it | Steps |
| --- | --- | --- | --- |
| Windows, 64 bits | `rc2k-windows-x64.zip` | `rc2k.exe`, `SDL3.dll` | [Installing from the CD's files](#installing-from-the-cds-files) |
| Linux | `rc2k-linux-x64.zip` | `rc2k` | [Installing from the CD's files](#installing-from-the-cds-files) |
| macOS | `rc2k-macos.zip` | `Rally Championship.app` | [Installing from the CD's files](#installing-from-the-cds-files), [The installer on macOS](#the-installer-on-macos) |
| Steam Deck | `rc2k-deck.zip` | `rc2k`, `rally.sh` | [Steam Deck](#steam-deck) |
| Anbernic RG34XXSP | `rc2k-handheld.zip` | `rc2k`, `Rally.sh`, `rally-image.png` | [Anbernic RG34XXSP (Knulli)](#anbernic-rg34xxsp-knulli) |
| Android | `rc2k-android.zip` | `rc2k-arm64.apk`, `rc2k-x86_64.apk` | [Android](Android#installing) |
| iPhone / iPad | `rc2k-ios.zip` | `Rally Championship.ipa`, unsigned | [iOS](iOS#installing) |
| Web | `rc2k-web.zip` | the page, `rc2k.js`, `rc2k.wasm`, `serve.py` | [Web](#web) |

The macOS and iOS builds are made only for stable releases (the main branch), not for the
experimental ones of other branches. `rc2k-linux-x64-debug.zip` and `rc2k-deck-debug.zip` hold
only the programs' symbols (`rc2k.debug`), for readable crash reports; a player does not need
them. There is no released 32-bit Windows program: build it yourself.

## Installing from the CD's files

1. Put the program into the folder that holds the CD's files:

   | System | Files to put there |
   | --- | --- |
   | Windows | `rc2k.exe`, `SDL3.dll` |
   | Linux | `rc2k` (`chmod +x rc2k` if it is not executable) |
   | macOS | `Rally Championship.app` |

2. Start it there. When the program finds itself among the CD's files with no installation, it
   opens the game's own installer.
3. Choose the language and the folder. The installer copies the game, and the program itself,
   into that folder, adds the menu entries and starts the installed copy.

The folder must be **new or empty**: removing the game later removes the whole folder. The folder page says so when it
is not. These are taken too, as only the game's own files are in them:

| Folder | What happens to it |
| --- | --- |
| An install that was cancelled, failed or was cut off | the new install goes over it |
| What "remove the game but keep the saved games" left | the saves, the settings and the mods stay and are used |
| macOS: the Application Support folder of a version that kept the game's files in the application, after that went to the Bin | the same |

An installed game is not installed over: [update it](#updating-the-game), or remove it first.

The installer is the 1999 game's, with a few things left out: there is no page for the kind of
installation (it is always the full one), no DirectX set-up and no registration. The whole list
is on [Differences from the original](Differences-from-the-original).

The program does not have to be among the CD's files. Started in a folder with no game data,
it opens a page that asks for the game's folder or a zip of it (pick one, or drop it on the
window); `--game-data <folder or zip>` names it on the command line. The game's folder may lie up
to three folders inside what is picked. What it finds decides
what happens next: the CD's files start the installer, an installed game is played where it
is ([Running and options](Running-and-options)). A zip is unpacked first (a page shows how
far it is); its layout and its limits (no zip of 4 GB or more, no password) are those of
[Android's zip](Android#the-zip).

### Where the game goes

| System | Folder offered |
| --- | --- |
| Windows | chosen on the installer's drive and folder pages |
| Linux | `$XDG_DATA_HOME/rally-championship` (usually `~/.local/share/rally-championship`) |
| macOS | `~/Library/Application Support/Rally Championship` (the game's files and what the game writes); the application itself is `/Applications/Rally Championship.app`, or `~/Applications/Rally Championship.app` when the user cannot write to `/Applications` |

### The menu entries

Three entries are made on Windows and Linux: "Rally", "Uninstall Rally" and "View Readme".
macOS has none: the installed application is the entry (see below).

| System | Where they are |
| --- | --- |
| Windows | shortcuts in the Start menu, in a group named "Rally Championship" |
| Linux | desktop entries in `~/.local/share/applications`, the game's with its icon |
| macOS | none; Launchpad and Finder list `Rally Championship.app` itself |

### The installer on macOS

The installer, run from its bundle `Rally Championship.app`:

1. Copies the bundle to `/Applications` (to `~/Applications` when that cannot be written).
   When it runs from one of these already, it stays as it is.
2. Puts the game's `files` in the folder chosen, `~/Library/Application Support/Rally Championship`.
3. Frees the copy of the quarantine mark, and registers it with Launch Services, so Launchpad shows it with the
   icon and the name "Rally Championship".
4. Opens it, and ends.

What the game writes (`var`, `savedata`, the logs) and the `mods` are in the same Application Support folder. The
application holds the program alone and is never written to, so it can be moved, replaced or removed like any other.
A program that does not run from a bundle installs as on Linux.

An application with the game's `files` in the folder beside it runs in that folder. When another folder is chosen
in the installer, the application is put into it, beside the game.

The folder field of the installer's folder page shows a path longer than the box by its end,
with "..." in place of the start.

## What an installed folder holds

| Path | What it is |
| --- | --- |
| `rc2k` / `rc2k.exe` and `SDL3.dll` / `Rally Championship.app` | the program |
| `files/` | the game's data, copied from the CD's `FILES` |
| `var/` | options, best times, the game's log, the installation's record |
| `savedata/` | saved games, saved replays, car set-ups, screenshots |
| `rc2k.log` | the program's log, written anew at each start |
| `rc2k.lock` | empty; the running program holds a lock on it, so that a second copy in the folder knows (`--allow-another` lets one start anyway) |

The program always works in the folder it is started in: it looks for `files` and `var` there.
The menu entries start it in the right folder.

## The mods

The mods are not in the platforms' zips and the installer does not bring any. A release has them in
zips of their own, the same for every platform:

| Zip | Holds |
| --- | --- |
| `connected.zip` | the connected rally |
| `rc2k_test_car.zip` | the Box Racer, a made-up car |
| `sample_mods.zip` | all the [sample mods](Sample-mods) for mod makers, a folder each |

To add the connected rally or the Box Racer:

1. Download the zip and leave it zipped, with its name.
2. In the game: options, mods, "add or remove", "add a mod", and pick the zip. On the handheld, iPhone and iPad, which
   have no such row, put the zip in the `mods` folder beside `files` and `var` and choose "look in the mods folder again".
3. Switch the mod on: a new mod is always off.

To add the samples, **unzip** `sample_mods.zip` into the game's `mods` folder (beside `files` and `var`; make it if it
is not there), so that `mods/sample_track/` and the others are folders in it, and start the game. You may keep only
the ones you want, but `sample_rally` and `championship_sample` need `sample_track`. More on [Mods](Mods).

`rc2k_blender-<version>.zip`, beside them, is not a mod: it is the add-on for making cars and models in Blender
([Installing the Blender extension](Adding-models-and-pictures#installing-the-blender-extension)).

## Using an existing installation of the original

An installed copy of the original game works without the installer. Put the program (and on
Windows `SDL3.dll`) into the folder that holds `files` and `var` and start it there. The
original's saved games, replays, best times and options are read as they are; see
[Options files](Options-files) for how the options are brought over.

## Updating the game

Close the game first. The saved games, the options and the mods stay.

| System | What to do |
| --- | --- |
| Windows | Copy the new `rc2k.exe` and `SDL3.dll` over the ones in the game's folder |
| Linux, Steam Deck | Copy the new `rc2k` over the one in the game's folder |
| macOS | Drag the new `Rally Championship.app` over the one in Applications. The first time, coming from the release of 28 December 2026 or an older one: [below](#updating-on-macos) |
| Anbernic RG34XXSP | [Its section](#anbernic-rg34xxsp-knulli) |
| iPhone, iPad | [Updating on iOS](iOS#updating) |

### Updating on macOS

The releases up to 28 December 2026 kept the game's files (`Contents/Resources/files`) inside the application, and
putting a newer application in its place deletes them. Such a game needs one more step, once:

1. Leave the old application where it is. Open the new `Rally Championship.app` from Downloads. It finds the old one
   and copies the game's files to `~/Library/Application Support/Rally Championship`, beside the saved games.
2. When the game's menu is there, close the game.
3. Drag the new application over the old one in Applications.

From then on, dragging the new application over the old one is all an update takes.

- `rc2k.log` in the Application Support folder says that the files were copied, or why they could not be. When they
  could not, the game plays them from the old application: do not replace that one.
- When the old application was replaced first, its files are gone: the program asks for the game, which is then
  [installed again](#installing-from-the-cds-files). The saved games, the options and the mods stay.
- An application kept in the game's folder, beside `files` and `var`, never held them: replace it.

## Removing the game

Use "Uninstall Rally". It starts the installed program with the switch `-u`, which asks
whether to remove everything, to remove the game but keep the saved games, or to cancel. The
menu entries are removed too.

On macOS, run `Rally Championship.app/Contents/MacOS/rc2k -u` in Terminal, which asks the same questions and removes
the application too. Or move `Rally Championship.app` to the Bin; the game's files, the saved games and the mods then
stay in `~/Library/Application Support/Rally Championship` until that folder is deleted.

**Remove everything** deletes the game's whole folder. An older version of the installer took a folder that already held
other files: if yours does, move them out first.

Only the installed copy can remove its own installation: run `rc2k -u` in the installed folder,
not from the CD's files.

## Moving or copying an installation

The installation's record is a file inside the game's folder (`var/install.cfg`, see
[Install records](Install-records)); nothing is written to the Windows registry. So an
installed folder can be moved, copied to another disk or to another machine, and it still
works. The menu entries are not moved with it: they keep pointing at the old place.

## Steam Deck

The Deck's build (`rc2k-deck.zip`, or `./build.sh deck`) is a Linux program made to run on
SteamOS 3: built against an older C library than the `linux` build and for the Deck's
processor. It holds `rc2k` and `rally.sh`, a small script that starts `rc2k` from the folder
the script is in. The steps are the Linux ones.

1. Switch to desktop mode (the Steam button, Power, Switch to Desktop).
2. Get the CD's files and the zip onto the Deck, and unzip `rc2k` and `rally.sh` into the
   folder that holds the CD's files. If they are not executable: `chmod +x rc2k rally.sh`.
3. Start `rc2k` there (from the file manager, or `./rc2k` in a terminal). The installer runs
   as on Linux and puts the game in `~/.local/share/rally-championship`, with menu entries in
   the desktop's application menu.
4. For gaming mode: the installer copies the program but not `rally.sh`, so copy `rally.sh`
   into the installed folder too. Then in Steam (desktop mode), Games, "Add a Non-Steam Game to
   My Library", Browse, and choose that `rally.sh`. The game then shows in the library in
   gaming mode.

An installed folder copied from a PC works as well: put `rc2k` and `rally.sh` into it and
add `rally.sh` to Steam the same way.

The Deck's controls are untested (the game reads the Deck's pad through SDL like any other, see
[Controllers](Controllers)). Network
play through Steam needs Valve's library beside the program, which the released zip does not
carry: take `libsteam_api.so` from the link on [Network play](Network-play) (no sign-in needed).

The same build runs on any x86-64 Linux with glibc 2.35 or later and a processor with AVX2,
so it is also the one for a Linux system too old for the `linux` build.

## Anbernic RG34XXSP (Knulli)

There is no installer step on the handheld: the device gets a folder that is already an
installed game. The build is `rc2k-handheld.zip` from a release, or `./build.sh handheld`
([Building from source](Building-from-source)). It runs on Knulli and on the device's stock
system; the paths below are Knulli's.

You need a PC and the device on the same network, reachable over SSH as `root`, and the
device's address.

1. Install the game on the PC first (above), so that you have an installed folder with
   `files`, `var` and `savedata`.
2. Copy the game's data, once. In the installed folder on the PC, with the device's address
   in place of `address`:

   ```sh
   tar cf - files var savedata | ssh root@address 'mkdir -p /userdata/roms/ports/rally; tar xf - -C /userdata/roms/ports/rally'
   ```

   "Cannot change ownership" messages from the SD card are harmless.
3. Copy the build. In the folder of the unzipped build (or `dist/handheld/`):

   ```sh
   scp rc2k root@address:/userdata/roms/ports/rally/
   scp Rally.sh root@address:/userdata/roms/ports/
   ssh root@address 'chmod +x /userdata/roms/ports/rally/rc2k /userdata/roms/ports/Rally.sh'
   ```

   `rc2k` goes into the game's folder, `Rally.sh` beside that folder: it is the entry the
   device's menu lists.
4. On the device: Ports, "Rally". If the entry is not listed, have the menu read its game
   lists again (or restart the device). MENU + START leaves the game.

`rally-image.png` is the entry's picture in the menu. It is optional, and putting it in by
hand means editing the ports folder's `gamelist.xml`; `./build.sh handheld --deploy` (from a
checkout, with `ANBERNIC_HOST` in `deploy.local`) copies all three files and does that edit.

To update, copy `rc2k` again (step 3). The saved games are in
`/userdata/roms/ports/rally/savedata`, the log in `/userdata/roms/ports/rally/rc2k.log`.

On the device's stock system the game's folder is `/mnt/mmc/Roms/APPS/rally`; `Rally.sh` names
Knulli's folder, so it has to be edited there. More for developers is in
`tools/anbernic/README.md` in the repository.

## Phones and tablets

Neither phone build has an installer: the app plays a game folder put into its own storage.

- **Android**: install the `.apk`, then give the app a zip of the game's folder. See
  [Android](Android#installing).
- **iPhone and iPad**: the `.ipa` is unsigned; sideload it with AltStore and your own Apple ID,
  then copy the game's folder in with the Files app. See [iOS](iOS#installing).

## Web

The web build is experimental. It is a page and the program as WebAssembly; it holds no game
data, and nothing you give it leaves your machine: the game's files are copied into the
browser's own storage for that page.

You need a desktop browser (it has not been checked on a phone), Python 3 to serve the page,
and the game's folder or a zip of it.

1. Unzip `rc2k-web.zip` (or build it: `./build.sh web`, the result is `dist/web/`).
2. In that folder run `python3 serve.py`. It serves the folder at `http://127.0.0.1:8000/`
   (`python3 serve.py <folder> <port>` for another folder or port) and sends the two headers
   the program's threads need. Opening `index.html` as a file does not work.
3. Open that address. The page takes the game's folder, or its zip (in one or several
   parts).
4. The CD's files start the game's installer, which installs into the browser's storage; start
   the page again afterwards. An installed game's folder is played as it is, with its saved
   games, best times and settings.

Mods: the mods page's "add a mod" row opens the browser's file dialog for a mod's zip, or takes a zip dropped on the
page first, checks it as a mod and keeps it in the page's storage with the game ([Mods](Mods#adding-and-removing-a-mod-from-the-page)).

The saved games live in the browser's storage, which a browser may clear. The link "Export or
import the saves and settings" on the start page (`saves.html`) saves them as a zip and takes
one back ([Platforms](Platforms)).

There is no network play in the web build.
