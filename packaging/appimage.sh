#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
test "$(uname -sm)" = "Linux x86_64"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
curl -fsSL https://api.github.com/repos/AppImage/type2-runtime/releases/assets/657374641 -H 'Accept: application/octet-stream' -o "$stage/runtime"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $stage/runtime" | sha256sum -c -
cargo build --release --locked
python -m PyInstaller --name PseudoNext --onedir --noupx --add-data "$(pwd)/ide/help.json:." \
    --distpath "$stage" --workpath "$stage/work" --specpath "$stage" ide/main.py
app="$stage/PseudoNext"
mkdir -p "$app/windows/Assets" "$app/target/release" target/installers
cp "${CARGO_TARGET_DIR:-target}/release/pszkod" "$app/target/release/"
cp -R examples LICENSE NOTICE THIRD_PARTY.md "$app/"
cp windows/Assets/PszKod.png "$app/windows/Assets/"
cd "$app"
ln -s windows/Assets/PszKod.png pseudonext.png
ln -s pseudonext.png .DirIcon
cat >pseudonext.desktop <<EOF
[Desktop Entry]
Type=Application
Name=PseudoNext
Exec=PseudoNext %F
Icon=pseudonext
Categories=Development;Education;IDE;
Terminal=false
EOF
cat >AppRun <<'EOF'
#!/bin/sh
if [ -n "$WSL_INTEROP" ] && [ -n "$DISPLAY" ]; then
    export QT_QPA_PLATFORM=${QT_QPA_PLATFORM:-xcb}
fi
exec "$APPDIR/PseudoNext" "$@"
EOF
chmod +x AppRun
cd - >/dev/null
out="$stage/PseudoNext-x86_64.AppImage"
mksquashfs "$app" "$out" -offset "$(stat -c%s "$stage/runtime")" -noappend -all-root -comp zstd -Xcompression-level 16 -no-progress -b 1M
dd if="$stage/runtime" of="$out" conv=notrunc status=none
chmod +x "$out"
"$out" --appimage-extract-and-run --help >/dev/null
cp "$out" target/installers/
