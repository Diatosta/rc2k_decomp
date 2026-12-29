# Replacement textures

*Category: [Modding](Modding)*

Any texture of the game can be replaced by a picture of any size (512, 1024, 2048 or more, and
not only square ones), to be drawn sharp by the GPU renderer. A replacement is a drop-in: it has
the original's own name.

## Installing a replacement

Either of these, in the folder of the texture (which folder holds a texture is on
[Textures and pictures (PCX)](Textures-PCX)):

- **A PNG beside it** (the way to use): `files\a\TX0900.png`, at any size, with its own
  transparency. The original stays where it is; if both are there, the PNG is used.
- **A PCX of another size, in a mod** (not the way to use): a mod's PCX bigger than its texture is a
  replacement. In the game's own folders a PCX is always the game's usual load, whatever its size (some of
  the game's own pictures are bigger than their texture). Replacements are kept apart from the game's
  files, beside them as a PNG or, with mods, in a mod's own folder, never written over the originals.

**With mods.** A mod ([Mods](Mods)) may hold the texture's PNG or PCX, in its folder or its archive, and it is
above the game's files: a mod's PCX is used even where the game has a PNG of the same texture, a mod's PNG is used
over the game's PCX, an earlier mod's file wins over a later one's, and within one layer the PNG wins. A mod's
texture PNGs are checked when the mod is found with these rules (any size, alpha allowed): only the
file's header is looked at then, so a mod of hundreds of big pictures is found in a moment; the picture's
data is read when the picture is loaded, and a file that does not decode there is shown as missing with a
notice.

**The big pictures as a mod.** A set of high-resolution pictures is best kept as a mod (the repository holds none
but the one picture of the sample `hires_sample`): a folder
`mods/hires` with a `mod.toml` (`id = "hires"`, a name, a version, an author) and `files/` holding the PNGs in the
folders of their textures (`files/a/TX0900.png`), or the same in a `.zip`. Nothing else is needed: the mod's PNGs
are read as any mod's (above), their copies are cached in `var\hires_cache` by the file's own place, size and time
of change, and switching the mod off on the mods page at once gives the game's own textures again (the
next stage loaded). A set kept this way leaves the game's `files` as they are, so it is added, switched and
removed like any other mod. To make one from PNGs already beside the originals, move the PNGs (with their folders
under `files`) into `mods/hires/files` and add the `mod.toml`.

The picture of a texture that the game swaps for another (the gravel versions of the cars) is
replaced the same way, beside the file it swaps in (`files\b\gravel\...`). There is nothing else
to set up: the files are looked at when a stage loads its textures.

The replacement covers the whole texture, as the original does: the same picture, only finer. It
is stretched to the texture, so a replacement should be made from the original's picture at a
larger size, with the same top, bottom and sides.

