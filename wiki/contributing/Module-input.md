# Module: input

*Category: [Module reference](Modules)*

Keyboard, controllers and force feedback, as the game sees them. It keeps the table of held
keys and the one pending key the menus read, lists and reads the game controllers, and runs
the force-feedback effects from what the car is doing. The devices themselves come from SDL
through `platform::input`.

## State

The owner is `Input` (`src/input/owner.rs`); its parts are in `src/input/store.rs`
(devices, readings, effect records) and `src/input/layouts.rs` (keyboard layouts).

What the input thread and the game's thread share is kept in locks and atomics, the rest in
plain typed fields (`src/input/types.rs`):

- each of the four devices is a slot: a record only the input thread works on (behind a lock;
  the game's thread takes it only to read or set the controller number) and a link of what
  they share: the device's last reading, whether its effects run, and the change each effect is
  waiting to be told;
- the list of controllers is one lock: the input thread lists the pads, the menus read it;
- a pad is a `Pad` (`src/input/pad.rs`) held by its device's record, with its force-feedback
  effects (`PadEffect`) in the record's six; both are over the platform's `Backend`;
- the key tables (`KeyTable`, `src/input/key_table.rs`) are shared atomic bytes, one a scan code (the
  window's events write them);
- the game's thread asks the input thread for something through one mailbox (`CommandMailbox`) that
  holds a typed `DeviceCommand` (give a device back and acquire it again, the race's start, the race's
  end, a phone's player 1 changing controls); the input thread takes it at the start of a tick;
- the tyre change gauges of the four devices belong to the game's thread alone.

## Main entry points

| Item | File | What it does |
| --- | --- | --- |
| `input_thread` | `src/input/input_thread.rs` | The input thread's routine. |
| `input_tick` | `src/input/input_tick.rs` | One turn of it: runs a command the game asked for, or else reads the devices and passes them their effect changes (`input_thread` counts the key clock). |
| `take_key` | `src/input/take_key.rs` | Gives the menus the pending key, if any. |
| `copy_keys`, `repeat_keys` | `src/input/keys.rs` | The held-key table and key repeat. |
| `MenuPad` | `src/input/menu_pad.rs` | A gamepad in the menus: buttons become the keys they stand for. |
| `list_joysticks` | `src/input/list_joysticks.rs` | Finds the controllers present. |
| `Pad`, `PadEffect` | `src/input/pad.rs` | A controller opened, its readings, ranges and force-feedback effects, over the platform's backend. |
| `set_up_device`, `acquire_device` | files of the same names | Prepares a controller for use. |
| `read_device`, `poll_device` | files of the same names | Reads a controller's axes and buttons. |
| `update_car_effects`, `update_effects` | files of the same names | Force feedback from the car's state. |
| `append_key_name` | `src/input/append_key_name.rs` | A key's name as text, for the controls screen. |
| `Layouts` | `src/input/layouts.rs` | The keyboard layout in use. |
| `profiles.rs` | `src/input/profiles.rs` | The players' controller profiles at run time: one for each controller a player has used. |
| `osk_draw.rs`, `typed_text.rs` | `src/input/` | The on-screen keyboard drawn over a text field, and the typed characters the fields take. |

## How it is laid out

One function per file. Groups: `*_device*` (controllers), `*effect*` and `*force*` (force
feedback), `*_found.rs` (what listing the devices reports), `keys.rs`, `key_to_char.rs` and
`yes_no_*` (keyboard).

## Calls and callers

It reads devices through [`platform`](Module-platform). [`menu`](Module-menu),
[`service`](Module-service) and [`net`](Module-net) take keys from it; [`drive`](Module-drive)
and [`race`](Module-race) read the held keys and the axes for the cars.

## Related pages

[Input](Input), [Controllers](Controllers), [Threads and shared state](Threads-and-shared-state).
