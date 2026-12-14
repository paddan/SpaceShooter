#!/usr/bin/env bash
# Packages a release build of SpaceShooter for one platform into dist/.
#
#   packaging/package.sh macos|windows|linux VERSION
#   packaging/package.sh app VERSION      (macOS: only dist/SpaceShooter.app)
#
# Run `cargo build --release` first. macOS gets SpaceShooter.app in a .dmg,
# Windows a .zip with the .exe, Linux a .tar.gz. The game reads its assets
# from next to the executable (Contents/Resources inside the .app).
set -euo pipefail

platform=${1:?platform: macos, app, windows or linux}
version=${2:?version, e.g. 0.2.0}
root=$(cd "$(dirname "$0")/.." && pwd)
dist="$root/dist"
name="SpaceShooter-$version"
rm -rf "$dist"
mkdir -p "$dist"

copy_assets() {
  mkdir -p "$1"
  # Copy without macOS metadata or editor leftovers.
  (cd "$root" && tar --exclude='.DS_Store' --exclude='*.blend1' -cf - assets) | (cd "$1" && tar -xf -)
  cp "$root/assets/CREDITS.md" "$1/CREDITS.md"
}

bundle_app() {
    app="$dist/SpaceShooter.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$root/target/release/space_shooter" "$app/Contents/MacOS/SpaceShooter"
    cp "$root/packaging/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
    copy_assets "$app/Contents/Resources"
    sed "s/@VERSION@/$version/g" "$root/packaging/Info.plist" > "$app/Contents/Info.plist"
    # Ad-hoc signature: Apple Silicon refuses to run unsigned code at all.
    codesign --force --deep --sign - "$app"
}

case "$platform" in
  app)
    bundle_app
    ;;
  macos)
    bundle_app
    staging="$dist/dmg"
    mkdir -p "$staging"
    mv "$app" "$staging/"
    ln -s /Applications "$staging/Applications"
    hdiutil create -volname SpaceShooter -srcfolder "$staging" -ov -format UDZO "$dist/$name-macos-arm64.dmg"
    rm -rf "$staging"
    ;;
  windows)
    folder="$dist/$name"
    mkdir -p "$folder"
    cp "$root/target/release/space_shooter.exe" "$folder/SpaceShooter.exe"
    copy_assets "$folder"
    (cd "$dist" && 7z a -tzip -mx=5 "$name-windows-x64.zip" "$name" > /dev/null)
    rm -rf "$folder"
    ;;
  linux)
    folder="$dist/$name"
    mkdir -p "$folder"
    cp "$root/target/release/space_shooter" "$folder/spaceshooter"
    cp "$root/packaging/icon.png" "$folder/spaceshooter.png"
    copy_assets "$folder"
    tar -C "$dist" -czf "$dist/$name-linux-x64.tar.gz" "$name"
    rm -rf "$folder"
    ;;
  *)
    echo "unknown platform: $platform" >&2
    exit 1
    ;;
esac
ls -lh "$dist"
