#!/bin/bash
# Sandboxed uninstaller end-to-end test (Linux): for each build given and each removal choice
# ("remove all", "keep savedata"), the installer (tools/instest.sh) installs into a throwaway
# home, marker files are added (a saved game, a file of the player's own in the install folder,
# a sibling folder next to it and a file in the home), `rc2k -u` is run from the installed copy
# and its removal page driven, and what is left is listed. With two builds, their lists must be
# identical. UNINSTALL_OK / UNINSTALL_FAILED <reason> at the end.
# Everything happens under $ROOT, a folder this script empties first. It must lie inside the
# sandbox folder: $RC2K_SANDBOX, else the repository's target/sandbox. The default is `uninstest`
# in it. A folder there that this script did not make is never emptied. The real home and
# the real install are only looked at (a listing before and after, which must not change).
#
#   RC2K_DOWNLOAD=<folder with the CD's files> BINS="base=<bin> new=<bin>" \
#     timeout 1800 bash tools/uninstest.sh
#
# Silent: dummy audio, offscreen video, the machine's controllers left out.
set -uo pipefail
REPO=$(cd "$(dirname "$0")/.." && pwd)
SRC=${RC2K_DOWNLOAD:?set RC2K_DOWNLOAD to the folder holding the files of the CD}
BINS=${BINS:?set BINS to "label=binary ..." (builds made with --features remote)}
REAL_HOME=${HOME:?HOME is not set}
REAL_INSTALL=$REAL_HOME/.local/share/rally-championship
refuse() { echo "UNINSTALL_FAILED: $*"; exit 1; }
# Whether the path $1 is the folder $2 or inside it.
within() { [[ "$1/" == "${2%/}/"* ]]; }
# Links and `..` are followed before anything is compared: what is checked is what is emptied.
SANDBOX=$(readlink -m -- "${RC2K_SANDBOX:-$REPO/target/sandbox}") || refuse "the sandbox folder cannot be read"
ROOT=$(readlink -m -- "${ROOT:-$SANDBOX/uninstest}") || refuse "ROOT cannot be read"
for real in "$REAL_HOME" "$REPO" "$REAL_INSTALL"; do
  real=$(readlink -m -- "$real")
  within "$real" "$SANDBOX" && refuse "the sandbox folder $SANDBOX holds $real"
