# Object files

*Category: [Data formats](Data-formats)*

An object file holds one 3D shape of Rally Championship 2000: a tree, a fence, a spectator, a
car with all its parts, a piece of the menus' scenery. The files are named `OBJnnnn.RO3`,
where `nnnn` is the object's **kind**, a four-digit decimal number. A kind of 10000 or more (a model a mod adds) has a letter first: `a` for 10, `b` for 11 ... The kind decides the
folder:

| Kind | Folder | What is there |
| --- | --- | --- |
| 0 .. `0x18F` (399) | `files/a/` | Scenery of the stages. |
| `0x190` .. `0x257` (400 .. 599) | `files/b/` | Cars and their parts. |
| `0x258` .. `0x31F` (600 .. 799) | `files/g/frnt/` | Objects of the front end (the menus). |
| `0x320` (800) and up | `files/s/extr/` | Extras. |

A stage says which kinds it uses in its `LOCALDAT` ([Course files](Course-files)); each
kind also has a record of settings in its folder's table
([Object and texture tables](Object-and-texture-tables)).

Beside most `.RO3` files lies an `.LWO` file of the same name (the model in LightWave's
object format), and one front-end object has an `.RO4` copy. The game never opens either:
only the `.RO3` is read. A mod that replaces a car's or a piece of scenery's `.RO3` changes how the game plays ([Mods](Mods)): a car's part sizes decide how the parts fall off, a scenery object's points decide what a car hits.

All numbers are little-endian. "u32" is an unsigned 32-bit number, "i32" a signed one,
"f32" a 32-bit float. File names are matched without regard to case.

## What a kind's record does

The record of an object's kind ([Object and texture tables](Object-and-texture-tables)) holds what the game reads
about a roadside object beside its shape. Only these fields count; the rest of the record is not read for scenery,
and **no field says "damage", "shadow" or "solid" on its own**: a car is hurt by how fast it meets a solid object.

| Byte | Name in a mod's `assets.toml` | What it does |
| --- | --- | --- |
| `0x1C` | `hit` and `reach` | The contact kind, below. |
| `0x24`, low four bits | `sound` | The sound of a touch, 0 .. 11. |
| `0x22`, u16 | `fades_at` | The distance, in the game's units, beyond which the object is not drawn; 0 for always. |
| `0x1D`, `0x1F`, `0x20` | (not named) | The simpler kind drawn from afar, the lighting, and how the object is turned when drawn. |

The contact kind makes two choices. **Reach**: *centre* kinds try only the place the object stands on against the
car's body, so the object reacts only when that one point is under the car (a small object is driven alongside
without a touch); *outline* kinds try every point of the object's model. **Response**, when the car touches:

| `hit` | Kind with `reach` centre / outline | What happens |
| --- | --- | --- |
| `none` | 0 | Nothing: the car passes through, unheard. |
| `solid` | 10 / 5 (and 6) | A wall: the car is put back and stopped, hurt by its speed; the sound is made. |
| `shakes` | 3 / 8 | The car passes; the object turns about and settles for a moment (it is listed as touched). |
| `falls` | 4 / - | The car passes; the object is knocked away along the ground, as far as the car's speed says, in the car's heading. |
| `rises` | 2 / - | The car passes; the object tilts up for a moment. |
| `touches` | 7 / - | The car passes; only the sound is made. |
| `flashes` | 1 / 9 | A wall that also blinks when the car is fast. |

So a model that `shakes` with reach *centre* shakes only when the car drives over its standing place: a crate and a
cone that are given the same kind need not behave alike, because what the car covers differs. Use *outline* to react to
the whole model. A response that has only one reach (`falls`, `rises`, `touches`) refuses the other by name. The record is
one table for the whole game, read each time a stage is set up: it is not kept per stage, so a stage cannot give an
object a different record from another stage's. (A mod could be made to name an override per stage; that is not built.)
A model a mod adds names these properties in `assets.toml`
([Adding models and pictures](Adding-models-and-pictures)).

## Overall layout

| Part | Offset | Size |
| --- | --- | --- |
| Header | `0` | `0x2C` |
| Points | `0x2C` | point count × `0x0C` |
| Faces | after the points | varies: each face is `0x10` bytes plus `0x10` for each of its vertices |
| Normals | after the faces | normal count × `0x0C` |

The file ends with the last normal. A file may be at most `0x40000` (262144) bytes, and may
have at most `0x1000` (4096) each of points, faces and normals.

