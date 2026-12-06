#!/bin/zsh
# WezTerm + hazır ayarlar — Mac kurulumu.
# Çalıştır:  zsh kur.sh
# Var olan ayarların silinmez; önce yedeklenir.
set -e

KLASOR="${0:A:h}/config"
HEDEF="$HOME/.config/wezterm"

if ! command -v brew >/dev/null 2>&1; then
  echo "Önce Homebrew gerekli: https://brew.sh adresindeki tek satırı Terminal'e yapıştır, sonra bunu tekrar çalıştır."
  exit 1
fi

if [ ! -d /Applications/WezTerm.app ]; then
  echo "→ WezTerm kuruluyor…"
  brew install --cask wezterm
else
  echo "✓ WezTerm zaten kurulu"
fi

mkdir -p "$HOME/.config"
if [ -L "$HEDEF" ] && [ "$(readlink "$HEDEF")" = "$KLASOR" ]; then
  echo "✓ Ayarlar zaten bağlı"
else
  if [ -e "$HEDEF" ] || [ -L "$HEDEF" ]; then
    YEDEK="$HEDEF.yedek-$(date +%Y%m%d-%H%M%S)"
    mv "$HEDEF" "$YEDEK"
    echo "✓ Eski ayarların yedeklendi: $YEDEK"
  fi
  if [ -e "$HOME/.wezterm.lua" ]; then
    mv "$HOME/.wezterm.lua" "$HOME/.wezterm.lua.yedek-$(date +%Y%m%d-%H%M%S)"
    echo "✓ Eski ~/.wezterm.lua yedeklendi (yoksa bu ayarları ezerdi)"
  fi
  ln -s "$KLASOR" "$HEDEF"
  echo "✓ Ayarlar bağlandı: $HEDEF → $KLASOR"
fi

if [ ! -e "$KLASOR/kisisel.lua" ]; then
  cp "$KLASOR/kisisel.ornek.lua" "$KLASOR/kisisel.lua"
  echo "✓ Kendi ayarların için kisisel.lua oluşturuldu"
fi

echo ""
echo "Bitti. WezTerm'i aç; ⌘/ ile tüm kısayolları görebilirsin."
open -a WezTerm