**Pictures smaller than their texture.** A few textures (the dial, the digits and the map's page of the
race's HUD) have a picture smaller than the texture: the original file is 128 x 128 and sits in the
corner of a 256 x 256 texture, the rest being blank. A replacement is the original file's picture
made finer, so it is as much bigger than the original *file* as it is wide: a 512 x 512 replacement for
a 128 x 128 file is four times as fine, and is drawn in the same corner of its texture, at the same
size on the screen. This needs the original file (it is read for its size only), which a replacement
beside it keeps; with the original gone, a replacement is taken to cover the whole texture. A texture whose
transparency is a second picture (the file one number up) takes it from the replacement's alpha channel,
or, when the PNG has none, from that second picture.

### The formats

- **PNG**: 8 bits a channel (grey, grey and alpha, colour, colour and alpha, or a palette), not
  interlaced. It keeps its own transparency: the alpha channel, or the palette's `tRNS` chunk (a `tRNS` chunk
  of a grey or colour PNG is not read: such a picture counts as one without alpha).
  A PNG **without** alpha is keyed as the game's PCX are (magenta is transparent), and, for a
  texture whose transparency is a second picture (the HUD's countdown digits, the backfire, the
  map's page), it takes that picture's alpha, stretched to its size (the original's second file
  must be there). A replacement made for such a texture should carry its own alpha, as the
  original's transparency is not a colour.
- **PCX**: as the game's own pictures: 8 bits with a palette, or 24 bits in three planes. It is
  keyed as they are: magenta (red and blue over 0xF7, green under 8) is transparent, everything
  else opaque. For a texture whose transparency is a second picture (the file one number up), a bigger PCX takes
  that picture's alpha, as a PNG without alpha does; a PNG with alpha carries its own.

Any size is read, up to 268 435 456 pixels (16384 x 16384, or wider and less high) and 256 MB a file. A file that cannot be read (damaged, interlaced, 16 bits)
is shown as missing, with a notice.

## What is the big picture, and what draws it

A file bigger than the texture (wider or higher than the texture's own size, 256 for most) is the
**big picture**. A PCX that is the texture's size or less is the game's usual picture, loaded as
always, byte for byte; a PNG of any size is read as the picture with its own alpha.

- **The GPU renderers** (SDL's GPU API: Vulkan on the PC, Metal on a Mac; OpenGL; the handheld's GL
  ES; the web build's) draw the big picture as it is, with its smaller levels made on the GPU. A
  stage's big pictures are decoded on worker threads and come up over a few frames, not all at
  once, so that no frame waits for a large picture; until then the game's copy is drawn. The GL
  renderers keep each big picture in an array of its own: a draw reads one big picture, so a
  stage whose textures are all replaced takes more draws than one that is not.
- **The software renderer** draws the game's copy, as before.
- **The game's own copy of every texture is at the texture's own size** (256 or smaller): the big
  picture shrunk to it. It is what the software renderer draws, and what the parts of the game
  that paint into textures use (mud on the cars, the car icons, the maps, the mirror, the
  windscreen's drops and the connected rally's fade sheets). The copy is made from the file whether
  or not the GPU draws the big picture, so the game is the same on every renderer.
- **A texture the game paints into keeps its big picture** (a replaced texture is never drawn
  below its own size), and what the game paints is drawn over it as a layer of its own. The game
  paints into its copy (the mud on a car's body, the windscreen's drops, the HUD's pages such as the
  map and the car icons); the GPU renderers compare the copy with the picture it was loaded as, and
  the texels the game has changed are drawn over the big picture, at its sharpness (the
  game's own texels are as big as they ever were):
  - **A page the game paints** (drops, maps, icons): the painted texels show as the game painted
    them, where it wrote them; the rest of the page is the big picture.
  - **Mud on a car's body** is a tint of the game's texel. The big picture has finer texels, so the
    tint is drawn as specks of its full colour over part of each of the game's texels, the part
    that gives the texel's own mean back: as many specks as the picture has texels in the game's
    texel (4 at 512 x 512, 16 at 1024 x 1024), in a fixed pattern that follows the place, so the mud
    grows where it grew and does not move. The same coverage and strength as the game's mud, more
    populated and sharper. Seen from far away the specks are averaged. A body picture at the game's
    own size is drawn as it always was.
  - Only the rows of the layer that changed are sent to the GPU, so the mud and the HUD cost
    little a frame. `rc2k.log` says once for each texture with a layer that it is drawn over its
    big picture.

Races, replays and every other part of the game's logic are the same with or without big
pictures: nothing in the game's rules reads the picture's pixels.

## Memory

The GPU keeps a big picture with its smaller levels: a 1024 x 1024 one takes 5.5 MB, a 2048 x
2048 one 22 MB. The program lets them take up to 2048 MB of the GPU's memory (`hires_memory` in
[Options files](Options-files), in megabytes). When a new one would not fit, the big pictures not
drawn for the longest time are let go and their textures are drawn from the game's copy again; one
that does not fit at all is drawn from the game's copy too, and a line in `rc2k.log` says so (`... the memory the game may use for big pictures is full`).

## Turning the big pictures off, or on

`hires = false` under `[display]` in `var/rc2k.toml` (see [Options files](Options-files)) makes
the GPU draw the game's copies, as the other renderers do. The files are still read for those.
On the handheld the big pictures are off unless `hires = true` is written there: its memory is
shared with the game's own pictures (a 1024 x 1024 picture is 5.5 MB with its smaller levels);
`hires_memory` caps what they may take.

## Load time: the cache of copies

The game's copy of a replacement (the big picture shrunk to the texture's size) is made from the
whole file, which takes about 30 ms for a 2048 x 2048 PNG. It is saved in `var\hires_cache` the first
time and read back afterwards (a few tenths of a millisecond), as long as the file's place, size and
time of last change, and the size it was shrunk to, are the same; a picture that is changed is
made again, and the folder can be deleted at any time. The big picture itself is read and decoded
on several threads (a third of the processors, two at least, six at most) when the GPU brings it up, so the game
holds no picture's file in memory.

On the first start, with no cache, the copies of every replacement picture under `files` are made
on up to six threads in the background, the front end's pictures first; the game takes what is
ready and makes the rest itself, never the same copy twice. The pictures of the mods in force (the
high-resolution textures are shipped as a mod, `hires`) are made ahead the same way, when the mod is
switched on or the game starts with it on; the PCX that gives the size is the mod's own or the game's. A stage load with a warm cache takes
about as long as without replacements.
