#!/usr/bin/env bash
set -euo pipefail
mkdir -p dist
if [[ $(uname) == Linux ]]; then
  root=$(mktemp -d)
  install -Dm755 target/release/browserust "$root/usr/bin/browserust"
  install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/256x256/apps/browserust.png"
  install -Dm644 LICENSE "$root/usr/share/doc/browserust/copyright"
  cp assets/*LICENSE* "$root/usr/share/doc/browserust/"
  mkdir -p "$root/DEBIAN" "$root/usr/share/applications"
  cat > "$root/usr/share/applications/browserust.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=Browserust
Icon=browserust
Exec=browserust -- %U
Categories=Network;WebBrowser;
MimeType=x-scheme-handler/http;x-scheme-handler/https;
ENTRY
  cat > "$root/DEBIAN/control" <<'CONTROL'
Package: browserust
Version: 2.3.0
Architecture: amd64
Maintainer: Browserust <veki34715-create@users.noreply.github.com>
Depends: libwebkit2gtk-4.1-0, libgtk-3-0t64, libxkbcommon-x11-0, libgl1, libx11-6, libssl3t64, libc6 (>= 2.39), xdg-utils
Description: Desktop browser with a native Rust interface
CONTROL
  dpkg-deb -Zxz -z9 --root-owner-group --build "$root" dist/Browserust-2.3.0-Ubuntu24-amd64.deb
  sudo dpkg -i dist/*.deb
  grep -q "x-scheme-handler/https" /usr/share/applications/browserust.desktop
  timeout 60 xvfb-run -a /usr/bin/browserust --smoke-test
else
  app=Browserust.app/Contents
  mkdir -p "$app/MacOS" "$app/Resources" Browserust.iconset
  cp target/release/browserust "$app/MacOS/"
  cp LICENSE assets/*LICENSE* "$app/Resources/"
  for n in 16 32 128 256 512; do
    sips -z $n $n assets/logo.png --out "Browserust.iconset/icon_${n}x$n.png"
    sips -z $((2*n)) $((2*n)) assets/logo.png --out "Browserust.iconset/icon_${n}x$n@2x.png"
  done
  iconutil -c icns Browserust.iconset -o "$app/Resources/Browserust.icns"
  cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Browserust</string>
<key>CFBundleExecutable</key><string>browserust</string>
<key>CFBundleIdentifier</key><string>io.browserust.Browserust</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>Browserust</string>
<key>CFBundleVersion</key><string>2.3.0</string>
<key>CFBundleShortVersionString</key><string>2.3.0</string>
<key>CFBundleURLTypes</key>
<array><dict>
<key>CFBundleURLName</key><string>Web URL</string>
<key>CFBundleTypeRole</key><string>Viewer</string>
<key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array>
</dict></array>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  codesign --force --sign - Browserust.app
  # Make the installed location deterministic, even when another build of this
  # bundle is discoverable in the checkout or a user's Downloads directory.
  stage=$(mktemp -d)
  mkdir -p "$stage/root"
  ditto Browserust.app "$stage/root/Browserust.app"
  pkgbuild --analyze --root "$stage/root" "$stage/components.plist"
  /usr/libexec/PlistBuddy -c 'Set :0:BundleIsRelocatable false' "$stage/components.plist"
  pkgbuild --root "$stage/root" --component-plist "$stage/components.plist" \
    --identifier io.browserust.Browserust --version 2.3.0 --install-location /Applications "dist/Browserust-2.3.0-macOS-$(uname -m).pkg"
  if [[ ${BROWSERUST_PACKAGE_ONLY:-} == true ]]; then
    exit 0
  fi
  if [[ ${GITHUB_ACTIONS:-} == true ]]; then
    sudo installer -pkg "dist/Browserust-2.3.0-macOS-$(uname -m).pkg" -target /
    plist=/Applications/Browserust.app/Contents/Info.plist
    cmp "$app/Info.plist" "$plist"
    plutil -extract CFBundleURLTypes.0.CFBundleURLSchemes.1 raw -o - "$plist" | grep -qx https
    codesign --verify --strict /Applications/Browserust.app
    /Applications/Browserust.app/Contents/MacOS/browserust --smoke-test
  else
    "$app/MacOS/browserust" --smoke-test
  fi
fi
