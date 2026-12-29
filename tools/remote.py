#!/usr/bin/env python3
"""Drives a `remote` build of the game for automated tests (src/remote/driver.rs).

    remote.py build [--handheld]         builds the binary with the `remote` feature
    remote.py start [--software] [--fresh] [--profile] [-- game switches]    starts it (PC: on a copy of var and savedata; the words after -- go to the game, e.g. a launch);
                                         the GPU renderer is the default (--gpu is kept: the same),
                                         --software forces the rasteriser (RC2K_RENDERER=software)
    remote.py key Return [ms]            a key press (SDL's scancode names); ctrl+S a chord with Ctrl held
    remote.py text Rafael Gonçalves      text typed as SDL's text input gives it (into a field being edited)
    remote.py uitext TEXT                text typed into a field of the debug window's panels (the stage editor's)
    remote.py down W / up W              a key held
    remote.py pad a [ms]                 a gamepad button (menus)
    remote.py mouse X Y [1|3 down|up]    the mouse moved to a place of the window, with a button (1 left, 3 right) pressed or released there
    remote.py wheel N                    the mouse wheel turned N notches (positive: away from the user)
    remote.py padaxis righty V           the stand-in gamepad's right stick, vertical (-32768 .. 32767; the save code page scrolls)
    remote.py joy attach|detach          a plain stand-in stick plugged in or out
    remote.py joy axis n v / button n 0|1   its axes and buttons
    remote.py joy rumble                 its motors as last set (heavy light, 0 .. 65535)
    remote.py gamepad attach|detach      a stand-in gamepad (SDL's standard layout) plugged in or out
    remote.py gamepad axis n v / button n 0|1   its axes (0 left x, 1 left y, 2 right x, 3 right y, 4 left trigger, 5 right
                                         trigger; triggers rest at -32768) and buttons (SDL's gamepad numbers: 0 south, 1 east,
                                         2 west, 3 north, 4 back, 6 start, 7 / 8 the sticks, 9 / 10 the shoulders, 11 .. 14 up down left right)
    remote.py shot name                  the next frame to <folder>/shots/name.png
    remote.py window W H / wshot name    the window's size set / the window's own pixels (side space of the menus) to shots/name.png
    remote.py time n                     the arcade's countdown set to n
    remote.py ghost on|off               ghost mode for this machine's races, the one in hand and those started after (cars pass through each other, near ones see-through)
    remote.py clock n                    the race clock set to n hundredths of a second
    remote.py state                      frames, race flag, menu, item, speed, time, place, cars, the surface kind under the car's five ground points (5 is water), and the arcade figures: countdown, place, the stand counters of a failed drive train and of no time, the drive train failed, the outcome word
    remote.py pace start / pace          the time between frames counted from now / told: how many frames, the slowest, how many over 33 ms, the slowest few as ms@frame
    remote.py carplace                   the first car's place in the race (metres: x, height, z)
    remote.py damage                     the player's car's damage words as the race has them (the parts a service repairs; the engine first, the tyres last)
    remote.py setup                      the player's car's setups as the race has them (tyre, brake balance, ride height, stiffness, steering, gear ratio)
    remote.py lit                        the course faces the car has touched: object slot, kind, contact kind, the bytes a touch moves (turn, count, way, tilt) and the offset a knock gave
    remote.py renderer gpu|gl|software   swaps the 3D's renderer in game (desktop); the answer names the one that runs
    remote.py chat                       the lobby chat box's lines, joined by |
    remote.py clipset FILE / clipget FILE / camframe PGM   the save code page's clipboard set from a file / written to a file, and the stand-in camera's frame (RC2K_FAKE_CAMERA=1; a binary PGM)
    remote.py invite HOST                an accepted invitation pretended (TCP/IP, no Steam): the menus join the first session of HOST
    remote.py wait COND.. [secs]         polls state until every COND holds (menu!=Some(MenuId(5)), item=3,
                                         race=1, screen_frames>=20; ops = != >= <= > < ; default 10 s);
                                         exit 0 when met, 1 with the last state on timeout
    remote.py press KEY [secs]           a key press, then waits (default 5 s) for menu / item / race to change
                                         and the new screen to draw SETTLE frames; exit 1 when nothing changed
    remote.py pilot seconds              the game's computer driver drives the player's car, with a trace
    remote.py steer N|off                the computer driver's steering word forced (-512 .. 511: a car put on a kerb at an angle), or given back
    remote.py follow SPEED X Z X Z ... | follow | follow off   the car driven along a path (metres) at a steady speed (the state's unit) / what it felt so far: the largest jump of its vertical speed between frames and where, of a wheel's squeeze, frames with wheels off, the slowest once up to speed, the farthest off the path, whether the end is reached / the wheel given back
    remote.py drive on|off               the game's computer driver at the player's wheel, or not
    remote.py counting on|off            (test only) a race the computer drove counts for the records all the same
    remote.py speed N                    the game's clock speed, 1 to 16 times the wall clock (the debug window's game speed)
    remote.py hurt [SHARE]               the viewed car hurt: its four parts that fall when hit come off and its eight dent marks are put at SHARE (0 to 1, default 0.8)
    remote.py puncture                   the viewed car's four tyres lost: standing in neutral for three seconds starts the roadside tyre change
    remote.py pause                      the race paused as when the window loses its focus: it waits for a key (key Return ends it)
    remote.py teleportat X Y Z DEG       the first player's car put at a place (metres) and heading (degrees), at rest
    remote.py teleport N                 the first player's car put on checkpoint N (the debug window's teleport)
    remote.py debugui                    the debug window shown or hidden (Ctrl+F11)
    remote.py nettab                     the debug window's Network tab selected (with debugui)
    remote.py netdrop MS                 this machine's race messages held back for MS ms (a network race)
    remote.py netbad                     the next race message with a limited field is sent with an impossible value
    remote.py nethealth                  the network race's totals, a line a player
    remote.py editor MOD MODE TARGET     the stage editor opened on a mode of a mod and a target its program builds the course of, from any menu
    remote.py ending finale|demo         the arcade finale or the credits' demonstration run as the menus run them (tests of their screen size)
    remote.py editorlist                 the stage editor's list of stages opened from any menu (a key then chooses: Return takes the one marked)
    remote.py editorcam X Y Z YAW PITCH  the open editor's camera put at a place (metres), looking along yaw / pitch (degrees; yaw 0 looks along +z)
                                         (the text of the Tools panel's "Copy view" is these five numbers: `editorcam "X Y Z YAW PITCH"` goes back to it)
    remote.py editorat X Y Z / editorpoint N   the window's pixels of a place (metres) / of a point of the course (and its place), once the editor has drawn a frame
    remote.py editorray X Y                    the view's ray (origin and direction, metres) through a pixel of the window
    remote.py editorpick X Y                   the faces under a pixel of the window, nearest first: number, class, type byte, switches, place (metres)
    remote.py editorbelow X Z                  the faces a ray straight down meets at a place (metres), as editorpick lists them
    remote.py editorgaps X Z R   the gaps in red within R metres of a place (x, z): the face and the ends of each stretch
    remote.py editoroverlaps X Z R|all   the pairs of faces lying on each other within R metres of a place (x, z), or over the whole course: how many, the time, the first few (upper face, lower face, area, place)
    remote.py editornear X Z R                 the drawn faces with a corner within R metres of a place (x, z): how many, the first few with class and heights
    remote.py editorface N / editorsound   a face's textures, the picture over's opacity at its corners, switches and corners (points, metres, window), its own picture corners when it has them / the first car's engine sound (distance, volume factor)
    remote.py editorfades                how many faces have a fade sheet's texture or a second picture blended along the face, and where some are (metres)
    remote.py editorcar                  the first car's place (metres), heading, pitch and roll (degrees)
    remote.py editorcheckpoint N         the camera put behind checkpoint N of the route, looking along it (the sections' preview follows); the checkpoint's place
    remote.py editorsections             the sections the editor holds, the checkpoint the camera is at, and whether the look shown is the preview's
    remote.py editorpace [set DIR N KEY VALUE | add DIR AT CALL | remove DIR N | before-start | list DIR on|off | swap | import | suggest | take DIR all|N,N.. [replace] | undo | redo]
                                         the pace notes the editor holds, or a change of them (DIR forward|backward, N from 1)
    remote.py editorobject KIND          the New object tool up with the object of that kind chosen (as a click on its picture)
    remote.py editorline N               the Lines tool up with line N the one being edited (Return then applies it)
    remote.py editorline point N [M] | button section | button sidewalks-both | button reverse | button ends-on|ends-off | button start-here|start-off|finish-here|finish-off | button relay|relay-yes | button wallway (the snapped wall's way: its length and places) | button junction t|fork|crossroads|square-corner [left|right] | pick TARGET | give N | attach start|end [ROAD] (a wall line's: the Nth wall end offered) | attach-offers start|end (a wall line's, with their distances) | detach start|end | height M|clear|M slope   a point of the line (or points N to M) chosen / the chosen point's section started / a junction of the palette placed on the chosen point / a Pick... button pressed (line-road, section-verge, ...)
    remote.py editorobjects [KIND|all [COUNT]]     the objects on the course (face, kind, turn, place, window pixels), the nearest the camera first
    remote.py editorslot N               the scene's object slot N: the kind loaded into it and how many faces its model has
    remote.py editornewscene on|off      the next second phases of a mod's program shown by a new scene whatever they did (the fallback path), or not
    remote.py editorscene                the scene's faces against the editor's image: how many show another look or corners, and the first few
    remote.py editorput TEXTURE          the texture put on the selected faces (as a click on it in the browser)
    remote.py editoraddpicture FILE      a picture file added to the stage as a texture (like the browser's button; made like the texture chosen last)
    remote.py editoraddasset ID          a picture a mod adds, by its id (mod/name), added as a texture like the one chosen last, with the surface the mod names
    remote.py editortarget own|over      the next texture put goes on the faces' own picture or on the picture over it (the browser's radio buttons)
    remote.py editorchoose KIND          a texture of the game chosen by its kind, as a click on it in the list (added to the course's table first when it lacks it)
    remote.py editorpicture BUTTON       a Picture section button pressed (turn-left, turn-right, flip-along, flip-across, lay-along, from-above, repeat-2, repeat-half, mirror-across[-off], mirror-up-down[-off], shift-left/right/up/down)
    remote.py editormap [open|close]     the map window opened or closed; where its picture lies on the window (x y w h in pixels), its view and the camera's place on it
    remote.py editormakepicture [save]   the Stage details "Make the map" button pressed (the map shown on the question), or written at once with save
    remote.py editordetails [set FIELD TEXT | save]  the Stage details: what is typed and whether it is saved; a field typed (description, length, temperature, start, total, or arcade as numbers with commas); or the window's "Save the details" pressed
    remote.py editorrepair [press N | go N | picture NUMBER PATH]  the Repair window: what is wrong with the stage, one line a fault; the button of fault N pressed; its place gone to; or the file typed for the missing picture NUMBER (press N then puts it in)
    remote.py editornewstage NAME        a copy of the open stage made as the new stage NAME of the mod, as the New stage form's Create does
    remote.py editormeasure [start|cancel]  the Stage details "Measure with the game's driver": started or stopped; the answer says how it stands (running and its percent, failed and why, or the measured times and the fields they filled)
    remote.py quit                       the game asked to close as its window's close button does, and left running: the editor asks first when something is unsaved (stop ends it whatever it answers)
    remote.py editorinfo                 the editor's camera, tool, mode, picks, whether the stage is saved ("save: saved", "unsaved", "unsaved, asked about (...)" while the question before closing is up, or "being written") and message
    remote.py editorbumps [KEY VALUE ..] the Sculpt tool's Bumps stroke up, its settings set as the Item panel sets them (place box|outline|brush|road,
                                         shape rolling|mounds|hollows, height, size, detail, seed, edge, clear, radius, side both|left|right, from, to,
                                         bandedge); the answer says the settings and how many points the bumps shown move
    remote.py log [n]                    the game's log, last n lines
    remote.py alive                      exit 0 while the program runs, 1 once it has ended (works on a build without the `remote` feature)
    remote.py stop                       quits, then ends it

--handheld (or RC2K_REMOTE_HOST=root@address) drives the handheld over SSH; its address and key
come from RC2K_REMOTE_HOST / RC2K_REMOTE_KEY, else ANBERNIC_HOST / ANBERNIC_KEY in deploy.local. There var and
savedata are put back on stop, as the folder is the real one. On a Mac it runs there as on the
PC (the game's folder ~/rally, or RC2K_REMOTE_INSTALLED).
"""
import math, os, shlex, shutil, struct, subprocess, sys, time, zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOME = os.path.expanduser(os.environ.get('RC2K_REMOTE_HOME', '~/.cache/rc2k_remote'))  # a second copy: another folder
GAME = HOME + '/game'
# Run on a Mac itself (over SSH from elsewhere: `ssh mac rc2k_src/tools/remote.py ..`): the
# game's folder there is RC2K_REMOTE_INSTALLED (default ~/rally, as build.sh mac).
MAC = sys.platform == 'darwin'
INSTALLED = os.path.expanduser(os.environ.get('RC2K_REMOTE_INSTALLED',
                                              '~/rally' if MAC else '~/.local/share/rally-championship'))