## Header

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x00` | u32 | Not read. 1 in the game's files. |
| `0x04` | u32 | Number of points. With 0 the object is empty. |
| `0x08` | u32 | Number of faces. With 0 the object is empty. |
| `0x0C` | u32 | Number of normals. May be 0: every normal reference is then taken as 0. |
| `0x10` | `0x1C` bytes | Not read. Zero in the game's files. |

## Points

Three i32 a point: x, y, z, whole numbers in the object's own space; y is height.

The cars' kinds (the `files/b/` range) are modelled lying along another axis. When the game
loads one it turns every point: the new x is the file's z, the new z is minus the file's x,
and a fixed ground clearance is taken off y.

## Faces

A face is a flat polygon with any number of corners; triangles and quadrilaterals are by far
the most common.

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x00` | u32 | Number of vertices, *n*. |
| `0x04` | u16 | The face's picture: the number of a texture picture, `TXnnnn.PCX` ([Textures (PCX)](Textures-PCX)). |
| `0x06` | u8 | Variant. 0: an ordinary face. Another value: the face belongs to an alternative look of a car's part and is drawn only while the car's state asks for that look (see `0x0B`). `0x1C` (28) is special: byte `0x0B` (1 .. 6) picks one of six counts of the car, and the face is drawn in a race once that count is 10 or more; it is never drawn in the menus. The variants of a car are listed [below](#a-cars-variants). |
| `0x07` | u8 | The low five bits are the face's **group**, 0 .. 31. |
| `0x08` | u8 | Flags. Bit 0 changes how the face is ordered among the others when drawn; bits 2 and 3 make the face fade with the object when it is far away. |
| `0x09` | 2 bytes | Not known. |
| `0x0B` | u8 | For a face with a variant: the value the car's state must have for it to show. |
| `0x0C` | u32 | The face's normal: a number in the normals list. |

Then *n* vertices of `0x10` bytes each:

| Offset | Type | Meaning |
| --- | --- | --- |
| `0x00` | u32 | The vertex's point: a number in the points list. |
| `0x04` | i32 | Texture coordinate u, in 1/65536ths of a pixel of the picture: `0x00800000` is pixel 128. |
| `0x08` | i32 | Texture coordinate v, the same way. |
| `0x0C` | u32 | The vertex's normal (for smooth shading): a number in the normals list. |

### Groups

Groups split an object into parts that the game can show, hide or move on their own. For
scenery they hardly matter: the whole file is one object. For a car they are essential. One
car file holds the body and the parts that move or can come off, each in its own group; a
built-in table for each car model says which group number is which part. When a car is
loaded the game makes a separate object from each of eleven parts' groups, measures it, and
moves its points so that its middle is at 0: that is how a part can turn about its own
centre or fall off.

## Normals

Three f32 a normal: x, y, z, a direction of length 1. In a car's files (body, dented body, hull) the normals are not in
the points' axes: a point is (towards the back, up, to the right), a normal (to the right, up, ahead).

## A car's variants

| Variant | What | Its looks (`0x0B`) |
| --- | --- | --- |
| 1, 2, 3, 4 | the rim of the front left, rear left, rear right, front right wheel | 0 slow, 1 turning fast |
| 5 | the rev display | 0 .. 35: a digit, then a letter |
| 6, 7 | the race number's tens and units, from 10 on | the digit |
| 9 | the race number below 10 | the digit |
| 8 | the rally's plate | 0 none, 1 Wales, 2 Kielder, 3 Scotland, 4 Jim Clark, 5 Ulster, 6 Isle of Man |
| 10, 11 | the left and right head lamp | 0 dark, 1 lit |
| 12, 13, 18 | the left, right and middle brake lamp | the same |
| 14, 15, 16, 17 | the night lamps on the bonnet, two on the right side, two on the left | the same |
| 19, 20 | the right and left lamp in the front bumper | the same |
| 22, 23 | the left and right reversing lamp | the same |
| 24, 25 | the left and right tail lamp | the same |
| 26, 27 | the left and right rear fog lamp | the same |
| 28 | the cracks of a window | 1 windscreen, 2 front left, 3 rear left, 4 back, 5 rear right, 6 front right |

## How the game loads one

The whole file is read into a work buffer. The game goes through the faces once to see which
are wanted (all of them, or those of one group), copies the points and normals those faces
use into its own tables with new numbers, and rewrites the faces to use the new numbers.
It also measures how far the object reaches from its upright axis, which the drawing uses to
decide whether the object is in view.

The game stops with an error if all objects together need more points or faces than it has
room for (it has room for `0x10000` (65536) faces in a stage; the original had `0xC000`).

## A made-up example

A square board standing upright, showing the whole of picture 123
(a 256 × 256 picture):

```
01 00 00 00  04 00 00 00  01 00 00 00  01 00 00 00    header: 1, 4 points, 1 face, 1 normal
00 00 00 00  00 00 00 00  00 00 00 00  00 00 00 00
00 00 00 00  00 00 00 00  00 00 00 00                 (header ends at 0x2C)

00 80 FF FF  00 00 00 00  00 00 00 00                 point 0: x -0x8000, y 0,       z 0
00 80 00 00  00 00 00 00  00 00 00 00                 point 1: x  0x8000, y 0,       z 0
00 80 00 00  00 00 01 00  00 00 00 00                 point 2: x  0x8000, y 0x10000, z 0
00 80 FF FF  00 00 01 00  00 00 00 00                 point 3: x -0x8000, y 0x10000, z 0

04 00 00 00  7B 00 00 00  00 00 00 00  00 00 00 00    face: 4 vertices, picture 123, group 0, normal 0
00 00 00 00  00 00 00 00  00 00 FF 00  00 00 00 00    vertex: point 0, u 0,   v 255
01 00 00 00  00 00 FF 00  00 00 FF 00  00 00 00 00    vertex: point 1, u 255, v 255
02 00 00 00  00 00 FF 00  00 00 00 00  00 00 00 00    vertex: point 2, u 255, v 0
03 00 00 00  00 00 00 00  00 00 00 00  00 00 00 00    vertex: point 3, u 0,   v 0

00 00 00 00  00 00 00 00  00 00 80 BF                 normal 0: (0, 0, -1)
```

The file is `0x2C` + 4 × `0x0C` + `0x10` + 4 × `0x10` + `0x0C` = `0xB8` (184) bytes.

Code: `rc2k_core/src/scene/object_shape.rs` (the format and the choice by group),
`src/scene/load_object.rs` (loading, the cars' parts), `src/scene/set_object_file_names.rs`
(the names), `src/scene/list_object_face.rs` (variants, groups and flags when drawing).
