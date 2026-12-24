#!/bin/sh
set -eu
cd "$(dirname "$0")"
test "$(uname -sm)" = "Linux x86_64"
base="$HOME/.local"
mkdir -p "$base/opt" "$base/bin" "$base/share/applications"
dest=$(mktemp -d "$base/opt/pseudonext.XXXXXXXX")
trap 'rm -rf "$dest"' EXIT
cp -R ide windows examples target LICENSE NOTICE THIRD_PARTY.md pseudonext "$dest/"
python3 -m venv "$dest/.venv-ide"
"$dest/.venv-ide/bin/python" -m pip install --disable-pip-version-check -r "$dest/ide/requirements.txt"
"$dest/pseudonext" --help >/dev/null
"$dest/target/release/pszkod" "$dest/examples/debug_en.txt" >/dev/null
launcher="$base/bin/pseudonext"
if [ -e "$launcher" ] && ! grep -Fxq '# PseudoNext launcher' "$launcher"; then
    echo "$launcher already exists" >&2
    exit 1
fi
cat > "$dest/launcher" <<EOF
#!/bin/sh
# PseudoNext launcher
exec "$dest/pseudonext" "\$@"
EOF
chmod 755 "$dest/launcher"
cat > "$dest/PseudoNext.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=PseudoNext
Exec="$launcher" %F
Icon=$dest/windows/Assets/PszKod.png
Categories=Development;Education;IDE;
Terminal=false
EOF
trap - EXIT
mv -fT "$dest/launcher" "$launcher"
mv -fT "$dest/PseudoNext.desktop" "$base/share/applications/PseudoNext.desktop"
echo "Installed $dest"