SHOTS = HOME + '/shots'
# The Mac build in Darling on Linux (RC2K_REMOTE_DARLING=its prefix; a test build linked with
# RC2K_MAC_WEAK_FRAMEWORKS): started by `darling shell`, it sees this machine's files under
# /Volumes/SystemRoot. Its game folder needs its own files (a symlink's target would be
# Darling's).
DARLING = os.environ.get('RC2K_REMOTE_DARLING')
# The Windows build under Wine (RC2K_REMOTE_WINE=the Wine prefix): the game folder holds rc2k.exe
# and its DLLs, and the game reads the remote folder by its Z: path.
WINE = os.environ.get('RC2K_REMOTE_WINE')
# A device over SSH (the handheld, the Steam Deck: the game started from Steam by its run.sh,
# which sets RC2K_REMOTE). Its address and key are never written here: RC2K_REMOTE_HOST and
# RC2K_REMOTE_KEY, else ANBERNIC_HOST and ANBERNIC_KEY of the untracked deploy.local in the
# repository's root (the names build.sh handheld reads). RC2K_REMOTE_GAME is the
# game's folder there.
DEVICE_GAME = os.environ.get('RC2K_REMOTE_GAME', '/userdata/roms/ports/rally')
DEVICE_REMOTE = '/tmp/rc2k_remote'


