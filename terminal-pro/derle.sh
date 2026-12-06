#!/bin/zsh
# Terminal Pro'yu derler ve paketler.
# Kaynak: bu klasörün bir üstü. Adımlar ci/deploy.sh ile aynı.
# Çalıştır:  zsh derle.sh          → dist/Terminal Pro.app
#            zsh derle.sh --kur    → /Applications/Terminal Pro.app olarak kurar 
set -e
KAYNAK="${WEZTERM_KAYNAK:-${0:A:h:h}}"
DIST="${0:A:h}/dist"
PAKET="${0:A:h}"
APP="$DIST/Terminal Pro.app"
KIMLIK="com.kentedu.terminalpro"

cd "$KAYNAK"
cargo build --release -p wezterm-gui -p wezterm -p wezterm-mux-server -p strip-ansi-escapes

mkdir -p "$DIST"
rm -rf "$APP"
cp -r assets/macos/WezTerm.app "$APP"
rm -f "$APP"/*.dylib
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp -r assets/shell-integration/* "$APP/Contents/Resources"
cp -r assets/shell-completion "$APP/Contents/Resources"
tic -xe wezterm -o "$APP/Contents/Resources/terminfo" termwiz/data/wezterm.terminfo
for b in wezterm wezterm-gui wezterm-mux-server strip-ansi-escapes; do
  cp "target/release/$b" "$APP/Contents/MacOS/$b"
done
# Lisanslar: uygulamayla birlikte dağıtılmaları gerekiyor (MIT ve yazı tiplerinin lisansları).
mkdir -p "$APP/Contents/Resources/licenses"
cp LICENSE.md "$APP/Contents/Resources/licenses/LICENSE.md"
cp -r licenses/* assets/fonts/LICENSE_*.txt "$APP/Contents/Resources/licenses/"
# Ad, kimlik ve logo.
P="$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleName Terminal Pro" -c "Set :CFBundleDisplayName Terminal Pro" \
  -c "Set :CFBundleIdentifier $KIMLIK" -c "Set :CFBundleIconFile terminal-pro.icns" "$P"
rm -f "$APP/Contents/Resources/terminal.icns"
cp "$PAKET/logo/terminal-pro.icns" "$APP/Contents/Resources/terminal-pro.icns"
# Yerel imza. Başkalarına dağıtırken Apple geliştirici imzası + noter onayı gerekir.
codesign --force --deep --sign - "$APP"

if [ "$1" = "--kur" ]; then
  rm -rf "/Applications/Terminal Pro.app"
  cp -R "$APP" "/Applications/Terminal Pro.app"
  echo "✓ Kuruldu: /Applications/Terminal Pro.app"
else
  echo "✓ Hazır: $APP   (kurmak için: zsh derle.sh --kur)"
fi
