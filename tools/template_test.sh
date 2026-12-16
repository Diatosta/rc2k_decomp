#!/usr/bin/env bash
# Builds the new mod's program project as a modder does and starts its program as the game does:
# runs the test `programs::template_tests` (ignored in an ordinary run, as it runs cargo).
#
# The project's build script runs with a PATH that holds no C compiler and no linker (only cargo,
# rustup and the plain tools the script uses), so a template that came to need one fails here.
#
#   tools/template_test.sh WORK_DIR [cargo test words...]
#
# WORK_DIR is emptied and holds the made mod, its project and the project's target folder.
# CARGO_TARGET_DIR is the game's own target folder, as for any cargo run.
set -euo pipefail

[ $# -ge 1 ] || { echo "usage: tools/template_test.sh WORK_DIR [cargo test words...]" >&2; exit 2; }
work=$1
shift
mkdir -p "$work"
work=$(cd "$work" && pwd)

cd "$(dirname "$0")/.."

# A folder of links to the few programs the build script needs: the PATH it runs with.
bin="$work/bin"
rm -rf "$bin"
mkdir -p "$bin"
for tool in cargo rustup rustc sh cp mkdir dirname basename cat head tr sed; do
    found=$(command -v "$tool") || { echo "template_test.sh: no $tool" >&2; exit 2; }
    ln -s "$found" "$bin/$tool"
done
for tool in cc gcc clang ld; do
    [ ! -e "$bin/$tool" ] || { echo "template_test.sh: $tool is in the test's PATH" >&2; exit 2; }
done

RC2K_TEMPLATE_WORK="$work/made" \
RC2K_TEMPLATE_TARGET="$work/target" \
RC2K_TEMPLATE_PATH="$bin" \
RC2K_TEMPLATE_CARGO_ARGS="${RC2K_TEMPLATE_CARGO_ARGS:--j4}" \
    cargo test -p rc2k_decomp --features remote --lib "$@" -- \
    programs::template_tests --ignored --nocapture
