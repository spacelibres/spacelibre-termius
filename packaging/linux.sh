#!/usr/bin/env bash
set -euo pipefail
version=$(node -p "require('./package.json').version")
arch=$(dpkg --print-architecture)
root=$(mktemp -d)
install -Dm755 target/release/spacelibre-termius "$root/usr/bin/spacelibre-termius"
install -Dm755 web/target/release/spacelibre-gateway "$root/usr/bin/spacelibre-gateway"
install -Dm644 dist/app.png "$root/usr/share/icons/hicolor/256x256/apps/spacelibre-termius.png"
install -Dm644 packaging/spacelibre-termius.desktop "$root/usr/share/applications/spacelibre-termius.desktop"
mkdir -p "$root/DEBIAN" "$root/usr/share/doc/spacelibre-termius"
cp README.md CHANGELOG.md docs/features.md docs/web.md output/THIRD-PARTY-NOTICES.txt "$root/usr/share/doc/spacelibre-termius/"
cat > "$root/DEBIAN/control" <<EOF
Package: spacelibre-termius
Version: $version
Architecture: $arch
Section: net
Priority: optional
Maintainer: spacelibre <spacelibres@users.noreply.github.com>
Depends: openssh-client, libwebkit2gtk-4.1-0, libgtk-3-0t64, libudev1, libdbus-1-3, zenity, gnome-keyring
Description: spacelibre SSH desktop client with terminals and SFTP
EOF
dest="output/spacelibre-ssh-$version-linux-$arch.deb"
dpkg-deb --root-owner-group --build "$root" "$dest"
test "$(dpkg-deb --field "$dest" Version)" = "$version"
ldd "$root/usr/bin/spacelibre-termius"
test "$("$root/usr/bin/spacelibre-gateway" --version)" = "$version"
dpkg-deb --contents "$dest" | grep '/usr/bin/spacelibre-gateway$'
if ldd "$root/usr/bin/spacelibre-termius" | grep 'not found'; then exit 1; fi
