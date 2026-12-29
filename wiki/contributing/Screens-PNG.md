# Screens (PNG)

*Category: [Data formats](Data-formats)*

The menus' backgrounds and information pages are PNG files. The game reads them with a small
PNG decoder of its own, which handles only the kind of PNG its files are, so a
replacement picture must be of that kind.

PNG's own numbers are big-endian (most significant byte first), unlike the game's other
files.

## Where the files are

| Folder | What is in it |
| --- | --- |
| `files/g/graphics/screens/` | The menu screens' backgrounds, 800 × 600. |
| `files/g/graphics/screens/maps/` | The stage maps shown before a stage, 401 × 502. |
| `files/g/graphics/screens/cspecs/` | The cars' specification pages, 800 × 600. |
| `files/g/slides/` | The cars' slideshow pictures, 640 × 480 (a few are narrower). |

If a `.png` named by the game does not exist, the same name with `.pcx` is tried (see
[Textures and pictures (PCX)](Textures-PCX)). A file that exists is taken in one of two ways:

- Its head is not a PNG's the game takes (the signature, an `IHDR` of 13 bytes, 800 × 600 at most,
  not interlaced, a file of 128 bytes or more): it is tried as a PCX.
- Its head is good and the rest is refused (16 bits a sample, alpha, a width of 1, a filter
  above 4, data that does not unpack): it is not tried as a PCX. The picture is shown as
  missing, with one notice and the line `gfx: the picture <name> cannot be used: <why>` in
  `rc2k.log`.

## What the game accepts

| Property | Accepted |
| --- | --- |
| File length | `0x80` (128) bytes or more; a shorter file is not taken as a PNG. |
| Signature | The standard eight bytes, `89 50 4E 47 0D 0A 1A 0A`. |
| First chunk | `IHDR`, straight after the signature, 13 bytes long. |
| Width | 2 .. 800. |
| Height | 1 .. 600. |
| Bit depth | 8 only. |
| Colour type | 2 (red, green, blue) or 3 (palette). Type 0 (grey) is decoded as palette numbers without a palette of its own, so the colours are not dependable. Types 4 and 6 (with alpha) are refused. |
| Interlacing | None (the interlace byte must be 0). |
| `IDAT` | One or more, together the whole picture. |
| `PLTE` | For colour type 3: a full palette of 256 entries (`0x300` bytes). The game always reads 256 entries. |
| Row filters | All five standard filters (0 .. 4). |
| Other chunks | Skipped. Check sums are not looked at. |
| End | An `IEND` chunk; the chunks are walked until it is found. |

One of these trips up ordinary programs: **no alpha, no 16 bits**. Save as plain 24-bit colour.

The 1999 game took only a file with a single `IDAT` chunk, which many programs do not write; this one takes any
number.

A PNG has no see-through parts for the game; every pixel is drawn.

## How a picture is used

The picture is decoded to 32-bit pixels, `0x00RRGGBB`. A full-screen picture whose width is
not the screen's width is stretched to the screen, so an 800 × 600 picture also works when
the menus run at another size.

Widths other than these are used by the pages that draw a picture inside a screen (the maps
and the specification pages, for example); keep a replacement at the size of the file it
replaces.

## Layout reminder

For someone writing a file by hand, the least the game needs:

| Bytes | Content |
| --- | --- |
| 8 | Signature. |
| 4, 4 | `00 00 00 0D`, `IHDR`. |
| 13 | Width (4), height (4), bit depth `08`, colour type `02`, compression `00`, filter `00`, interlace `00`. |
| 4 | Check sum of the chunk. |
| 4, 4, n, 4 | Length n, `IDAT`, the zlib stream of the rows, check sum. |
| 4, 4, 4 | `00 00 00 00`, `IEND`, check sum. |

Before compression each row is one filter byte followed by width × 3 bytes (red, green,
blue), so the data is (width × 3 + 1) × height bytes.

## A made-up example

A 2 × 2 picture, top row red and green, bottom row blue and white, every row with filter 0,
is these 14 bytes before compression:

```
00  FF 00 00  00 FF 00
00  00 00 FF  FF FF FF
```

As a file this picture is about 80 bytes, under the 128 the game asks for: it shows the layout
only. A picture of real size is long enough.

## Code

`src/gfx/read_png.rs` (the checks before decoding), `src/gfx/decode_png.rs`,
`rc2k_core/src/gfx/png.rs` (chunks, inflating, filters), `src/gfx/lay_out_png.rs`,
`src/gfx/read_picture_file.rs` (PNG first, then PCX).
