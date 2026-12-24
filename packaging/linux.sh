#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
test "$(uname -sm)" = "Linux x86_64"
cargo build --locked --release
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root="$stage/PseudoNext"
mkdir -p "$root/target/release" "$root/windows/Assets" "$root/ide" target/installers
cp "${CARGO_TARGET_DIR:-target}/release/pszkod" "$root/target/release/"
cp windows/Assets/PszKod.png "$root/windows/Assets/"
cp -R examples "$root/"
cp LICENSE NOTICE THIRD_PARTY.md pseudonext "$root/"
cp packaging/install.sh "$root/"
for file in ide/*.py ide/help.json ide/requirements.txt; do
    case "$file" in ide/test_*|ide/structure_test.py|ide/debug_tests.py) continue;; esac
    cp "$file" "$root/ide/"
done
chmod 755 "$root/pseudonext" "$root/install.sh"
tar -C "$stage" -cJf target/installers/PseudoNext-0.1.0-linux-x64.tar.xz PseudoNext
