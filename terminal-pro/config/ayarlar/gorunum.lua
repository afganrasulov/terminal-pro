-- Görünüm: tema, yazı tipi, pencere.

local wezterm = require 'wezterm'

local M = {}

-- Mac/Windows açık-koyu moduna göre tema. İstersen kisisel.lua'da sabitle.
M.koyu_tema = 'Catppuccin Mocha'
M.acik_tema = 'Catppuccin Latte'

function M.koyu_mu()
  if wezterm.gui then
    return wezterm.gui.get_appearance():find('Dark') ~= nil
  end
  return true
end

-- Sekme çubuğunu verilen temaya göre boyar. Kendi temanı tanımlarsan (kisisel.lua) bunu çağır.
function M.cubuk_renkleri(config, tema, koyu)
  local zemin = tema.background or '#1e1e2e'
  local yazi = tema.foreground or '#cdd6f4'
  config.window_frame = {
    -- Sekme listesi düz yazı tipiyle: Mac'te SF Pro / Helvetica Neue, Windows'ta Segoe UI.
    font = wezterm.font_with_fallback {
      { family = 'SF Pro Text', weight = 'Medium' },
      { family = 'Helvetica Neue', weight = 'Medium' },
      { family = 'Segoe UI', weight = 'DemiBold' },
      'Symbols Nerd Font Mono',
    },
    font_size = 13.5,
    active_titlebar_bg = zemin,
    inactive_titlebar_bg = zemin,
  }
  local renk = wezterm.color.parse(zemin)
  -- Varsayılan sekmeler tek renk: zeminden biraz açık, koyu bir kart. Etkin sekme
  -- aynı renkte kalır, parlak yazısıyla ayrılır.
  local sekme = koyu and renk:lighten(0.045) or renk:darken(0.06)
  local etkin = sekme
  local uzerinde = koyu and renk:lighten(0.075) or renk:darken(0.09)
  local y = wezterm.color.parse(yazi)
  local soluk = koyu and y:darken(0.3):desaturate(0.6) or y:lighten(0.35):desaturate(0.6)
  config.colors = config.colors or {}
  config.colors.tab_bar = {
    background = zemin,
    inactive_tab_edge = zemin,
    active_tab = { bg_color = tostring(etkin), fg_color = yazi },
    inactive_tab = { bg_color = tostring(sekme), fg_color = tostring(soluk) },
    inactive_tab_hover = { bg_color = tostring(uzerinde), fg_color = yazi },
    new_tab = { bg_color = zemin, fg_color = tostring(soluk) },
    new_tab_hover = { bg_color = tostring(uzerinde), fg_color = yazi },
  }
  -- Sağ üst durum yazısı: göze batmayan soluk renk (durum.lua okur).
  M.durum_rengi = tostring(soluk)
end

function M.uygula(config)
  -- Yazıyı büyütüp küçültünce (sağ üstteki − + ya da ⌘+ ⌘−) pencere aynı boyda kalır;
  -- yalnız terminal yazısı değişir, sol panel ve üst çubuk olduğu gibi durur.
  config.adjust_window_size_when_changing_font_size = false

  -- Terminal Pro kendi sürümüyle gelir; WezTerm'in güncelleme bildirimi çıkmasın.
  config.check_for_updates = false

  config.color_scheme = M.koyu_mu() and M.koyu_tema or M.acik_tema

  -- Sekme çubuğu temayla aynı renkte (başlık çubuğu ayrı durmasın).
  local tema = wezterm.color.get_builtin_schemes()[config.color_scheme] or {}
  M.cubuk_renkleri(config, tema, M.koyu_mu())

  -- WezTerm'in içinde gelir; ayrıca yazı tipi kurmak gerekmez.
  config.font = wezterm.font_with_fallback { 'JetBrains Mono', 'Symbols Nerd Font Mono' }
  config.font_size = 14
  config.line_height = 1.1

  -- Sekmeler başlık çubuğunun içinde (Arc / Safari gibi), pencere düğmeleri solda.
  config.window_decorations = 'INTEGRATED_BUTTONS|RESIZE'
  config.window_padding = { left = 14, right = 14, top = 10, bottom = 8 }
  config.window_background_opacity = 0.97
  config.macos_window_background_blur = 24
  config.initial_cols = 130
  config.initial_rows = 36

  -- Bölünmüş panellerde odakta olmayan biraz sönük.
  config.inactive_pane_hsb = { saturation = 0.85, brightness = 0.7 }

  -- İmleç: yanıp sönmeyen ince çizgi.
  config.default_cursor_style = 'SteadyBar'

  -- Zil sesi yok; ekran hafifçe parlar.
  config.audible_bell = 'Disabled'
  config.visual_bell = {
    fade_in_duration_ms = 60,
    fade_out_duration_ms = 160,
    target = 'CursorColor',
  }

  -- Akıcı kaydırma (ProMotion ekranlarda 120 Hz).
  config.max_fps = 120
  config.animation_fps = 60

  -- Her sekme geçmişi bellekte tutar: 20.000 satır yeterli, RAM'i şişirmez.
  config.scrollback_lines = 20000
end

return M
