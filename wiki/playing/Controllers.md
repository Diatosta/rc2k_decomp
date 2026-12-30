# Controllers

*Category: [Getting started](Getting-started)*

The game is driven with the keyboard, a gamepad or a steering wheel. Devices are read through
SDL, so anything SDL knows as a joystick or gamepad can be used.

## Keyboard

The menus use the arrow keys, Enter and Escape. In a race, each player has twelve keys
(steering left and right, throttle, brake, the buttons such as gear changes, handbrake and
view, and the one that shows and hides the [names over the cars](Network-play#names-over-the-cars) online and in replays). The keys are set per player in the game's options, on the "redefine keys" pages:
choose an action, then press the key for it. A key already used by another action swaps with
it; a few reserved keys are not accepted.

Escape in a race asks whether to leave it; so does a player's pause binding, a key
or a button of the player's controller.

## Gamepads

### In the menus

Any gamepad SDL recognises works in the menus on every system, with nothing to set up:

| Button | Does |
| --- | --- |
| D-pad, or the left stick | moves the highlight (held, it repeats) |
| South button (A on an Xbox pad) | Enter (held, it repeats as a held Enter key does: after about 0.4 s, then every 0.12 s) |
| East button (B) | Escape / back |
| West button (X) | the third answer, where a question has three; where a screen waits for any key (the films, a message), it also ends the wait |
| Left or right shoulder | Tab (repeats when held): the network lobby shows or hides the gaps; the save code page pages its text up (left) and down (right), and there the right stick scrolls it by lines. In a race the shoulders stay the car's controls. |
| Start | Enter in a menu (repeats when held); in a race, the same as Escape (asks whether to leave) |

A wheel or another joystick that SDL does not know as a gamepad works the menus too: its hat
moves the highlight like the D-pad (turning the wheel or pressing a pedal moves nothing in the
menus), its second button enters and its third goes back (cross and circle on a wheel with a
PlayStation pad's faces). Each button press in the menus is noted in `rc2k.log` with its
number, so a wheel whose buttons are numbered otherwise can be told. In a race the axes and hat
are the player's controls only; the two buttons also answer the race's "leave?" question (the
second leaves, the third stays), as a pad's do.

On a yes / no question the South and East buttons answer yes and no directly, in any
language.

Typing a name (a player's, a saved game's, the network settings and the chat) with a pad shows
an on-screen keyboard when the field is entered with the pad's confirm:

| Control | Does |
| --- | --- |
| The cross or the stick | moves over the keys |
| A | types the key |
| X | deletes |
| B | cancels the field |
| Start | done |

- The keyboard sits below or above the field, never over it.
- What has been typed is in a line at the top of its panel (stars for a password).
- It has pages of symbols and accented letters.
- A hint line at the foot of its panel shows the buttons of the controller in use, as pictures when the
  controller's button pictures are on (see "Button pictures").
- On a system with its own screen keyboard (a phone, a Steam Deck under Steam) that one is shown instead.
- Typing on a real keyboard closes it.

See [Input](Input).

A pad's South, East or Start (a wheel's second and third buttons) also end what ends on any key: the
credits race of the attract mode, the drive after the finish line, a replay played from the film
loop and the pause after the window lost the focus or a controller was unplugged. While the network race waits for the other
players, East or Start leaves, as Escape does. The replay viewer works with the D-pad, the stick
or the wheel like the menus.

### In a race

A pad's menu buttons do not drive the car. For driving, the pad is one of the game's
controllers and is chosen in the game's own controller set-up, as a wheel or joystick was in
1999 (below).

A gamepad SDL knows is presented to the game the way an Xbox pad looked to games of that time
(the profiles see it differently: its left stick, right stick and each trigger as an axis of
their own, each trigger from not pressed to pressed like a pedal):

| The game sees | From the pad |
| --- | --- |
| x, y axes | left stick |
| z axis | both triggers on one axis: left one way, right the other, at rest in the middle |
| two more axes | right stick |
| ten buttons | A, B, X, Y, the shoulders, back, start, the two stick presses |
| a hat | the D-pad |

Any other joystick or wheel is presented as SDL reports it: up to six axes, 32 buttons and four
hats.

## Setting up a controller for driving

In the game's options, each player has a controller page, an axes list with a page for each axis, and a buttons
page. Every change goes to the player's [profile](#profiles) for the controller at once.

### The controller page

- Step through "none" and the controllers found. The chosen one is taken into use at once.
- The page also has the "H shifter" switch ([below](#the-h-shifter)), the force feedback strength, "button icons"
  ([Button pictures](#button-pictures)) and, for a device with force feedback, "engine vibration"
  ([Force feedback](#engine-vibration)).

### The axes list

Opened from the controller page.

| Row | What it is |
| --- | --- |
| one for each axis the controller has (up to six) | a live bar of where the axis is now, as the race takes it. A centred axis fills from the middle to the side it leans, a pedal or trigger from the left. Return opens the axis's page. |
| "wheel" | yes or no. Set from SDL's type at first; left and right change it. |
| "full rotation" (a wheel only) | 900 degrees at first, in steps of 10, from 90 to 1800. Set it to what your wheel turns from lock to lock: with the driver hidden, the wheel in the car turns by it. |

- A gamepad's axes are the left stick x and y, the right stick x and y and the two triggers.
- The rows are packed: "wheel" comes straight after the last axis the controller has, and the highlight skips what is
  not shown.

### An axis's page

Opened from the list. Left and right change the highlighted row; Return flips "invert". Back returns to the list.

| Row | What it sets |
| --- | --- |
| "axis" | left and right pick another axis of the controller |
| "dead zone" | per cent (0 to 90), with the game's slider |
| "response curve" | a figure from -100 to 100 in steps of 10, with what it does. 0 is linear. Above 0 it is gentle: finer near the rest. Below 0 it is quick: quicker near the rest. |
| "range" | per cent (10 to 100), with the game's slider. A wheel's range reads as per cent and degrees of its full rotation, "50% (450 degrees)", without a slider. |
| "invert" | yes or no |
| a live bar | where the axis is, shaped by the settings above, so a change shows at once |

The response curve is not the player page's steering sensitivity. That one is the car's set-up and acts on every
controller and the keyboard alike.

### The buttons page

The controls are on three pages (four with the H shifter switched on), turned by the "more controls" item.

| Rows | Learnt with |
| --- | --- |
| steering, accelerate, brake | an axis. Steering takes the side it is turned to as right (an axis moved the other way is inverted). Accelerate and brake take a pedal from where it rests, or a side of an axis. |
| steer left, steer right, accelerate, brake, gear up, gear down, handbrake, camera, pause, lights, reset car, names (online) | a button or a hat direction |
| gear 1 to gear 7 and reverse (with the H shifter on; they follow "names (online)") | a button or a hat direction ([The H shifter](#the-h-shifter)) |
| the last page, "menus: ...": enter, back, up, down, left, right, third answer, Tab | a button or a hat direction: what the menus take from this controller |

- An axis row and a button row of the same control both count.
- "names (online)" shows and hides the [names over the other players' cars](Network-play#names-over-the-cars). It has no
  button until you learn one, and works for the first player.
- **One input never drives two actions.** A button or hat direction learnt for a row that another row already has
  swaps places with it: the other row gets what the learnt row had, or nothing. The driving rows, the H shifter's
  gears and the menu controls are three groups, and each swaps inside itself. A driving action and a menu control
  may share an input.
- **A menu control left unbound keeps the controller's own default**, and its row shows that default: a gamepad's
  South, East and West buttons, cross and shoulders; a wheel's second and third buttons and its hat. Once a control is
  bound, its default stops working.
- The menus take the profile of whichever player has used the controller (a controller in the menus belongs to no
  player).
- The left stick of a gamepad, Start leaving a race and the keyboard are not changed.
- **"Undo changes"** puts the page's profile back as it was when the page was entered.
- **"Default controls"** puts the player's profile for this controller back to what a newly chosen controller of its
  kind gets: the bindings, axis settings, wheel switch, shifter switch and button pictures of [Profiles](#profiles).
  "Undo changes" then brings back what the page was entered with.

### Learning a control

A row asks for its button, hat direction or axis for five seconds.

- What counts is what moves from where the controller rests when the learning starts. So a pedal that rests at the end
  of its travel, a clutch for one, is not taken for the axis you moved.
- A button held when the learning starts (the one that opened it) counts only once it has been let go and pressed
  again.
- When nothing comes in five seconds, or space is pressed, the control stays as it was.
- Delete or Backspace, or a gamepad's Back (Select) held for a second, clears the row's binding: a digital row its
  button or hat direction, an axis row its axis. A cleared menu control is the controller's default again. Back let go
  sooner is learnt like another button.

The texts of the axes pages and of the rows this program adds are not in the language file: the game reads
them from a file of its own for each language, `assets/locale/<language>.rc2k.toml`, built into
the program, with English for a language that has none ([Language files](Language-files#the-games-own-texts-rc2ktoml)).

### Button pictures

Where a button or a hat direction is named (the buttons page's values, the on-screen keyboard's
hint line, the race's leave question) the game can show the button's picture instead of its
number or name. The pictures are Kenney's CC0 *Input Prompts* in three families: Xbox
(A, B, X, Y, LB, RB, LT, RT, the sticks' presses, view, menu), PlayStation (cross, circle,
square, triangle, L1 to R3, share / create, options, touchpad) and Steam Deck; each family also
has the left and right sticks pushed up, down, left, right, or along a whole axis. Each controller
has its own "button icons" setting on the controller page, kept in the player's profile for it:
**automatic** (the default), **Xbox**, **PlayStation**, **Steam Deck** or **numbers** (the
old texts; the keyboard always has its own).

- Automatic follows SDL's gamepad type: Xbox 360 and Xbox One pads get the Xbox pictures, PS3,
  PS4 and PS5 pads the PlayStation ones, any other gamepad the Xbox look. A Steam Deck (USB id
  28DE:1205), a Steam controller, and any Valve pad when the program was started by Steam on a
  Deck (`SteamDeck=1`) get the Steam Deck pictures. A joystick or wheel known by name (see
  "Profiles") gets its own family (the FANATEC Wheel the PlayStation one); any other that is not
  a gamepad shows numbers until the player picks a family.
- A gamepad's buttons are bound by position (south, east, west, north, shoulders, back, start,
  the sticks' presses; SDL's own mapping puts the physical button there), so the picture is the
  one on the real button: south is A on an Xbox pad and the cross on a PlayStation one.
- A joystick or wheel set to a family has its button numbers read in DirectInput's order for
  that family: for PlayStation 1 square, 2 cross, 3 circle, 4 triangle, 5 L1, 6 R1, 7 L2, 8 R2,
  9 share, 10 options, 11 L3, 12 R3, 13 PS, 14 touchpad; for Xbox and Steam Deck 1 A, 2 B, 3 X,
  4 Y, 5 LB, 6 RB, 7 view, 8 menu, 9 LS, 10 RS. A button the order has no picture for (or the PS
  button, which the pack lacks) stays a number. A hat direction is a directional-pad picture.
- On the buttons page a gamepad's axes are pictures too: the left or right stick pushed the way
  the binding uses it (the stick's direction picture; the steering, a centred axis, shows the
  stick's left-right picture), a trigger the LT / RT (L2 / R2) picture. The axes of a joystick or
  wheel stay text ("(+x)", "(-rz)"), as the page cannot know what they are.
- The race's leave question shows the pictures of the buttons that answer yes and no in its own text, after the key
  letters: "RETIRAR? (s [cross]/n [circle])".
  - The buttons are the controller's menu enter and back: what the profile binds, else the controller's default.
  - The letters are found in the text's last "(a/b" group, so any language works. A third letter, "(a/b/c", gets the
    third answer's picture when that answer is offered. A text without such a group gets the pictures and the words
    "yes" and "no" on a dark plate under it.
  - The question is drawn over the frame in its own font on a dark plate, centred where the question is, and grows
    with the screen (the screen's height over 600, as the HUD's pictures and the timer's digits do). The pictures are
    as tall as the text's capitals and centred on them.
  - With numbers or the keyboard the question is the original's.
- The advanced page's "buttons in the quit question" switch (`quit_pictures` in `rc2k.toml`) turns these pictures off:
  the question is then the original's.
- The same switch covers the roadside tyre change's prompt ("press a button to stop"). With a controller that has
  pictures, the picture of the button that stops the gauge follows the prompt, as tall as its capitals, the text and
  picture centred together. Any of the eight button actions of the race ends the gauge, so the first one the profile
  binds, gear up first, is shown. With the keyboard, numbers or the switch off the prompt is the original's text.

### The H shifter

The controller page's "H shifter" switch (on or off, as the original's "ACT LABS RS Shifter"
switch was) says the controller has a gear lever with its gears on buttons or hat directions
(a wheel's separate shifter, such as the Fanatec one). With it on, the buttons page lists eight
more rows after the others: gear 1 .. gear 7 and reverse, each learnt like the button rows (a
button or a hat direction; the page asks for it for five seconds). In a race the first of
those, in that order, whose input is held is the gear asked for; taking the lever out of a gate
asks for neutral. With no gate held the gear up and gear down bindings work as without the
shifter, so a wheel's paddles or sequential lever can be used beside it. A
profile with no gear bound at all reads the shifter by a fixed layout: buttons 6, 7, 1 and 2 are gears 1 .. 4, the hat
up, left and down gears 5 .. 7, and the hat right reverse. With the switch off the rows are
hidden and the hat and buttons mean what they are bound to.

The switch belongs to the controller, not to the player: it is kept in the player's profile for
that controller (`shifter`, see [Options files](Options-files)), so a pad used on its own does not
inherit the wheel's switch. With no controller chosen the row is not shown. The original's
"controller mode" value is kept in the saved file but not read.

### Profiles

Each player keeps a **profile for every controller** they have used (the 16 most recently used; a
17th makes the one used longest ago go): what its axes, buttons and
hat directions do, so changing from a pad to a wheel and back needs no new set-up. A profile is
made the first time a player uses a controller:

- a gamepad: the left stick steers, the right trigger accelerates, the left trigger brakes, the
  D-pad steers too, and the buttons A, X, B, Y are gear up, gear down, handbrake and camera, and Back (Select, View) the lights;
- a wheel (SDL's type says so): the first axis steers, buttons 1 to 4 are gear up, gear down, handbrake and
  camera; the pedals are learnt;
- any other joystick: the first axis steers, the second accelerates up and brakes down, buttons 1 to 4 as a
  wheel's.
- a controller known by name starts with its own bindings instead. Known: the **FANATEC Wheel**
  (a Fanatec base with a PlayStation rim): the wheel over 270 degrees of its 900, the throttle and
  brake pedals (both resting high), the paddles for gear up and down, circle the handbrake,
  triangle the camera, options the pause, share the lights, the H shifter on, and in the menus
  cross enters, circle goes back, square is the third answer and the D-pad moves.

Steering, accelerating and braking can be bound to an **axis**: the whole of a centred axis
(steering), a pedal (from the end it rests at), or one side of a centred axis. Every control can
be bound to a **button** or a hat direction instead; a button gives all of the control at once.
The original's axis modes, the two dead zones of its controller page and the DirectInput
properties have no effect on a controller; each axis has its own settings in the
profile instead:

| Setting | Meaning |
| --- | --- |
| dead zone | Per mille of the travel from the rest that reads nothing. |
| range | Per mille of the travel that gives all of it: 1000 is all of it, 300 gives full lock at 30 % of the way (a wheel's rotation is then 30 % of its full rotation, 270 degrees for 900). |
| sensitivity | The axis page's "response curve", -100 to 100: 0 is linear; above 0 the axis is softer near its rest and sharper at the end, below 0 the other way round. |
| invert | The axis the other way round. |

A profile has `wheel` (true for a wheel; the axes list switches it) and `full_rotation_degrees`
(900 unless changed), for showing a wheel's range in degrees and, with the driver hidden (the graphics
page's "driver seen from inside"), for turning the car's steering wheel (a mod's car's too, if its model has one that turns) exactly as far as yours: half the
full rotation at the end of the axis, whatever its dead zone and curve. It stops at the end of the range,
where the car is at full lock, however much further yours is turned. Profiles are in the options file
([Options files](Options-files)); the controller pages show the controls' bindings from them
and "Undo changes" puts the page's profile back as it was when the page was entered.

The choice is kept per player with the options.

A controller plugged in while the program runs is added to the list as soon as SDL reports it,
so it can be chosen on the controller pages and driven with at once, without a restart. One
unplugged keeps its place and reads as at rest; plugged back in, it takes that place again, so a
player who had chosen it has it back.

The force feedback effects the game had set on it (and the strength) are made again on the returned device, so a spring or a rumble running when it left runs again.

If the controller a player is driving with goes in the middle of a race, the race pauses, as it
does when the window loses the focus: plug it in again and press one of its buttons, or press a
key to go on. A player who last drove with the keyboard is not
using the controller, so its going pauses nothing; nor does a controller nobody drives with. A
network race is never paused.

The program keeps each player's choice by which controller it is, not by its place in the list:
its name and, when it reports one, its serial number (a DualSense gives its Bluetooth address).
Two pads of the same model are told apart by their serial numbers, whatever order they are
plugged in; pads that report none are told apart by order (the first and the second of that
name). A player whose controller is not plugged in drives with the keyboard meanwhile and keeps
the choice: when the controller is plugged in, at start or later, the player has it back. A
player whose pad is away is never given another pad of the same model, which may be another
player's.

## Force feedback

The game's force feedback effects (a constant force, springs and dampers, the periodic
shakes) are played through SDL's haptic support, on the steering axis, on a device for which
SDL opens a haptic interface with such effects: in practice wheels and some joysticks. An
effect the device or SDL cannot do is noted once in `rc2k.log` and skipped; the others go on.
The strength chosen on the controller set-up page is the device's gain where SDL has one for it;
for a device without (many wheels, the Fanatec ones among them) each effect's force is scaled by
it instead.

A gamepad that has only rumble motors (an Xbox pad, a DualSense and most others) rumbles
instead: the game's engine and surface shakes as the light motor, its knocks, landings and
slow shakes as the heavy one, at the strength chosen on the controller set-up page ("force
feedback"; off, the pad stays still). The springs and dampers that hold a wheel straight have
nothing to shake on a pad and are left out. While the race is paused, or a question is on the
screen, the pad is still. To use it, choose the pad as the player's controller and raise its
force feedback from off.

### Engine vibration

The original's force feedback has one part that comes from the engine and not from the road: when
the car is nearly still (the first wheel sum at 5 or less, a car at a standstill, or crawling, or
pushed against a wall) its surface effect, a periodic shake, is not the road's but follows the
engine revs, their square, so a wheel buzzes while the engine idles and more as it is revved. The
controller page's "engine vibration" row (on at first: the original's feel; one setting for each
player and controller, kept in the player's profile) switches that part off. With it off, the
shake of a car nearly still is not asked for (the game's silent row of the effect, no
magnitude), on a wheel and on a pad's rumble motors alike.

The road's part is as it was with the switch on or off: the surface's shake once the car moves, the
knocks, the landings, the springs and dampers that steer the wheel and the changes of speed. The
springs and dampers a car nearly still has are the same either way. The row is greyed out for a
device without force feedback. It changes only what the device is told: the car does the same
whichever way it is set.

## The touch screen (Android, iOS)

On a phone or tablet the touch screen is a gamepad of its own, listed as "Touch screen". The first player drives
with it when they have no other controller chosen. [Android](Android) has the rest.

### In a race

The screen shows the controls over the picture:

| Control | Where | Does |
| --- | --- | --- |
| a finger anywhere in the left part, moved left or right | left | steers. Past the full lock the middle follows the finger, so letting go of the lock is easy. |
| GO, BRAKE | right | the pedals |
| HAND | right | the handbrake |
| +, - | right, and again on the left under the pause for the other hand | the gears |
| CAM | | the camera |
| LIGHTS | under CAM | the lights |
| II | | the pause: it asks to leave the stage, as Escape does |

- Several fingers work together. A finger that goes down on a pedal keeps it while it drifts off the button.
- While the question to leave (or the pause) is up, the controls are hidden and two big buttons are shown in their
  place: YES and NO in the game's language. The plain pause has one, CONTINUE. A tap on YES is the A button (Enter), a
  tap on NO the B button (Escape), and a tap anywhere else does nothing.

### In the menus

| Gesture | Does |
| --- | --- |
| a drag up or down | moves along the list the way the finger goes: a drag up moves the highlight up |
| a drag sideways | moves the value or the carousel with the finger: a drag to the left brings the next one |
| a single tap, anywhere | chooses what is highlighted. It acts a fifth of a second after the finger lifts, so that the first tap of a double tap never chooses. |
| a double tap, or the Android back button | goes back, as Escape does |

- Nothing else acts: a tap on an item does not choose it unless it is the highlighted one, and a tap beside a list does
  not go back. A tap acts only on the screen it went down on.
- On the save code page (a page of codes, not a carousel) and in the replay viewer a sideways drag goes the finger's
  way: a drag to the right is Right.

### A real controller beside it

A real controller can take over from the touch screen and give it back, in the menus and in a race.

- The first press of a button (or a stick pushed, or a trigger) on a real gamepad makes the first player drive with
  that gamepad and hides the overlay. The bindings are those the player set for it on the controller page, or the
  defaults if there are none.
- A finger put down in a race, or the gamepad being unplugged, gives the player the touch screen again and brings the
  overlay back.
- The switch in a race sets the car's device up again as the race's start does and lets go of every pedal, so nothing
  stays held.
- Only the first player switches. A controller the player chose on purpose for someone else is left alone.

### Vibration

The touch screen's pad counts as a force feedback pad: while the first player drives with it, the phone's own motor
vibrates for the game's rumble.

- The effects are those a pad's motors get, mixed down to the phone's one motor as pulses.
- A pulse's strength follows a square-root curve of the rumble's level, so ordinary effects are felt and a full one is
  the motor's full strength. Very light rumble gives nothing.
- A pulse lasts from 60 ms for a light rumble to 160 ms for the strongest. That outlasts the 120 ms between pulses, so
  a strong rumble runs steadily.
- It follows the force feedback switches the pads use: the force feedback strength on the controller page, and
  `noforcefeedback` in `var/ral.cfg`.
- Android uses the phone's vibrator through SDL (the VIBRATE permission is in the manifest). iOS plays each pulse as a
  continuous Core Haptics event of low sharpness (a rumble, not a tap), and falls back to UIKit's impact feedback on a
  phone without Core Haptics.

## The handheld

On the Anbernic RG34XXSP the built-in pad is the only input:

- the menus work as in the table above (A enters, B goes back);
- for driving, the built-in pad is chosen as the player's controller in the game's controller
  set-up, like any other pad;
- MENU + START leaves the game (the device has no window to close).

## Good to know

- With two players on one machine, each player has their own keys and their own controller.
- The debug window's keys (Ctrl+F9 to Ctrl+F12) are taken before the game sees them
  ([The debug window](The-debug-window)).
- How input travels from a device to a car is described in [Input](Input).
