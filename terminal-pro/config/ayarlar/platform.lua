-- Mac ile Windows arasındaki farklar tek yerde.

local wezterm = require 'wezterm'

local M = {}

M.mac = wezterm.target_triple:find('darwin') ~= nil
M.windows = wezterm.target_triple:find('windows') ~= nil

-- Kısayolların ana tuşu: Mac'te ⌘, Windows'ta Ctrl+Shift (Ctrl tek başına kabuğa ait).
M.ana = M.mac and 'CMD' or 'CTRL|SHIFT'
M.ana_shift = M.mac and 'CMD|SHIFT' or 'CTRL|SHIFT|ALT'
-- Her yerden aç/gizle kısayolu (yalnız bu paketin sürümünde). Mac: ⌥Space (iTerm gibi).
-- Windows'ta Alt+Space pencere menüsünü açtığı için Ctrl+Alt+Space.
M.genel_kisayol = M.mac and 'alt+space' or 'ctrl+alt+space'

-- Paneller arası geçiş: Mac'te ⌘⌥ + ok, Windows'ta Alt + ok.
M.panel = M.mac and 'CMD|ALT' or 'ALT'

function M.uygula(config)
  pcall(function() config.global_hotkey = M.genel_kisayol end)
  if M.windows then
    -- PowerShell ile açıl (cmd.exe yerine).
    config.default_prog = { 'powershell.exe', '-NoLogo' }
    config.font_size = 11
  end
  if M.mac then
    -- Türkçe klavyede ⌥ ile yazılan karakterler (@, €, [ ] { } | \ …) doğru çıksın.
    config.send_composed_key_when_left_alt_is_pressed = true
    config.send_composed_key_when_right_alt_is_pressed = true
    config.native_macos_fullscreen_mode = true
  end
end

return M