def deploy_local():
    """deploy.local's NAME=value lines (bash style: `export`, quotes and a trailing comment allowed)."""
    values = {}
    try:
        lines = open(ROOT + '/deploy.local').read().splitlines()
    except OSError:
        return values
    for line in lines:
        try:
            words = shlex.split(line, comments=True)
        except ValueError:
            continue
        if words and words[0] == 'export':
            words = words[1:]
        if len(words) == 1 and '=' in words[0]:
            name, value = words[0].split('=', 1)
            values[name] = value
    return values


def device_setting(remote_name, local_name, what):
    """A device's setting from the environment, else from deploy.local; neither: stops."""
    value = os.environ.get(remote_name) or deploy_local().get(local_name)
    if not value:
        sys.exit(f'remote.py: no {what} for the device: set {remote_name}, or {local_name} in {ROOT}/deploy.local')
    return os.path.expanduser(value.replace('$HOME', '~').replace('${HOME}', '~'))


def host():
    if '--handheld' in sys.argv:
        sys.argv.remove('--handheld')
        return device_setting('RC2K_REMOTE_HOST', 'ANBERNIC_HOST', 'address (user@address)')
    return os.environ.get('RC2K_REMOTE_HOST')


HOST = host()
KEY = device_setting('RC2K_REMOTE_KEY', 'ANBERNIC_KEY', 'SSH key file') if HOST else None
FOLDER = DEVICE_REMOTE if HOST else HOME + '/ctl'


