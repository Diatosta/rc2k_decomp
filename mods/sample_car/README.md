# sample_car

A car mod, with no models of its own. It adds a new car, "Sunrise", and gives one of the game's cars more power.

## What the player sees

- "Sunrise" is in every car choice, after the game's cars, with its own spec page. It looks and sounds like the
  game's car 3. It has a bigger engine and does not get mud on it.
- The game's car 7 has a higher engine limit and more grip.
- Both change how the game plays. While the mod is on, the game's own records are put aside and times go to
  the set of mods in force.

## Structure

```
sample_car/
  mod.toml                  the manifest
  cars/sunrise.toml         a new car (the file's name is its id)
  cars/07.toml              a change to the game's car 07 (a two-digit number)
```

## How it works

A file in `cars/` named by a number changes a car of the game. A name that is not a number adds a car.

`cars/07.toml` holds only what changes:

```toml
[spec]
engine_top = 9000
grip_scale = 1.1
```

`cars/sunrise.toml` is a new car. `model = 3` borrows the looks, sounds and lights of the game's car 3:

```toml
[car]
name = "Sunrise"
model = 3
description = [
  "A clone of car 3",
  "with a bigger engine",
  "and no mud.",
]

[spec]
engine_top = 9500

[flags]
gets_mud = false
```

A new car keeps the figures, flags and sounds of the car it borrows. Its own `[spec]` and `[flags]` write over
them, so only the changes are written.

## What it teaches

- Cars are text files. `[spec]` has the numbers of the car, `[flags]` the switches, `[car]` the name and the
  borrowed model.
- A new car can be made with no art at all, by borrowing a model.
- A change to a game car is a file named by its number.
- Anything that changes a car changes play, so records are kept apart.

## Make your own

1. Make `mods/my_car/` with a `mod.toml`.
2. Add `cars/my_car.toml` with a `[car]` table (`name`, `model` = the number of a game car) and the `[spec]`
   values you want to change. See [Car files](../../wiki/Car-files.md) for the fields.
3. Switch the mod on and look for the car in the car choice.
4. For a car with its own model and pictures, see [rc2k_test_car](../rc2k_test_car/README.md).

## Wiki

- [Making a mod](../../wiki/Making-a-mod.md), part 2
- [Car files](../../wiki/Car-files.md)
- [Rallies and cars](../../wiki/Mod-rallies-and-cars.md)
- [Making a car](../../wiki/Making-a-car.md)
