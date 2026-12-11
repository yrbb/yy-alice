#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
rmk="$root/rmk"
revision=986017d901c7609a9a79167686524f014effa68a

if [ ! -e "$rmk" ]; then
    git clone --depth 1 --branch rmk-v0.9.0 https://github.com/rmk-rs/rmk.git "$rmk"
fi

if [ "$(git -C "$rmk" rev-parse HEAD)" != "$revision" ]; then
    printf 'Expected RMK revision %s in %s\n' "$revision" "$rmk" >&2
    exit 1
fi

for name in status storage-compat fn-layout; do
    patch="$root/firmware/patches/rmk-0.9-alice-$name.patch"
    if ! git -C "$rmk" apply --reverse --check "$patch" 2>/dev/null; then
        git -C "$rmk" apply "$patch"
    fi
done