def ssh(command, data=None):
    return subprocess.run(['ssh', '-i', KEY, '-o', 'BatchMode=yes', HOST, command], input=data,
                          capture_output=True, check=False)


def put_cmd(line):
    if HOST:
        ssh(f'cd {FOLDER} && cat > cmd.new && mv cmd.new cmd', (line + '\n').encode())
    else:
        with open(FOLDER + '/cmd.new', 'w') as f:
            f.write(line + '\n')
        os.rename(FOLDER + '/cmd.new', FOLDER + '/cmd')


def replies():
    if HOST:
        return ssh(f'cat {FOLDER}/reply 2>/dev/null').stdout.decode(errors='replace')
    try:
        return open(FOLDER + '/reply').read()
    except FileNotFoundError:
        return ''


def process(pid):
    """A local process's state letter and program name; None when it is gone (/proc on Linux,
    ps on macOS)."""
    if MAC:
        out = subprocess.run(['ps', '-o', 'stat=,comm=', '-p', str(pid)], capture_output=True, text=True).stdout
        if not out.strip():
            return None
        state, comm = out.split(None, 1)
        return state[0], os.path.basename(comm.strip())
    try:
        stat = open(f'/proc/{pid}/stat').read()
        return stat.split(') ')[1][0], open(f'/proc/{pid}/comm').read().strip()
    except OSError:
        return None


def running():
    if HOST:
        return ssh('pgrep -x rc2k_remote').returncode == 0
    if DARLING:
        return darling_game() is not None
    try:
        found = process(int(open(HOME + '/pid').read()))
    except (OSError, ValueError):
        return False
    return found is not None and found[0] != 'Z'


def darling_game():
    """The program under `darling shell` (named `main` there, its starter gone at once): found
    by its command line and folder; None when it is gone."""
    for entry in os.listdir('/proc'):
        try:
            line = open(f'/proc/{entry}/cmdline', 'rb').read()
            if line.startswith(b'./rc2k\0') and os.readlink(f'/proc/{entry}/cwd') == GAME:
                return int(entry)
        except (OSError, ValueError):
            pass
    return None


def ask(command, timeout=20):
    # Checked before the command is written: a copy that is running but not the one the pid
    # file names would otherwise take a command reported as not run.
    if not running():
        sys.exit(f'the game has ended ("{command}" not run): remote.py log')
    number = str(int(time.time() * 1000) % 100000000)
    put_cmd(f'{number} {command}')
    end = time.time() + timeout
    while time.time() < end:
        if not running():
            sys.exit(f'the game has ended ("{command}" not run): remote.py log')
        for line in replies().splitlines():
            if line.startswith(number + ' '):
                return line[len(number) + 1:]
        time.sleep(0.02)
    sys.exit(f'no answer to "{command}" in {timeout} s: is the game running? (remote.py log)')


def png(raw, width, height, out, full=False):
    step = 2 if width > 1000 and not full else 1
    size = len(raw) // (width * height)
    rows = []
    for y in range(0, height, step):
        row = bytearray([0])
        at = y * width * size
        line = raw[at:at + width * size]
        if size == 2:  # a 16-bit screen (the installer): 5, 6, 5
            for x in range(0, width, step):
                v = line[2*x] | line[2*x+1] << 8
                row += bytes(((v >> 8) & 0xF8, (v >> 3) & 0xFC, (v << 3) & 0xF8))
        else:
            row += bytes(b for x in range(0, width, step) for b in (line[4*x+2], line[4*x+1], line[4*x]))
        rows.append(bytes(row))
    def chunk(kind, body):
        return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))
    with open(out, 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width // step, len(rows), 8, 2, 0, 0, 0))
                + chunk(b'IDAT', zlib.compress(b''.join(rows), 6)) + chunk(b'IEND', b''))


def shot(name):
    answer = ask(f'shot {name}')
    if answer.startswith('error'):
        sys.exit(answer)
    width, height = map(int, answer.split())
    if HOST:
        raw = ssh(f'cat {FOLDER}/{name}.raw; rm -f {FOLDER}/{name}.raw').stdout
    else:
        path = f'{FOLDER}/{name}.raw'
        raw = open(path, 'rb').read()
        os.unlink(path)
    os.makedirs(SHOTS, exist_ok=True)
    out = f'{SHOTS}/{name}.png'
    png(raw, width, height, out)
    print(out)