done
within "$SANDBOX" "$(readlink -m -- "$REAL_INSTALL")" && refuse "the sandbox folder $SANDBOX is in the real install"
case "$ROOT" in "$SANDBOX"/*) ;; *) refuse "ROOT $ROOT is not inside the sandbox folder $SANDBOX" ;; esac
# The file that says a folder is this script's own.
MARK=.uninstest
if [ -e "$ROOT" ] && [ ! -f "$ROOT/$MARK" ] && [ -n "$(ls -A "$ROOT" 2>&1)" ]; then
  refuse "$ROOT is there and is not a folder this script made"
fi
# the removal page starts on "keep savedata" (below "remove all", above "cancel")
KEYS_all=${KEYS_all:-Up}; KEYS_keep=${KEYS_keep:-}; KEYS_cancel=${KEYS_cancel:-Down}
CHOICES=${CHOICES:-"all keep cancel"}
R=(python3 "$REPO/tools/remote.py")
PID=
fail() { echo "UNINSTALL_FAILED: $*"; cleanup; exit 1; }
cleanup() {
  for p in $(pgrep -x rc2k); do
    case "$(readlink /proc/$p/exe 2>/dev/null)" in
      "$ROOT"/*) kill "$p" 2>/dev/null; sleep 1; kill -0 "$p" 2>/dev/null && kill -9 "$p" 2>/dev/null ;;
    esac
  done
}
trap cleanup EXIT
snap() { # the names in the real install and the game's entries of the real home (read-only; names
  # only: a game the owner is playing there rewrites its files)
  { find "$REAL_INSTALL" -printf '%p\n'
    find "$REAL_HOME/.config" "$REAL_HOME/.local/share/applications" "$REAL_HOME/.local/share/icons" "$REAL_HOME/Desktop" \
      \( -iname '*rally*' -o -iname '*rc2k*' \) -printf '%p\n'; } 2>/dev/null | sort | grep -v '/rc2k.lock$' | md5sum
}
REAL_BEFORE=$(snap)
rm -rf "${ROOT:?}"; mkdir -p "$ROOT" && : >"$ROOT/$MARK" || fail "$ROOT cannot be made"
OUTSIDE_BEFORE=
LABELS=()
for spec in $BINS; do
  label=${spec%%=*}; bin=${spec#*=}
  [ -x "$bin" ] || fail "no binary $bin"
  for choice in $CHOICES; do
    name=$label-$choice
    BOX=$ROOT/$name; LABELS+=("$name")
    echo "== $name"
    # 1. install (the sandbox is instest.sh's: home, remote folder, throwaway download folder)
    BOX=$BOX BIN=$bin RC2K_DOWNLOAD=$SRC timeout 900 bash "$REPO/tools/instest.sh" nobuild >"$ROOT/$name.install.log" 2>&1 \
      || fail "$name: install ($(tail -1 "$ROOT/$name.install.log"))"
    SH=$BOX/home; INST=$SH/.local/share/rally-championship; RH=$BOX/remote
    [ -f "$INST/var/install.cfg" ] || fail "$name: no install record"
    # 2. markers
    mkdir -p "$INST/savedata" "$SH/.local/share/rally-championship-sibling" "$SH/.local/share/other"
    echo save >"$INST/savedata/marker.sav"
    echo mine >"$INST/my_own_file.txt"
    echo sib >"$SH/.local/share/rally-championship-sibling/keep.txt"
    echo other >"$SH/.local/share/other/keep.txt"
    echo home >"$SH/home_marker.txt"
    # the target of the removal, checked before it runs
    TARGET=$(readlink -f "$INST")
    case "$TARGET" in "$ROOT"/*/home/.local/share/rally-championship) ;; *) fail "$name: target $TARGET is outside the sandbox" ;; esac
    ls "$INST/rc2k" >/dev/null 2>&1 || fail "$name: no installed rc2k"
    # 3. run -u from the installed copy
    rm -rf "$RH/ctl" "$RH/shots"; mkdir -p "$RH/ctl"
    export RC2K_REMOTE_HOME=$RH
    (
      export HOME="$SH" XDG_DATA_HOME="$SH/.local/share" XDG_CONFIG_HOME="$SH/.config"
      export SDL_AUDIODRIVER=dummy SDL_VIDEODRIVER=offscreen RC2K_REMOTE="$RH/ctl" \
        SDL_JOYSTICK_IGNORE_DEVICES_EXCEPT=0x0000/0x0000 SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT=0x0000/0x0000
      cd "$INST" && exec nohup ./rc2k -u >"$RH/rc2k.out" 2>&1 </dev/null
    ) &
    PID=$!; printf %s "$PID" >"$RH/pid"
    sleep 1
    kill -0 "$PID" 2>/dev/null || fail "$name: -u exited at start: $(tail -3 "$RH/rc2k.out")"
    for i in $(seq 30); do timeout 5 "${R[@]}" state >/dev/null 2>&1 && break; sleep 1; done
    timeout 5 "${R[@]}" state >/dev/null || fail "$name: -u does not answer"
    sleep 2; timeout 20 "${R[@]}" shot removal_page >/dev/null || fail "$name: no removal page"
    # the removal page: keys to reach "remove all" / "keep savedata" from where the highlight starts
    keys=KEYS_$choice; keys=${!keys}
    for k in $keys; do timeout 10 "${R[@]}" key $k 120 >/dev/null; sleep 0.5; done
    timeout 20 "${R[@]}" shot chosen_$choice >/dev/null
    timeout 10 "${R[@]}" key Return 120 >/dev/null
    for i in $(seq 60); do kill -0 "$PID" 2>/dev/null || break; sleep 1; done
    kill -0 "$PID" 2>/dev/null && { kill "$PID"; sleep 1; fail "$name: -u still running after the choice"; }
    # 4. what is left
    ( cd "$INST" 2>/dev/null && find . -printf '%y %p %s\n' | sort | sed -E 's# (\./rc2k|\./rc2k.log|\./var/[a-z.]+) [0-9]+$# \1 -#' ) >"$ROOT/$name.left" || true
    [ -d "$INST" ] || : >"$ROOT/$name.left"
    ( cd "$SH/.local/share" && find . -path ./rally-championship -prune -o -printf '%y %p %s\n' | sort \
      | sed -E 's# (\./applications/[^ ]+) [0-9]+$# \1 -#' ) >"$ROOT/$name.outside"   # shortcuts hold the sandbox's name
    ( cd "$SH" && find . -maxdepth 1 -printf '%y %p\n' | sort ) >"$ROOT/$name.home"
    echo "$name: left in the install folder: $(wc -l <"$ROOT/$name.left") entries; the log: $(grep -h 'uninstall\|removed\|not removed' "$INST/rc2k.log" 2>/dev/null | tail -2 | tr '\n' ' ')"
  done
done
# checks per choice: markers
for name in "${LABELS[@]}"; do
  L=$ROOT/$name.left; O=$ROOT/$name.outside
  grep -q 'rally-championship-sibling/keep.txt' "$O" || fail "$name: the sibling folder's file is gone"
  grep -q 'other/keep.txt' "$O" || fail "$name: the other folder's file is gone"
  grep -q 'home_marker' "$ROOT/$name.home" || fail "$name: the home marker is gone"
  case $name in
    *-keep) grep -q 'savedata/marker.sav' "$L" || fail "$name: the saved game was removed (keep savedata)" ;;
    *-all) grep -q 'savedata/marker.sav' "$L" && fail "$name: the saved game is left (remove all)" ;;
    *-cancel) grep -q 'my_own_file.txt' "$L" && grep -q 'savedata/marker.sav' "$L" && grep -q ' ./rc2k ' "$L" \
                || fail "$name: cancelled, yet files are gone" ;;
  esac
done
echo "markers: sibling, other folder and home file kept; saved game as chosen"
# the builds against each other
set -- $BINS
first=${1%%=*}
for spec in "$@"; do
  label=${spec%%=*}; [ "$label" = "$first" ] && continue
  for choice in $CHOICES; do
    for kind in left outside home; do
      diff -u "$ROOT/$first-$choice.$kind" "$ROOT/$label-$choice.$kind" >"$ROOT/diff-$choice-$kind.txt" \
        || fail "$first and $label differ after '$choice' ($kind; see $ROOT/diff-$choice-$kind.txt)"
    done
  done
done
[ "$(snap)" = "$REAL_BEFORE" ] || fail "the real install or config changed"
for choice in $CHOICES; do echo "left after '$choice': $(wc -l <"$ROOT/${first}-$choice.left") entries ($(sed -n 's/^f \(.*\) [0-9]*$/\1/p' "$ROOT/${first}-$choice.left" | head -5 | tr '\n' ' '))"; done
echo UNINSTALL_OK
exit 0
