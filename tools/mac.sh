#!/bin/sh
# Builds toron as an app of the Mac: a window of its own, with toron itself and its pages inside.
# $1 is where it goes (default: ./toron.app). Needs a Mac with Xcode's command line tools, and no account with
# Apple: the signature names nobody, which is all that a Mac asks of a program that no browser fetched.
# The page for your phone needs a Clang that knows WebAssembly: `brew install llvm lld`.
set -eu
cd "$(dirname "$0")/.."
app="${1:-toron.app}"
version=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' core/places.blood)
export MACOSX_DEPLOYMENT_TARGET=15.0
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
blood build desk -o "$app/Contents/MacOS/toron-app"
blood build daemon -o "$app/Contents/MacOS/toron"
BLOOD_CC="$(brew --prefix llvm)/bin/clang" BLOOD_WASM_LD="$(brew --prefix lld)/bin/wasm-ld" \
  blood build app --cdylib --target wasm32-unknown-unknown -o web/app.wasm
cp -R web "$app/Contents/Resources/"
icons=$(mktemp -d)/toron.iconset
mkdir "$icons"
for n in 16 32 128 256 512; do
  sips -z $n $n web/icon.png --out "$icons/icon_${n}x$n.png" >/dev/null
  test $n = 512 || sips -z $((n * 2)) $((n * 2)) web/icon.png --out "$icons/icon_${n}x$n@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/toron.icns"
cat > "$app/Contents/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>toron</string>
<key>CFBundleDisplayName</key><string>toron</string>
<key>CFBundleIdentifier</key><string>io.github.bangedorrunt.toron</string>
<key>CFBundleExecutable</key><string>toron-app</string>
<key>CFBundleIconFile</key><string>toron</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
END
plutil -lint "$app/Contents/Info.plist" >/dev/null
codesign --force --sign - "$app/Contents/MacOS/toron"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
