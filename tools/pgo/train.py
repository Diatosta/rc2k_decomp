#!/usr/bin/env python3
"""The training runs of a profile-guided build (tools/pgo/pgo.sh): the instrumented game does what
the game does most -- the title screens, races in the chase view, split screen and in the cockpit
(in snow and rain), a replay played and a replay rendered -- and ends by itself after a number of
frames, so that the program writes its counts as it ends.

    train.py x64|a64 [seconds]    seconds of each race (default 45)

The program trained is the program that ships (no `remote` feature: a feature changes the names
of the functions, and a profile finds a function by its name), so nothing drives it: a race is
started by the launch switches (the computer drives the other cars; the players' cars stand at the
start) and ended by RC2K_FRAMES. Each run goes through tools/remote.py (the game's folder, a copy of
the installed game's var and savedata; the handheld's front end paused while it runs).

x64 runs on this machine (headless: the caller's SDL_VIDEODRIVER, else offscreen; silent; no
controllers), in the folder RC2K_REMOTE_HOME names (default target/pgo/run), from the installed
game's files and var (RC2K_REMOTE_INSTALLED, as tools/remote.py). a64 runs on the handheld over SSH
(RC2K_REMOTE_HOST and RC2K_REMOTE_KEY, as tools/remote.py), which has no software renderer or
replay files of ours: it trains the title screens and the races only.

A run that ends sooner than its frames allow ends the training (a profile without it would
mislead).
"""
import os, re, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# Langton (the game's shortest stage), Dyfi in snow, Hamilton's Folly in rain: (rally, stage), as
# the stage screen counts them.
LANGTON, SNOW, RAIN = (3, 4), (0, 4), (4, 0)
# The race's view the options file names for the player: the cockpit, and the chase view.
COCKPIT_VIEW, CHASE_VIEW = 2, 4
# The frame rate the runs are held to, so that a number of frames is a known time.
FRAMES_A_SECOND = 60
# The software renderer's races last this share of the others: it draws below the frame rate the
# runs are held to, and its path needs no more.
SOFTWARE_SHARE = 3
# The title screens' time before the main menu waits.
TITLE_SECONDS = 12
# The replays played (saved slots) and the time each plays.
REPLAY_SLOTS = (0, 1)
# How long a run may take beyond the time its frames need, in seconds (a stage loads; the handheld
# is slower).
EXTRA_SECONDS = {'x64': 120, 'a64': 300}


class Failure(Exception):
    """The training did not go where a scenario needs it."""


class Game:
    """The instrumented program of one kind, run through tools/remote.py."""

    def __init__(self, kind):
        self.kind = kind
        self.env = dict(os.environ)
        if kind == 'x64':
            self.env.setdefault('RC2K_REMOTE_HOME', os.path.join(ROOT, 'target/pgo/run'))
            self.env.setdefault('SDL_VIDEODRIVER', 'offscreen')
            self.env.update(SDL_AUDIODRIVER='dummy',
                            SDL_JOYSTICK_IGNORE_DEVICES_EXCEPT='0x0000/0x0000',
                            SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT='0x0000/0x0000')
            self.home = self.env['RC2K_REMOTE_HOME']
        elif not self.env.get('RC2K_REMOTE_HOST'):
            raise Failure('a64 trains on the handheld: set RC2K_REMOTE_HOST (and RC2K_REMOTE_KEY)')

    def remote(self, *args, timeout=120):
        return subprocess.run(['python3', 'tools/remote.py', *args], cwd=ROOT, env=self.env,
                              capture_output=True, text=True, timeout=timeout)

    def options_path(self):
        return os.path.join(self.home, 'game/var/rc2k.toml')

    def edit_options(self, change):
        """The local game folder's options file rewritten by `change` (the handheld's stay as
        they are)."""
        if self.kind != 'x64':
            return
        if not os.path.exists(self.options_path()):
            raise Failure(f'no {self.options_path()}: the first run did not write the options')
        text = open(self.options_path()).read()
        open(self.options_path(), 'w').write(change(text))

    def set_view(self, view):
        self.edit_options(lambda text: re.sub(r'(?m)^view = \d+$', f'view = {view}', text))

    def hold_frame_rate(self):
        """The options file's frame limit: the runs' frames take their time, as in play."""
        self.edit_options(lambda text: re.sub(r'(?m)^frame_limit = .*$', f'frame_limit = {FRAMES_A_SECOND}', text)
                          if re.search(r'(?m)^frame_limit = ', text)
                          else text.replace('[display]\n', f'[display]\nframe_limit = {FRAMES_A_SECOND}\n', 1))

    def run(self, frames, launch=(), software=False, may_end_early=False):
        """Starts the program with the launch switches, until it ends by itself: after `frames`
        frames, or (`frames` None) when the launch's own work is done, which is no sooner than a
        second; the game's folder is put back as it was."""
        self.env.pop('RC2K_FRAMES', None)
        if frames is not None:
            self.env['RC2K_FRAMES'] = str(frames)
        args = ['start'] + (['--software'] if software else []) + (['--', *launch] if launch else [])
        began = time.time()
        if 'started' not in self.remote(*args).stdout:
            raise Failure(f'the program did not start ({" ".join(args)})')
        needed = frames / FRAMES_A_SECOND if frames is not None else 1
        try:
            while self.remote('alive').returncode == 0:
                if time.time() - began > needed + EXTRA_SECONDS[self.kind]:
                    raise Failure(f'{" ".join(launch) or "the title screens"}: not ended after {frames} frames')
                time.sleep(1)
        finally:
            self.remote('stop')
        if not may_end_early and time.time() - began < needed * 0.9:
            raise Failure(f'{" ".join(launch) or "the title screens"}: ended after {time.time() - began:.0f} s, '
                          f'before its {frames} frames could be shown')


