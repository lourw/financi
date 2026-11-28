#!/bin/sh
# Run the tests for one source or test file (factory's `test_focused` gate).
# Usage: scripts/test-focused.sh crates/<crate>/<path>.rs
#   crates/<crate>/tests/<name>.rs  -> cargo test -p <crate> --test <name>
#   crates/<crate>/src/...          -> cargo test -p <crate> --lib and/or --bins
set -eu
path=${1:?usage: scripts/test-focused.sh crates/<crate>/<file>.rs}
path=${path#./}
case $path in
crates/*/*) ;;
*) echo "test-focused: expected a path under crates/<crate>/, got $path" >&2; exit 2 ;;
esac
crate=$(printf '%s\n' "$path" | cut -d/ -f2)
rest=${path#crates/"$crate"/}
features="--features financi-db/dev-seed"
case $rest in
tests/*/*) exec cargo test -p "$crate" $features --tests ;;
tests/*.rs) name=${rest#tests/}; exec cargo test -p "$crate" $features --test "${name%.rs}" ;;
*)
    targets=""
    [ -f "crates/$crate/src/lib.rs" ] && targets="--lib"
    [ -f "crates/$crate/src/main.rs" ] && targets="$targets --bins"
    exec cargo test -p "$crate" $features $targets ;;
esac
