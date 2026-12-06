-- Kendi ayarların. Bu dosyayı `kisisel.lua` adıyla kopyala ve istediğini değiştir.
-- Paket güncellenince `kisisel.lua` olduğu gibi kalır.
--
-- Tüm ayarlar: https://wezterm.org/config/lua/config/index.html
-- Hazır temalar (1000+): https://wezterm.org/colorschemes/index.html

local wezterm = require 'wezterm'
local act = wezterm.action

local M = {}

function M.uygula(config)
  -- Temayı sabitle (açık/koyu moda göre değişmesin):
  -- config.color_scheme = 'Tokyo Night'

  -- Yazı boyutu:
  -- config.font_size = 15

  -- Saydamlık (1 = tam opak):
  -- config.window_background_opacity = 1

  -- Kendi kısayolun (ör. ⌘E ile bir komut yazdır):
  -- table.insert(config.keys, { key = 'e', mods = 'CMD', action = act.SendString 'claude\n' })
end

return M