def race(game, stage, players, seconds, software=False, view=CHASE_VIEW):
    game.set_view(view)
    rally, number = stage
    seconds = seconds // SOFTWARE_SHARE if software else seconds
    game.run(seconds * FRAMES_A_SECOND, ['--stage', f'{rally + 1}-{number + 1}', '--players', str(players)], software)


def replay(game, slot, seconds):
    """A saved replay played from its start, for `seconds` or until it ends (a short one ends the
    run sooner, the way it does for a player)."""
    game.run(seconds * FRAMES_A_SECOND, ['--replay', str(slot), '--then', 'quit'], may_end_early=True)


def render_replay(game):
    """The first saved replay's first 20 seconds rendered to a video's frames, as the game does
    when asked (the program ends by itself)."""
    out = os.path.join(game.home, 'game/training_video.mp4')
    game.run(None, ['--render-replay', '0', '--out', out, '--size', '640x480', '--to', '20'])


def scenarios(kind, seconds):
    """(name, function) of what the kind trains, in order."""
    plan = [
        ('the title screens', lambda g: g.run(TITLE_SECONDS * FRAMES_A_SECOND)),
        ('Langton, chase view, GPU', lambda g: race(g, LANGTON, 1, seconds)),
        ('Dyfi (snow), cockpit view, GPU', lambda g: race(g, SNOW, 1, seconds, view=COCKPIT_VIEW)),
    ]
    if kind == 'x64':
        plan += [
            ('Langton, four players, GPU', lambda g: race(g, LANGTON, 4, seconds)),
            ("Hamilton's Folly (rain), cockpit view, GPU", lambda g: race(g, RAIN, 1, seconds, view=COCKPIT_VIEW)),
            ('Langton, chase view, software renderer', lambda g: race(g, LANGTON, 1, seconds, software=True)),
            ('Langton, two players, software renderer', lambda g: race(g, LANGTON, 2, seconds, software=True)),
        ]
        plan += [(f'replay {slot} played', lambda g, slot=slot: replay(g, slot, seconds)) for slot in REPLAY_SLOTS]
        plan.append(('a replay rendered', render_replay))
    return plan


def main():
    if len(sys.argv) not in (2, 3) or sys.argv[1] not in EXTRA_SECONDS:
        sys.exit(__doc__)
    kind = sys.argv[1]
    seconds = int(sys.argv[2]) if len(sys.argv) == 3 else 45
    game = Game(kind)
    # The options file (written as a run ends) must exist before a run edits it.
    game.run(30)
    game.hold_frame_rate()
    for name, run in scenarios(kind, seconds):
        print(f'train: {name}', flush=True)
        run(game)


if __name__ == '__main__':
    try:
        main()
    except Failure as failure:
        sys.exit(f'train: {failure}')
