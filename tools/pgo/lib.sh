# shellcheck shell=bash
# The profile-guided builds' common parts (PGO): sourced by build.sh (which builds with a profile)
# and tools/pgo/pgo.sh (which makes one). Run from the repository's root.
#
# A profile is kept per processor kind, at target/pgo/<kind>.profdata:
#     x64   x86-64 Linux (the Linux and Steam Deck builds), trained on this machine
#     a64   the handheld's Cortex-A53, trained on the handheld

# The profile's path for a kind.
pgo_profile() {
    echo "$PWD/target/pgo/$1.profdata"
}

# The llvm-profdata to use: the one of rustc's own LLVM (rustup's `llvm-tools` component) when it
# is installed, else the one on the path. Prints nothing when there is none.
pgo_profdata() {
    local own
    own="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-profdata"
    if [ -x "$own" ]; then echo "$own"; else command -v llvm-profdata || true; fi
}

# Stops unless there is an llvm-profdata of the same LLVM major version as rustc's: a profile of
# another version is refused by the compiler (or worse, misread).
pgo_check_llvm() {
    local tool want have
    tool="$(pgo_profdata)"
    [ -n "$tool" ] || {
        echo "pgo: no llvm-profdata (rustup component add llvm-tools, or LLVM's tools of rustc's version: rustc -vV)" >&2
        return 1
    }
    want=$(rustc -vV | sed -n 's/^LLVM version: \([0-9]*\).*/\1/p')
    have=$("$tool" --version | sed -n 's/.*LLVM version \([0-9]*\).*/\1/p')
    if [ "$want" != "$have" ]; then
        echo "pgo: $tool is LLVM $have, rustc's is $want" >&2
        return 1
    fi
}

# Stops with the reason when the kind's profile has not been made.
pgo_require_profile() {
    [ -f "$(pgo_profile "$1")" ] || {
        echo "pgo: no profile for $1 ($(pgo_profile "$1")): run tools/pgo/pgo.sh $1 first" >&2
        return 1
    }
}

# The rustc flags that build with the kind's profile. A function the profile has no data for (code
# added since the training, or another target's) is built as without a profile, silently; one whose
# code changed since the training is reported by the compiler as a warning and built the same way.
pgo_use_flags() {
    echo "-C profile-use=$(pgo_profile "$1") -C llvm-args=-pgo-warn-missing-function=false"
}

# The rustc flags that build an instrumented program: its counts are written to the folder `$1`
# as the program ends (`--cfg rc2k_pgo`: standalone.rs writes them itself).
pgo_generate_flags() {
    echo "-C profile-generate=$1 --cfg rc2k_pgo"
}