def window_shot(name):
    """The window's own pixels (what the player sees, the menus' side space too) in full size."""
    answer = ask(f'wshot {name}')
    if answer.startswith('error'):
        sys.exit(answer)
    width, height = map(int, answer.split())
    if HOST:
        raw = ssh(f'cat {FOLDER}/{name}.raw; rm -f {FOLDER}/{name}.raw').stdout
    else:
        path = f'{FOLDER}/{name}.raw'
        raw = open(path, 'rb').read()
        os.unlink(path)
    os.makedirs(SHOTS, exist_ok=True)
    out = f'{SHOTS}/{name}.png'
    png(raw, width, height, out, full=True)
    print(out)


def build():
    if HOST:
        subprocess.run(['tools/anbernic/run.sh', 'cargo', 'build', '--release', '--target', 'aarch64-unknown-linux-gnu',
                        '--features', 'remote', '--bin', 'rc2k'], cwd=ROOT, check=True)
        data = open(ROOT + '/target/a64-linux/aarch64-unknown-linux-gnu/release/rc2k', 'rb').read()
        ssh(f'cat > {DEVICE_GAME}/rc2k_remote; chmod +x {DEVICE_GAME}/rc2k_remote', data)
    else:
        target, folder = ('x86_64-unknown-linux-gnu', 'target/linux-remote')
        if MAC:
            target, folder = (os.uname().machine.replace('arm64', 'aarch64') + '-apple-darwin', 'target/mac-remote')
        env = dict(os.environ, CARGO_TARGET_DIR=folder)
        subprocess.run(['cargo', 'build', '--release', '--target', target, '--features', 'remote',
                        '--bin', 'rc2k'], cwd=ROOT, env=env, check=True)
        os.makedirs(GAME, exist_ok=True)
        shutil.copy(f'{ROOT}/{folder}/{target}/release/rc2k', GAME + '/rc2k.new')
        os.replace(GAME + '/rc2k.new', GAME + '/rc2k')


def set_network_port(path, port):
    """Sets `port` in the [network] section of the options file at `path` (added if missing)."""
    import re
    if not os.path.exists(path):
        # A partial options file would replace the copied var's settings with defaults: leave it.
        print(f'RC2K_REMOTE_NET_PORT ignored: no {path} yet')
        return
    text = open(path).read()
    head = re.search(r'(?m)^\[network\]\n', text)
    if not head:
        text += f'\n[network]\nport = {port}\n'
    else:
        end = re.search(r'(?m)^\[', text[head.end():])
        section = text[head.end():head.end() + end.start()] if end else text[head.end():]
        if re.search(r'(?m)^port = ', section):
            section = re.sub(r'(?m)^port = .*$', f'port = {port}', section, count=1)
        else:
            section = f'port = {port}\n' + section
        text = text[:head.end()] + section + (text[head.end() + end.start():] if end else '')
    open(path, 'w').write(text)


def lock_free(seconds):
    """Waits up to `seconds` for the game folder's single-copy lock (rc2k.lock) to be let go, as it
    is when a copy ends; a copy whose main thread is gone but whose other threads still wind up
    (shown as a zombie) holds it, and a new copy started then is refused. True when it is free
    (or cannot be looked at: a device, Wine, Darling)."""
    if HOST or WINE or DARLING:
        return True
    import fcntl
    path = GAME + '/rc2k.lock'
    end = time.time() + seconds
    while True:
        try:
            with open(path, 'w') as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return True
        except BlockingIOError:
            if time.time() >= end:
                return False
            time.sleep(0.1)
        except OSError:
            return True


