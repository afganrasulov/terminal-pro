-- Ayarlar panelinde (sağ üstteki dişli, ⌘,) açıp kapattığın seçenekler.
-- Seçimin ~/.wezterm-tercihler.json dosyasında saklanır, paketi güncellesen de kalır.

local wezterm = require 'wezterm'
local platform = require 'ayarlar.platform'

local M = {}

local DOSYA = wezterm.home_dir .. (platform.windows and '\\.wezterm-tercihler.json' or '/.wezterm-tercihler.json')
local json_yaz = (wezterm.serde and wezterm.serde.json_encode) or wezterm.json_encode
local json_oku = (wezterm.serde and wezterm.serde.json_decode) or wezterm.json_parse

function M.oku()
  local f = io.open(DOSYA, 'r')
  if not f then return {} end
  local metin = f:read('*a')
  f:close()
  local ok, t = pcall(json_oku, metin)
  return (ok and type(t) == 'table') and t or {}
end

function M.yaz(t)
  local f = io.open(DOSYA, 'w')
  if f then f:write(json_yaz(t)) f:close() end
  wezterm.reload_configuration()
end

-- Bir seçeneği tersine çevirir; `simdiki` dosyada yoksa kullanılan değerdir.
function M.cevir(ad, simdiki)
  local t = M.oku()
  local deger = t[ad]
  if deger == nil then deger = simdiki end
  t[ad] = not deger
  M.yaz(t)
end

-- Kaydedilmiş seçimleri ayarlara uygular (wezterm.lua en sonda çağırır).
function M.uygula(config)
  local t = M.oku()
  local sekmeler = require 'ayarlar.sekmeler'
  local oturum = require 'ayarlar.oturum'
  if t.son_kullanilan_ustte ~= nil then sekmeler.son_kullanilan_ustte = t.son_kullanilan_ustte end
  if t.animasyon ~= nil then sekmeler.animasyon = t.animasyon end
  if t.park_acik ~= nil then oturum.park_acik = t.park_acik end
  pcall(function()
    config.side_tab_bar_recent_first = sekmeler.son_kullanilan_ustte
    config.side_tab_bar_animations = sekmeler.animasyon
    config.claude_auto_park = oturum.park_acik
  end)

  -- Arayüz dili ve yapay zekâ araçlarının cevap dili.
  local dil = t.dil == 'en' and 'en' or 'tr'
  pcall(function() config.ui_language = dil end)
  require('ayarlar.yapay_zeka').uygula(dil)

  -- Yeni sekmelerin rengi: renk kartındaki "Yeni sekmelerde bu renk" ile değişir.
  pcall(function()
    config.side_tab_bar_default_color = t.sekme_varsayilan_renk or sekmeler.varsayilan_renk
    config.side_tab_bar_default_fill = (t.sekme_varsayilan_doluluk or sekmeler.varsayilan_doluluk) / 100
  end)

  local tema = require 'ayarlar.tema'
  tema.uygula(config, t.tema)
  tema.olaylar()

  local sekmeler_m, oturum_m = sekmeler, oturum
  wezterm.on('settings-toggle-recent-first', function()
    M.cevir('son_kullanilan_ustte', sekmeler_m.son_kullanilan_ustte)
  end)
  wezterm.on('settings-toggle-animations', function()
    M.cevir('animasyon', sekmeler_m.animasyon)
  end)
  wezterm.on('settings-language', function()
    local t2 = M.oku()
    t2.dil = t2.dil == 'en' and 'tr' or 'en'
    M.yaz(t2)
  end)
  wezterm.on('side-tab-default-color', function(_, pane)
    local d = pane and pane:get_user_vars() or {}
    local renk = d.sekme_renk
    if not (renk and renk:match('^#%x%x%x%x%x%x$')) then return end
    local t2 = M.oku()
    t2.sekme_varsayilan_renk = renk
    t2.sekme_varsayilan_doluluk = tonumber(d.sekme_renk_doluluk) or sekmeler_m.varsayilan_doluluk
    M.yaz(t2)
  end)
  wezterm.on('settings-toggle-auto-park', function()
    M.cevir('park_acik', oturum_m.park_acik)
  end)
end

return M
