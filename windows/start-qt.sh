#!/usr/bin/env bash
set -eu
# WSLg Wayland can dismiss completion popups before the editor receives input.
if [ -n "${WSL_INTEROP:-}" ] && [ -n "${DISPLAY:-}" ] && [ -z "${QT_QPA_PLATFORM:-}" ]; then
    export QT_QPA_PLATFORM=xcb
fi
cd "$(dirname "$0")/.."
prefix="${PSEUDONEXT_WSL_HOME:-$HOME/.local/share/pseudonext}"
engine="$prefix/target/release/pszkod"
python="$prefix/venv/bin/python"
if [[ ! -x "$python" || ! -x "$engine" ]]; then
    echo "Missing WSL runtime. See docs/build.md." >&2
    exit 1
fi
args=()
for arg in "$@"; do
    if [[ $arg == [A-Za-z]:* ]]; then arg=$(wslpath -u "$arg"); fi
    args+=("$arg")
done
exec "$python" -B ide/main.py --engine "$engine" "${args[@]}"
