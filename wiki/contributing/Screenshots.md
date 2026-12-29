# Screenshots

*Category: [Data formats](Data-formats)*

The game can save what is on the screen as a picture. All of its screenshots are PNG files with
24-bit colour, written by one routine. (The original wrote PCX files with the same names; this
program writes PNG, which any picture program opens. The original's `.pcx` screenshots stay where they are and are not
counted.) Reading PCX files in general (textures, fonts): [Textures (PCX)](Textures-PCX).

## Where the files are

| File | Made by |
| --- | --- |
| `savedata/snapshot/NNN.png` | The screenshot key (numeric keypad 0), in the menus, in a race and in the replay viewer, only when `screensnapshot=1` is set in `var/ral.cfg` (see [Settings files](Settings-files)); and the replay viewer's snapshot button. |
| `rpl/NNNNNN.png` | The replay viewer's picture sequence: one file for each picture drawn while it is switched on (a developers' feature; its keys work only with `wrreplayenable=1` in `var/ral.cfg`). |

`NNN` is a three-digit number. Each picture, the key's or the viewer's, takes the number one past
the highest already in the folder, so no picture is written over, whichever session took it.
Once `999.png` exists a picture takes the lowest number that is free, and with all thousand there none is written (a notice says so). The first picture in an empty folder is `001.png`. The folder is made with the first picture when it is
not there. (The original put the key's pictures in the game's folder and counted them from `001`
at each start, writing over the last session's; pictures already in the game's folder stay where
they are.)

In the web build every screenshot is also downloaded by the browser, under the file's name
(`NNN.png`), because the files in the browser's own storage are out of the player's reach.

The picture has the size of the screen mode the game is drawing in at that moment (640 × 480,
for example).

## On a phone

On iOS and Android a screenshot (the key's and the replay viewer's snapshot button; not the
replay's picture sequence) is also put into the phone's photo library once it is written, into an
album named "Rally Championship", so the Photos or Gallery app shows them together.

- iOS: the album is made through the Photos framework the first time and every later picture
  joins it. That needs the read-write photo permission, asked the first time (in English or
  Portuguese by the phone's language). If it is refused, or the framework fails, the picture goes
  into the camera roll with the add-only permission.
- Android (10 and later): the picture is inserted into the media store under Pictures / Rally
  Championship, a folder the Gallery and Google Photos list as the album of that name. Older
  versions skip it.

The outcome is a line in the log; a failure never stops the game. Code:
`rc2k_platform/src/ffi/photo_library.rs`, `tools/android/app/java/org/rc2k/rally/Photos.java`,
`tools/ios/*.lproj/InfoPlist.strings`.

## The file

A PNG file of the screen's size, 8 bits for each of red, green and blue (colour type 2), no
alpha, no interlacing, every row stored unfiltered, the pixels deflated in one `IDAT` chunk
(`rc2k_core/src/gfx/png_write.rs`, with tests). There is no palette: the three colours of every
pixel are stored. The pixels are the ones the game's pixel conversion gives for the screen's
format, as the original's were (a 16-bit screen mode keeps the 5-6-5 rounding). The numbered pictures of a
replay render with no `ffmpeg` (see [Running and options](Running-and-options)) use the same writer with its
Sub row filter and a faster deflate level.

Code: `src/gfx/take_screenshot.rs`, `src/gfx/write_screen_pcx.rs`, `src/gfx/shots.rs`,
`rc2k_core/src/gfx/png_write.rs`,
`src/menu/replay_viewer/snapshot.rs`,
`src/race/replay_screenshot.rs`.