def start(software, fresh, profile=False, game_args=()):
    renderer = 'RC2K_RENDERER=software ' if software else ''
    if os.environ.get('RC2K_FAIL_RENDERER'):  # start-up steps made to fail, to test the fallbacks
        renderer += f"RC2K_FAIL_RENDERER={os.environ['RC2K_FAIL_RENDERER']} "
    if os.environ.get('RC2K_GPU_CUT'):  # diagnostic: kinds of GPU work removed, comma list (the GPU backends; live on the PC in the debug window's GPU tab)
        renderer += f"RC2K_GPU_CUT={os.environ['RC2K_GPU_CUT']} "
    if profile:
        renderer += 'RC2K_PROFILE=1 '
    if os.environ.get('RC2K_GPU_TIME'):  # every n-th frame waited for, the GPU's own time logged (handheld)
        renderer += f"RC2K_GPU_TIME={int(os.environ['RC2K_GPU_TIME'])} "
    for name in ('RC2K_SEETHRU_AREA', 'RC2K_SEETHRU_DUMP'):  # see-through area diagnostic (render/seethru.rs)
        if os.environ.get(name):
            renderer += f"{name}={os.environ[name]} "
    if os.environ.get('RC2K_SLOW_FRAMES'):  # log each frame in a race slower than this many ms
        renderer += f"RC2K_SLOW_FRAMES={int(os.environ['RC2K_SLOW_FRAMES'])} "
    if os.environ.get('RC2K_SHOT_CLOCKS'):  # a replay's frames saved after these ticks (src/remote/driver.rs)
        renderer += f"RC2K_SHOT_CLOCKS={','.join(str(int(c)) for c in os.environ['RC2K_SHOT_CLOCKS'].split(','))} "
    if os.environ.get('RC2K_DUMP'):  # the n-th big flush's commands to rc2k_frame_dump.bin
        renderer += f"RC2K_DUMP={int(os.environ['RC2K_DUMP'])} "
    for switch in ('RC2K_MIRROR_BESIDE', 'RC2K_MIRROR_ALWAYS', 'RC2K_DRAW_SERIAL', 'RC2K_PLAYERS_BESIDE', 'RC2K_CAR_PART', 'RC2K_CANVAS_CHECK', 'RC2K_DAY_LIGHT'):  # the mirror beside (0: after), shown, parts serial, the players' views beside, the car on a helper, the canvas rows' check, every scene in the plain light (review pictures of night stages)
        if os.environ.get(switch):
            renderer += f'{switch}={int(os.environ[switch] != "0")} '
    if os.environ.get('RC2K_LOAD_TIMES'):  # a stage load's step times in the log (src/race/load_times.rs)
        renderer += 'RC2K_LOAD_TIMES=1 '
    if os.environ.get('RC2K_FRAMES'):  # the program ends itself after this many frames (src/bin/rc2k.rs)
        renderer += f"RC2K_FRAMES={int(os.environ['RC2K_FRAMES'])} "
    if HOST:
        # the player's var and savedata kept whole before the run (copied aside, then renamed in
        # one step), so a failed copy never passes for a kept one
        # a copy already running keeps the single-copy lock: a second would end at once and the
        # first (with its own switches, or none) would go on being driven
        begun = ssh('if pgrep -x rc2k_remote >/dev/null; then echo "a copy is running: stop it first"; exit 1; fi; '
            f'rm -rf {FOLDER}; mkdir -p {FOLDER}; cd {DEVICE_GAME} || exit 1; '
            'if [ ! -d .remote_kept ]; then rm -rf .remote_kept.new; mkdir .remote_kept.new && '
            'cp -r var savedata .remote_kept.new/ && mv .remote_kept.new .remote_kept || '
            '{ echo "could not keep var and savedata: not started"; exit 1; }; fi; '
            # the front end paused while the game runs: Knulli's EmulationStation (it holds the
            # screen and the pad), or the stock OS's launcher
            # (the patterns in brackets do not match this shell's own command line)
            '{ pgrep -f "^[e]mulationstation"; pgrep -f "[l]oadapp.sh" | head -1; pgrep -f "[d]menu_ln" | head -1; } > /tmp/rc2k_paused; '
            'kill -STOP $(cat /tmp/rc2k_paused) 2>/dev/null; pkill dmenu.bin; sleep 1; '
            # Knulli's sound server (PipeWire) is found through this; the stock OS has none
            '[ -S /var/run/pipewire-0 ] && export XDG_RUNTIME_DIR=/var/run; '
            # silent, as on the PC, unless RC2K_REMOTE_LOUD=1 (a test about sound)
            + ('' if os.environ.get('RC2K_REMOTE_LOUD') == '1' else 'SDL_AUDIODRIVER=dummy ')
            + f'RC2K_REMOTE={FOLDER} {renderer} nohup ./rc2k_remote {" ".join(shlex.quote(a) for a in game_args)} > rc2k.out 2>&1 < /dev/null & echo started')
        if begun.returncode != 0:
            sys.exit(f'not started: {begun.stdout.decode(errors="replace").strip()}')
    else:
        if not lock_free(15):
            sys.exit(f'not started: a copy still holds {GAME}/rc2k.lock (stop it first)')
        shutil.rmtree(FOLDER, ignore_errors=True)
        os.makedirs(FOLDER)
        if not os.path.exists(GAME + '/files'):
            os.symlink(INSTALLED + '/files', GAME + '/files')
        for part in ('var', 'savedata'):
            if fresh:
                shutil.rmtree(f'{GAME}/{part}', ignore_errors=True)
            if not os.path.exists(f'{GAME}/{part}'):
                shutil.copytree(f'{INSTALLED}/{part}', f'{GAME}/{part}')
        # A network port of the copy's own (RC2K_REMOTE_NET_PORT), so a test host never takes the
        # port of a game the player runs at the same time.
        if os.environ.get('RC2K_REMOTE_NET_PORT'):
            set_network_port(f'{GAME}/var/rc2k.toml', int(os.environ['RC2K_REMOTE_NET_PORT']))
        env = dict(os.environ, RC2K_REMOTE=FOLDER, RC2K_STEAM_OFF='1')  # a test copy never starts Steam's library
        # A test copy is silent, windowless and blind to the machine's controllers and camera (no sound or
        # rumble reaching whoever uses the machine), whatever the calling shell exports;
        # RC2K_REMOTE_LOUD=1 keeps the caller's own settings, for a test about sound or pads.
        if os.environ.get('RC2K_REMOTE_LOUD') != '1':
            env.update(SDL_AUDIODRIVER='dummy',
                       SDL_CAMERA_DRIVER='dummy',  # the save code page's camera item never opens the machine's camera
                       SDL_JOYSTICK_IGNORE_DEVICES_EXCEPT='0x0000/0x0000',
                       SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT='0x0000/0x0000')
            env.setdefault('SDL_VIDEODRIVER', 'offscreen')
        if software:
            env['RC2K_RENDERER'] = 'software'
        if os.environ.get('RC2K_FAIL_RENDERER'):
            env['RC2K_FAIL_RENDERER'] = os.environ['RC2K_FAIL_RENDERER']
        command = ['./rc2k', *game_args]
        if WINE:
            env.update(WINEPREFIX=os.path.expanduser(WINE), WINEDEBUG='-all',
                       RC2K_REMOTE='Z:' + FOLDER.replace('/', '\\'))
            command = ['wine', 'rc2k.exe', *game_args]
        if DARLING:
            env['DPREFIX'] = DARLING
            # SDL's controller back ends lean on frameworks Darling only stubs.
            passed = {k: v for k, v in env.items() if k.startswith(('RC2K_', 'SDL_'))}
            passed.update(RC2K_REMOTE='/Volumes/SystemRoot' + FOLDER, SDL_JOYSTICK_MFI='0',
                          SDL_JOYSTICK_HIDAPI='0', SDL_JOYSTICK_IOKIT='0', SDL_HAPTIC='0')
            command = ['darling', 'shell', 'env'] + [f'{k}={v}' for k, v in passed.items()] + command
        with open(HOME + '/rc2k.out', 'w') as out:
            process = subprocess.Popen(command, cwd=GAME, env=env, stdout=out, stderr=out, start_new_session=True)
        open(HOME + '/pid', 'w').write(str(process.pid))
    print('started')


