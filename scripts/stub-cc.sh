#!/bin/sh
# A stand-in for a C compiler and an archiver, for `cargo clippy` aimed at a system this
# machine has no C toolchain for (scripts/check.sh: Linux). Clippy links nothing, so a
# crate's build script only needs its objects and archives to exist: they're made empty.
# Never for a real build.
#
#   stub-cc.sh … -o <file> …      an empty object at <file>
#   stub-cc.sh … <name>.a …       an empty archive, unless it's there
while [ $# -gt 0 ]; do
    case "$1" in
        -o) shift; [ $# -gt 0 ] && : >"$1" ;;
        *.a) [ -e "$1" ] || printf '!<arch>\n' >"$1" ;;
    esac
    [ $# -gt 0 ] && shift
done
exit 0
