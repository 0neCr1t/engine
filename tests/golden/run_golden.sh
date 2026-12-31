#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 3 ] || [ $# -gt 4 ]; then
    echo "Usage: $0 <repo_dir> <target_root> <out_dir> [extra_features]" >&2
    exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$1"
TARGET_ROOT="$2"
OUT_DIR="$3"
EXTRA_FEATURES="${4:-}"
MANIFEST="${SCRIPT_DIR}/cases.tsv"

to_native_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -w "$1"
    else
        printf '%s' "$1"
    fi
}

to_posix_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -u "$1"
    else
        printf '%s' "$1"
    fi
}

REPO_POSIX="$(to_posix_path "$REPO_DIR")"
TARGET_POSIX="$(to_posix_path "$TARGET_ROOT")"
OUT_POSIX="$(to_posix_path "$OUT_DIR")"
MANIFEST_WIN="$(to_native_path "${REPO_POSIX}/Cargo.toml")"

build_feature_list() {
    local base="$1"
    if [ -z "$EXTRA_FEATURES" ]; then
        printf '%s' "$base"
        return
    fi
    case "$base" in
        gen1|gen2|gen3) printf '%s' "$base" ;;
        *) printf '%s,%s' "$base" "$EXTRA_FEATURES" ;;
    esac
}

mapfile -t FEATURES < <(awk -F'\t' 'NR > 1 && $1 !~ /^#/ && NF > 0 { sub(/\r$/, "", $1); if (!seen[$1]++) print $1 }' "$MANIFEST")

for feat in "${FEATURES[@]}"; do
    feat_flags="$(build_feature_list "$feat")"
    feat_target_posix="${TARGET_POSIX}/${feat}"
    feat_target_native="$(to_native_path "$feat_target_posix")"
    mkdir -p "$feat_target_posix" "${OUT_POSIX}/${feat}"

    echo "[golden] Building feature=${feat} (--features ${feat_flags})..." >&2
    CARGO_TARGET_DIR="$feat_target_native" cargo build \
        --release \
        --manifest-path "$MANIFEST_WIN" \
        --no-default-features \
        --features "$feat_flags" \
        --bin poke-engine

    bin_path="${feat_target_posix}/release/poke-engine.exe"
    if [ ! -x "$bin_path" ]; then
        bin_path="${feat_target_posix}/release/poke-engine"
    fi

    while IFS=$'\t' read -r row_feat case_id state_name subcmd arg1 arg2 arg3; do
        row_feat="${row_feat%$'\r'}"
        arg3="${arg3%$'\r'}"
        [ "$row_feat" = "$feat" ] || continue

        state_str="$(tr -d '\r\n' < "${SCRIPT_DIR}/states/${feat}/${state_name}.txt")"
        out_file="${OUT_POSIX}/${feat}/${case_id}.out"

        case "$subcmd" in
            generate-instructions)
                "$bin_path" generate-instructions -s "$state_str" -o "$arg1" -t "$arg2" | tr -d '\r' > "$out_file"
                ;;
            calculate-damage)
                if [ "$arg3" = "true" ]; then
                    "$bin_path" calculate-damage -s "$state_str" -o "$arg1" -t "$arg2" -m | tr -d '\r' > "$out_file"
                else
                    "$bin_path" calculate-damage -s "$state_str" -o "$arg1" -t "$arg2" | tr -d '\r' > "$out_file"
                fi
                ;;
            expectiminimax)
                if [ "$arg2" = "true" ]; then
                    "$bin_path" expectiminimax -s "$state_str" -d "$arg1" -a | tr -d '\r' > "$out_file"
                else
                    "$bin_path" expectiminimax -s "$state_str" -d "$arg1" | tr -d '\r' > "$out_file"
                fi
                ;;
            *)
                echo "Unknown subcommand in manifest: $subcmd" >&2
                exit 1
                ;;
        esac
    done < <(tail -n +2 "$MANIFEST")
done

echo "[golden] Completed all cases into ${OUT_POSIX}" >&2
