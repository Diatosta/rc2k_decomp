#!/usr/bin/env bash
# Makes the profile of a processor kind for a profile-guided build (PGO): builds the game
# instrumented, trains it with tools/pgo/train.py (the title screens, races, replays) and merges the
# counts into target/pgo/<kind>.profdata, which `./build.sh <target> --pgo` then uses.
#
#     tools/pgo/pgo.sh x64|a64 [seconds]
#
#   x64   trains on this machine (headless, silent); the profile builds linux and deck
#         (RC2K_REMOTE_INSTALLED: the installed game whose files and var the training copies)
#   a64   trains on the handheld over SSH, and builds the handheld (RC2K_REMOTE_HOST and
#         RC2K_REMOTE_KEY, else ANBERNIC_HOST and ANBERNIC_KEY of deploy.local)
#
# The profile only steers the compiler's layout and inlining: the program does the same with or
# without it. A function is found by its name, which follows the target, the cargo features and the
# profile's settings: train the program as the target ships. A function changed since the training
# is built as without a profile, so train again after larger changes. Needs llvm-profdata of the
# same LLVM major version as rustc's (rustup's `llvm-tools` component, or LLVM's tools on the path).
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck disable=SC1091
source tools/pgo/lib.sh

kind="${1:-}"
seconds="${2:-45}"
case "$kind" in x64|a64) ;; *) echo "usage: tools/pgo/pgo.sh x64|a64 [seconds]" >&2; exit 1 ;; esac
pgo_check_llvm

out="$PWD/target/pgo"
counts="$out/$kind-counts"
mkdir -p "$out"
rm -rf "$counts"
mkdir -p "$counts"

if [ "$kind" = x64 ]; then
    flags="$(pgo_generate_flags "$counts")"
    # Built with the settings of the builds that use the profile (line tables, as build.sh has them):
    # a function is found by its name, and the name comes from the cargo profile among others.
    CARGO_TARGET_DIR="$out/x64-build" CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="$flags" \
        cargo build --release --target x86_64-unknown-linux-gnu --bin rc2k
    run="${RC2K_REMOTE_HOME:-$out/run}"
    mkdir -p "$run/game"
    cp "$out/x64-build/x86_64-unknown-linux-gnu/release/rc2k" "$run/game/rc2k"
    RC2K_REMOTE_HOME="$run" python3 tools/pgo/train.py x64 "$seconds"
else
    # shellcheck disable=SC1091
    [ -f deploy.local ] && source deploy.local
    export RC2K_REMOTE_HOST="${RC2K_REMOTE_HOST:-${ANBERNIC_HOST:?Set ANBERNIC_HOST in deploy.local}}"
    export RC2K_REMOTE_KEY="${RC2K_REMOTE_KEY:-${ANBERNIC_KEY:-$HOME/.ssh/rg34xxsp}}"
    game="${ANBERNIC_GAME:-/userdata/roms/ports/rally}"
    device_counts=/tmp/rc2k_pgo
    ssh=(ssh -i "$RC2K_REMOTE_KEY" -o BatchMode=yes "$RC2K_REMOTE_HOST")
    docker build -q -t rc2k-anbernic tools/anbernic >/dev/null
    RC2K_PGO_RUSTFLAGS="$(pgo_generate_flags "$device_counts")" \
        tools/anbernic/run.sh env CARGO_TARGET_DIR="$out/a64-build" cargo build --release --target aarch64-unknown-linux-gnu --bin rc2k
    # The device's own test program (if it has one) is put back whatever happens.
    restore_device() {
        "${ssh[@]}" "cd $game && if [ -f rc2k_remote.before_pgo ]; then mv rc2k_remote.before_pgo rc2k_remote; else rm -f rc2k_remote; fi; rm -rf $device_counts"
    }
    "${ssh[@]}" "pkill -x rc2k_remote; cd $game && rm -f rc2k_remote.before_pgo && { [ ! -f rc2k_remote ] || cp rc2k_remote rc2k_remote.before_pgo; }; rm -rf $device_counts; mkdir -p $device_counts"
    trap restore_device EXIT
    "${ssh[@]}" "cat > $game/rc2k_remote; chmod +x $game/rc2k_remote" \
        < "$out/a64-build/aarch64-unknown-linux-gnu/release/rc2k"
    python3 tools/pgo/train.py a64 "$seconds"
    scp -q -i "$RC2K_REMOTE_KEY" "$RC2K_REMOTE_HOST:$device_counts/*.profraw" "$counts/"
fi

"$(pgo_profdata)" merge -o "$(pgo_profile "$kind")" "$counts"/*.profraw
echo "pgo: $(pgo_profile "$kind") ($(du -h "$(pgo_profile "$kind")" | cut -f1))"
