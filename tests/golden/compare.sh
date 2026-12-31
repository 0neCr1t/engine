#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 1 ]; then
    echo "Usage: $0 <out_dir>" >&2
    exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="$1"
if command -v cygpath >/dev/null 2>&1; then
    OUT_DIR="$(cygpath -u "$OUT_DIR")"
fi

diff -ru "${SCRIPT_DIR}/expected" "$OUT_DIR"
