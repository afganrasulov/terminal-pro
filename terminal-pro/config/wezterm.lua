-- WezTerm hazır ayarları — giriş dosyası.
--
-- Bu dosyayı değiştirmene gerek yok. Kendi ayarların için `kisisel.lua` dosyasını kullan
-- (örnek: `kisisel.ornek.lua`). Paketi güncellediğinde kendi ayarların kaybolmaz.
--
-- Kaydettiğin anda WezTerm ayarları yeniden yükler; uygulamayı kapatıp açmana gerek yok.

local wezterm = require 'wezterm'
local config = wezterm.config_builder()

require('ayarlar.gorunum').uygula(config)
require('ayarlar.sekmeler').uygula(config)
require('ayarlar.kisayollar').uygula(config)
require('ayarlar.durum').uygula(config)
require('ayarlar.oturum').uygula(config)
require('ayarlar.duzen').uygula(config)
require('ayarlar.platform').uygula(config)

-- Kişisel ayarlar en son: buradaki her şey yukarıdakileri ezer.
local var, kisisel = pcall(require, 'kisisel')
if var and type(kisisel) == 'table' and kisisel.uygula then
  kisisel.uygula(config)
end

-- Ayarlar panelinde (dişli, ⌘,) açıp kapattıkların: kisisel.lua'dan da sonra, son söz senin.
require('ayarlar.tercihler').uygula(config)

-- Arka plan görseli (⌘⇧B) en son: temanın zemin rengini bilmesi gerekiyor.
do
  local sema = (config.color_schemes or {})[config.color_scheme]
    or wezterm.color.get_builtin_schemes()[config.color_scheme] or {}
  require('ayarlar.duzen').arkaplani_uygula(config, sema.background)
end

return config
