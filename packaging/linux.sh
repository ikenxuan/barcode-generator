#!/usr/bin/env bash
set -euo pipefail
binary=${1:?path to bargen}
version=${2:?version}
arch=$(uname -m)
case "$arch" in
  x86_64)
    cpu=amd64
    known_digest=e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03 ;;
  aarch64)
    cpu=arm64
    known_digest=d6a061996de690434996c2a523eafedd0a23780aaf02d69ce364537e71607e94 ;;
  *) exit 1 ;;
esac

mkdir -p artifacts target
stage=$(mktemp -d "$PWD/target/package-XXXXXXXX")
app="$stage/Bargen.AppDir"
app_id=io.github.ikenxuan.bargen
install -Dm755 "$binary" "$app/usr/bin/bargen"
install -Dm644 packaging/bargen.desktop "$app/usr/share/applications/$app_id.desktop"
install -Dm644 icons/128x128.png "$app/usr/share/icons/hicolor/128x128/apps/$app_id.png"
install -Dm644 LICENSE "$app/usr/share/doc/bargen/copyright"
install -Dm644 fonts/OFL.txt "$app/usr/share/doc/bargen/OFL.txt"
desktop-file-validate "$app/usr/share/applications/$app_id.desktop"
ldd "$app/usr/bin/bargen" | tee "$stage/linked.txt"
if grep -q 'not found' "$stage/linked.txt"; then exit 1; fi

mkdir -p "$stage/deb/DEBIAN"
install -m755 packaging/prerm.sh "$stage/deb/DEBIAN/prerm"
cp -a "$app/usr" "$stage/deb/"
install -Dm644 packaging/bargen.appdata.xml "$stage/deb/usr/share/metainfo/$app_id.metainfo.xml"
appstreamcli validate-tree --no-net "$stage/deb"
cat > "$stage/deb/DEBIAN/control" <<EOF
Package: bargen
Version: ${version/-/\~}
Architecture: $cpu
Section: utils
Priority: optional
Maintainer: ikenxuan <${GITHUB_REPOSITORY_OWNER:-ikenxuan}@users.noreply.github.com>
Depends: libc6 (>= 2.39), libgcc-s1, libstdc++6, libfontconfig1, libfreetype6, libx11-6, libxcb1, libxcb-xkb1, libwayland-client0, libwayland-cursor0, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, xdg-utils
Recommends: fonts-noto-cjk, fonts-noto-core, fonts-noto-color-emoji, xdg-desktop-portal
Description: Native spreadsheet barcode generator
EOF
deb="artifacts/bargen_${version}_${cpu}.deb"
dpkg-deb --root-owner-group --build "$stage/deb" "$deb"
dpkg-deb --info "$deb"

install -m755 packaging/AppRun "$app/AppRun"
install -Dm644 packaging/bargen.appdata.xml "$app/usr/share/metainfo/$app_id.appdata.xml"
cp packaging/bargen.desktop "$app/$app_id.desktop"
cp icons/128x128.png "$app/$app_id.png"
ln -s "$app_id.png" "$app/.DirIcon"
mkdir -p "$app/usr/lib"
while read -r library; do
  cp -L "$library" "$app/usr/lib/"
done < <(awk '/libxkbcommon-x11|libxcb-xkb/ {print $3}' "$stage/linked.txt")

artifact="$PWD/artifacts/Bargen-${version}-${arch}.AppImage"
auth=()
if [[ -n ${GITHUB_TOKEN:-} ]]; then auth=(-H "Authorization: Bearer $GITHUB_TOKEN"); fi
asset="appimagetool-${arch}.AppImage"
if ! digest=$(curl -fsSL --retry 3 "${auth[@]}" https://api.github.com/repos/AppImage/appimagetool/releases/tags/continuous | jq -er --arg asset "$asset" '.assets[] | select(.name == $asset) | .digest | ltrimstr("sha256:")'); then
  echo "Release metadata unavailable; checking $asset against the bundled SHA-256 digest." >&2
  digest=$known_digest
fi
[[ $digest =~ ^[a-f0-9]{64}$ ]]
cd "$stage"
curl -fsSL --retry 3 "https://github.com/AppImage/appimagetool/releases/download/continuous/$asset" -o tool
echo "$digest  tool" | sha256sum --check -
chmod +x tool
./tool --appimage-extract >/dev/null
ARCH="$arch" VERSION="$version" ./squashfs-root/AppRun "$app" "$artifact"
mkdir verify
cd verify
"$artifact" --appimage-extract >/dev/null
test -x squashfs-root/AppRun
test -x squashfs-root/usr/bin/bargen
cmp "squashfs-root/usr/share/metainfo/$app_id.appdata.xml" "$app/usr/share/metainfo/$app_id.appdata.xml"
cmp squashfs-root/usr/bin/bargen "$app/usr/bin/bargen"
