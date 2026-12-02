# Car files

*Category: [Mods](Mods)*

A mod can change how one of the game's 34 cars drives with a file `cars/<NN>.toml`, `NN` the car's two-digit number
(`cars/00.toml` is "00 renault maxi megane", `cars/33.toml` the "33 Renault Sport Clio"; the number is the one at the
start of the car's title in its spec record). Only what the file names changes; the rest is the game's. A mod may
have a file for each car.

```toml
# cars/07.toml: more power for car 07
[spec]
engine_top = 9000
torque_curve = [0.5, 0.55, 0.65, 0.8, 1.0, 1.0, 1.0, 0.95, 0.7]
grip_scale = 1.1

[flags]
lights = 7          # the light record of car 7 (0 to 33)
gets_mud = false
```

A car that drives differently is another race, so the file is one of the mod's data files: part of its fingerprint
(see [Mods](Mods#names-of-content-and-fingerprints)). A replay or a saved game made with the mod is played back only
with the same file, and is refused or switched as any play-changing mod's is. The cars are read again when the mods
change in the menus, never in a race.

## `[spec]`: the car's figures

| Field | Values | What it is |
| --- | --- | --- |
| `drive_kind` | whole, 0 to 3 | the kind of drive: the game's cars are 0 (the front-wheel Megane) or 1 (the four-wheel Subaru); 2 and 3 the game reads but no car of its own has |
| `gear_count` | whole, 3 to 7 | the gears |
| `grip_scale`, `side_grip_scale` | 0.1 to 4 | the factors on the driving and the sideways grip force |
| `surface` | three, 0.1 to 4 | the figures that change the grip by surface kind |
| `weights` | two, 0.01 to 100 | the two weight figures (times gravity) |
| `whole_figures` | three, 0 to 100000 | the three whole figures (the cars from number 23 on use them) |
| `scratch_value`, `downforce` | 0 to 10 | the scratch figure and the downforce |
| `figures` | four, 0 to 100000 | the four figures of the gearbox (each held to at least 8) |
| `engine_top` | whole, 1000 to 20000 | the engine's top speed in revolutions |
| `over_top` | whole, 0 to 100000 | the figure divided by the top into the drive torque |
| `torque_curve` | nine, 0 to 4 | the torque from idling up to the top |
| `ride_height_handling_scale` | 0.1 to 4 | the factor on the handling the ride height gives |
| `shift_points` | three, 0 to 4 | where the gearbox shifts up (the first times a constant, the others plus one) |

[Car physics](Car-physics) says where each is used. The record's bytes that the game never reads, and the car's title,
cannot be changed.

## `[flags]`: how the car is treated

| Field | Values | What it is |
| --- | --- | --- |
| `has_views` | true or false | the car has the camera views of a car (the game's cars after number 22 have none, bar the last) |
| `gets_mud` | true or false | mud gathers on it |
| `hit_sounds` | true or false | its hits sound |
| `shows_parts` | true or false | its parts show (and so can fall off) |
| `lights` | a car's number, 0 to 33 | the light record the car's lights are drawn with |

## Checks

A file is checked when the mod is assessed, and a bad one refuses the whole mod, naming the file, the field and the
range: a file not named by a number from 00 to 33, a section other than `[spec]` and `[flags]`, a field that is not
there (the reason lists them), a figure out of its range, a list of the wrong length, a whole number written with
a fraction, a file that changes nothing. If two mods in force change the same field of a car, the later one in the
list wins.

## In the program

`rc2k_core::race::car_def` holds a car as data (`CarDef`: its spec record and its row of the kind tables) and the
patch's rules; the game's 34 cars are `car_data` there, bit for bit what the game's tables held (tests compare their
checksums). `src/race/active_cars.rs` keeps the cars in force as the tables the race reads (`CarSpecs`, `KindTables`).
Not yet data: the car lists of each mode, the grades, the descriptions and spec page texts, the sounds, the
pictures and the models of a car (the models are replaced by file, see [Mods](Mods)); new cars are not possible yet.
