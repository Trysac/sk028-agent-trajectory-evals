#!/bin/sh
set -eu

if [ "$#" -lt 1 ]; then
    echo "usage: check-lite.sh <trace-file>" >&2
    exit 2
fi

file="$1"
if [ ! -f "$file" ]; then
    echo "error: file not found: $file" >&2
    exit 2
fi

script_dir=$(dirname "$0")
awk -f "$script_dir/loops.awk" "$file"