def stop():
    if HOST:
        try:
            put_cmd('0 quit')
        finally:
            time.sleep(3)
            # the kept copies put back only when both are there; the run's own are moved aside
            # first and dropped only once the kept ones are in place, so nothing is lost on a
            # failed step
            ssh(f'pkill rc2k_remote; sleep 1; kill -CONT $(cat /tmp/rc2k_paused) 2>/dev/null; '
                f'cd {DEVICE_GAME} || exit 1; '
                'if [ -d .remote_kept/var ] && [ -d .remote_kept/savedata ]; then '
                'rm -rf .remote_run; mkdir .remote_run; mv var savedata .remote_run/ 2>/dev/null; '
                'mv .remote_kept/var .remote_kept/savedata . && rmdir .remote_kept && rm -rf .remote_run; '
                'elif [ -d .remote_kept ]; then echo "kept copy incomplete: var and savedata left as they are"; fi')
    else:
        put_cmd('0 quit')
        end = time.time() + 3  # up to 3 s for it to quit by itself
        while time.time() < end and running():
            time.sleep(0.05)
        try:
            pid = int(open(HOME + '/pid').read())
            found = process(pid)
            if found and found[1] == 'rc2k':
                os.kill(pid, 15)
                # gone before this returns: a copy still on its way out holds the folder's lock
                # (rc2k.lock), and the next start in the folder would be refused
                end = time.time() + 10
                while time.time() < end and process(pid) and process(pid)[0] != 'Z':
                    time.sleep(0.05)
                if process(pid) and process(pid)[0] != 'Z':
                    os.kill(pid, 9)
            elif found and WINE:  # Wine's own processes for the game: its session, started apart
                os.killpg(pid, 15)
        except (OSError, ValueError):
            pass
        if DARLING and (pid := darling_game()):
            os.kill(pid, 15)
        # Gone for the next start in the folder: the lock is let go with the last thread, not with
        # the main one.
        if not lock_free(10):
            print(f'{GAME}/rc2k.lock is still held after the stop', file=sys.stderr)
    print('stopped')


def pilot(seconds):
    """The game's own computer driver at the player's car's wheel (`drive on`: the physics as
    for the player, only the controls the computer's), a trace every two seconds."""
    ask('drive on')
    end = time.time() + seconds
    raced = False  # a race seen: until then the stage may still be loading
    try:
        while time.time() < end:
            if os.environ.get('RC2K_PILOT_TIME'):  # keeps the arcade's countdown up
                ask('time ' + os.environ['RC2K_PILOT_TIME'])
            fields = dict(f.split('=', 1) for f in ask('state').split() if '=' in f)
            raced = raced or fields.get('race') == '1'
            if raced and fields.get('race') not in (None, '1'):
                print('race over', fields.get('time'), 'splits', fields.get('splits'), flush=True)
                break
            if 'speed' in fields:
                print(fields['time'], 'cp', fields['checkpoint'], 'of', fields.get('checkpoints'), 'speed', fields['speed'], 'finished', fields.get('finished'),
                      'splits', fields['splits'], flush=True)
            time.sleep(2)
    finally:
        ask('drive off')


def fields_of(text):
    return dict(f.split('=', 1) for f in text.split() if '=' in f)


