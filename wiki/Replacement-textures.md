# Replacement textures

*Category: [Data formats](Data-formats)*

Any texture of the game can be replaced by a picture of any size (512, 1024, 2048 or more, and
not only square ones) to be drawn sharp by the GPU renderer. The original picture stays where it
is; the replacement is a second file beside it.

## Installing a replacement

Put the new picture in the folder of the texture it replaces, named as the original with its
ending changed:

| The original | The replacement (either) |
| --- | --- |
| `files\a\TX0900.PCX` | `files\a\TX0900.hires.png`, or `files\a\TX0900.hires.pcx` |
| `files\b\TX1234.PCX` | `files\b\TX1234.hires.png`, or `files\b\TX1234.hires.pcx` |

Which folder holds a texture is on [Textures and pictures (PCX)](Textures-PCX); the replacement
goes in the same one. If both a `.hires.png` and a `.hires.pcx` are there, the PNG is used. The
picture of a texture that the game swaps for another (the gravel versions of the cars) is replaced
by a file beside the one it swaps in (`files\b\gravel\...`). There is nothing else to set up: the
files are looked for when a stage loads its textures.

The replacement covers the whole texture, as the original does: the same picture, only finer. It
is stretched to the texture, so a replacement should be made from the original's picture at a
larger size, with the same top, bottom and sides.

### The formats

- **PNG**: 8 bits a channel (grey, grey and alpha, colour, colour and alpha, or a palette), not
  interlaced. It keeps its own transparency: the alpha channel, or the palette's `tRNS` chunk.
  A PNG without alpha is opaque.
- **PCX**: as the game's own pictures: 8 bits with a palette, or 24 bits in three planes. It is
  keyed as they are: magenta (red and blue over 0xF7, green under 8) is transparent, everything
  else opaque. The original's separate transparency picture (the file one number up) is not used
  for a replacement.

Any size is read, up to 16384 x 16384. A file that cannot be read (damaged, interlaced, 16 bits)
is shown as missing, with a notice, and the texture is drawn from the original.

## What draws it, and what does not

- **The GPU renderer on SDL's GPU API** (Vulkan on the PC, Metal on a Mac) draws the replacement.
  The picture is sent to the GPU as it is, with its smaller levels made there. A stage's
  replacements come up over a few frames, not all at once; until then the original's picture is
  drawn.
- **The software renderer, the OpenGL renderer, the handheld's GL ES renderer and the web build**
  draw the original's picture, as before. A replacement is not even read there, unless the
  original is missing (below).
- **The game's own copy of every texture stays 256 x 256 or smaller** (the sizes the game made).
  It is what the software renderer draws, and what the parts of the game that paint into
  textures use (mud on the cars, the car icons, the maps, the mirror, the windscreen's drops and
  the connected rally's fade sheets). A texture the game paints into, or copies over, goes back
  to its own picture: replacing the cars' body textures shows the new picture, but the mud on it
  is not shown (it is laid on the original's picture).
- **No original?** A replacement can stand where an original file is missing: the game then makes
  its own copy by shrinking the replacement to the texture's size. The original's name still
  decides which file the game looks for (and, for the gravel pictures, whether the gravel
  version is chosen).

Races, replays and every other part of the game's logic are the same with or without
replacements: nothing in the game's rules reads the picture's pixels.

## Memory

The GPU keeps a replacement as a picture with its smaller levels: a 1024 x 1024 one takes 5.5
MB, a 2048 x 2048 one 22 MB. The program lets the replacements take up to 2048 MB of the GPU's
memory (`hires_memory` in [Options files](Options-files), in megabytes). When a new one would
not fit, the replacements not drawn for the longest time are let go and their textures are drawn
from the game's copy again; a replacement that does not fit at all is drawn from the game's copy
too, and a line in `rc2k.log` says so. Nothing stops a large replacement set from being used
except the memory.

## Turning them off

`hires = false` under `[display]` in `var/rc2k.toml` (see [Options files](Options-files)) makes
the program not look for replacements at all.