def holds(fields, cond):
    for op in ('!=', '>=', '<=', '=', '>', '<'):
        if op in cond:
            name, want = cond.split(op, 1)
            break
    else:
        sys.exit(f'wait: no operator in "{cond}"')
    have = fields.get(name)
    if have is None:
        return False
    if op in ('=', '!='):
        return (have == want) == (op == '=')
    try:
        a, b = float(have), float(want)
    except ValueError:
        return False
    return {'>=': a >= b, '<=': a <= b, '>': a > b, '<': a < b}[op]


def wait(conds, seconds):
    """Polls `state` (every 50 ms) until every condition holds; returns the state, or None on
    timeout (the last state is printed to stderr)."""
    end = time.time() + seconds
    while True:
        text = ask('state')
        fields = fields_of(text)
        if all(holds(fields, c) for c in conds):
            return text
        if time.time() >= end:
            print('wait: timed out at', text[:120], file=sys.stderr)
            return None
        time.sleep(0.05)


# Frames a screen has drawn before it takes keys (the menus may ignore keys during a fade).
SETTLE = int(os.environ.get('RC2K_SETTLE', '8'))


def press(name, seconds, ms='100'):
    """A key, then until the screen reports another menu, item or race flag and has drawn SETTLE
    frames; True when it changed (a key the game ignores waits the whole time)."""
    before = fields_of(ask('state'))
    ask(f'key {name} {ms}')
    end = time.time() + seconds
    changed = False
    while time.time() < end:
        now = fields_of(ask('state'))
        if any(now.get(k) != before.get(k) for k in ('menu', 'item', 'race')):
            changed = True
            if int(now.get('screen_frames', 0)) >= SETTLE:
                break
        time.sleep(0.05)
    print(ask('state')[:60])
    return changed


def log(lines):
    if HOST:
        text = ssh(f'tail -n {lines} {DEVICE_GAME}/rc2k.log').stdout.decode(errors='replace')
    else:
        text = ''.join(open(GAME + '/rc2k.log', errors='replace').readlines()[-lines:])
    print(text, end='')


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    command, rest = args[0], args[1:]
    if command == 'build':
        build()
    elif command == 'start':
        # Words after `--` go to the game (a launch: `-- --stage langton --then quit`).
        game_args = rest[rest.index('--') + 1:] if '--' in rest else []
        own = rest[:rest.index('--')] if '--' in rest else rest
        start('--software' in own, '--fresh' in own, '--profile' in own, game_args)
    elif command == 'stop':
        stop()
    elif command == 'quit':
        put_cmd('0 quit')
    elif command == 'shot':
        shot(rest[0])
    elif command == 'wshot':
        window_shot(rest[0])
    elif command == 'window':
        print(ask(f'window {rest[0]} {rest[1]}'))
    elif command == 'pilot':
        pilot(float(rest[0]))
    elif command == 'drive' and rest in (['on'], ['off']):
        print(ask('drive ' + rest[0]))
    elif command == 'speed' and len(rest) == 1:
        print(ask('speed ' + rest[0]))
    elif command == 'puncture' and not rest:
        print(ask('puncture'))
    elif command == 'pause' and not rest:
        print(ask('pause'))
    elif command == 'hurt' and len(rest) <= 1:
        print(ask('hurt ' + ' '.join(rest)))
    elif command == 'teleportat' and len(rest) == 4:
        print(ask('teleportat ' + ' '.join(rest)))
    elif command == 'teleport' and len(rest) == 1:
        print(ask('teleport ' + rest[0]))
    elif command == 'wait':
        seconds = float(rest.pop()) if rest and rest[-1].replace('.', '').isdigit() else 10.0
        text = wait(rest, seconds)
        print(text[:80] if text else '')
        sys.exit(0 if text else 1)
    elif command == 'press':
        sys.exit(0 if press(rest[0], float(rest[1]) if len(rest) > 1 else 5.0) else 1)
    elif command == 'alive':
        sys.exit(0 if running() else 1)
    elif command == 'log':
        log(int(rest[0]) if rest else 30)
    elif command in ('steer', 'follow', 'counting', 'key', 'text', 'uitext', 'down', 'up', 'pad', 'padaxis', 'mouse', 'wheel', 'joy', 'gamepad', 'state', 'pace', 'damage', 'setup', 'lit', 'cars', 'carplace', 'time', 'ghost', 'clock', 'chat', 'renderer', 'debugui', 'nettab', 'netdrop', 'netbad', 'nethealth', 'ending', 'editor', 'editorlist', 'editorcam', 'editorat', 'editorray', 'editorpick', 'editorbelow', 'editornear', 'editorgaps', 'editoroverlaps', 'editorpoint', 'editorface', 'editorfades', 'editorcar', 'editorsound', 'editorinfo', 'editorcheckpoint', 'editorsections', 'editorpace', 'editorobject', 'editorline', 'editorobjects', 'editorslot', 'editorscene', 'editornewscene', 'editorput', 'editortarget', 'editorpicture', 'editoraddpicture', 'editoraddasset', 'editorchoose', 'editormap', 'editormakepicture', 'editormeasure', 'editorbumps', 'editordetails', 'editornewstage', 'editorrepair', 'invite', 'clipset', 'clipget', 'camframe'):
        print(ask(' '.join([command] + rest)))
    else:
        sys.exit(__doc__)


main()
