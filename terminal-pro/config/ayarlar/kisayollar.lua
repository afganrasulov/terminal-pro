-- Kısayollar. Mac'te ⌘, Windows'ta Ctrl+Shift ile çalışır (platform.lua).
-- iTerm2'den gelenler için aynı alışkanlıklar korunur: ⌘T, ⌘D, ⌘K, ⌘1…9.

local wezterm = require 'wezterm'
local L = require('ayarlar.dil').t
local act = wezterm.action
local platform = require 'ayarlar.platform'

local M = {}

local A, AS = platform.ana, platform.ana_shift

-- Kopya kâğıdında (⌘/ ) görünen liste. Yeni kısayol eklersen buraya da yaz.
M.liste = {
  { L('Ayarlar (her şey burada)', 'Settings (everything is here)'), ',' },
  { 'Sekme ara', 'P' },
  { L('Tüm komutlar', 'All commands'), '⇧P' },
  { L('Sekmeyi düzenle (başlık + açıklama)', 'Edit tab (title + description)'), '⇧R' },
  { 'Yeni sekme / kapat', 'T / W' },
  { L('Kapatılan sekmeyi geri aç', 'Reopen closed tab'), '⇧T' },
  { L('Kapatılan sekmeler (geçmiş)', 'Closed tabs (history)'), 'Y' },
  { L('Yan yana böl / alta böl', 'Split right / split down'), 'D / ⇧D' },
  { L('Paneller arası geç', 'Move between panes'), L('⌥ + oklar', '⌥ + arrows') },
  { L('Paneli büyüt / geri al', 'Zoom pane / restore'), '⇧Enter' },
  { L('Ekranı temizle', 'Clear screen'), 'K' },
  { 'Metinde ara', 'F' },
  { L('Hızlı seç (yol, link, hash)', 'Quick select (path, link, hash)'), L('⇧Boşluk', '⇧Space') },
  { L('Çalışma alanları', 'Workspaces'), '⇧S' },
  { L('Sekmeyi sola / sağa taşı', 'Move tab left / right'), '⇧← / ⇧→' },
  { 'Bu liste', '/' },
}

local function kopya_kagidi(window, pane)
  local tus = platform.mac and '⌘' or 'Ctrl+Shift+'
  local secenekler = {}
  for _, k in ipairs(M.liste) do
    local kisayol = k[2]:find('^⌥') and k[2] or (tus .. k[2])
    table.insert(secenekler, { label = string.format('%-30s %s', k[1], kisayol) })
  end
  window:perform_action(act.InputSelector {
    title = L('Kısayollar', 'Shortcuts'),
    choices = secenekler,
    fuzzy = true,
    action = wezterm.action_callback(function() end),
  }, pane)
end

function M.uygula(config)
  config.keys = {
    -- Sekme ara: yazmaya başla, eşleşen sekmeye Enter ile git.
    { key = 'p', mods = A, action = require('ayarlar.sekmeler').yan_panel_var
      and act.ActivateSideTabSearch
      or act.ShowLauncherArgs { flags = 'FUZZY|TABS', title = L('Sekme ara', 'Search tabs') } },
    { key = 'p', mods = AS, action = act.ActivateCommandPalette },
    { key = '/', mods = A, action = wezterm.action_callback(kopya_kagidi) },
    -- Ayarlar paneli (sağ üstteki dişli). Mac'te her uygulamadaki gibi ⌘,
    { key = ',', mods = A, action = require('ayarlar.sekmeler').yan_panel_var
      and act.ActivateSettings
      or wezterm.action_callback(kopya_kagidi) },

    -- Sekmeyi düzenle: başlık + açıklama (sol panelde çift tık da aynısı).
    { key = 'r', mods = AS, action = require('ayarlar.sekmeler').yan_panel_var
      and act.ActivateSideTabEdit
      or wezterm.action_callback(function(window, pane)
        require('ayarlar.duzen').sekmeyi_duzenle(window, pane)
      end) },

    -- Sekmeler. Kapatırken içinde iş varsa sorar.
    { key = 't', mods = A, action = act.SpawnTab 'CurrentPaneDomain' },
    { key = 'w', mods = A, action = act.CloseCurrentPane { confirm = true } },
    -- En son kapatılan sekmeyi geri aç (Claude konuşması dahil).
    { key = 't', mods = AS, action = wezterm.action_callback(function(window, pane)
      require('ayarlar.oturum').geri_al(window, pane)
    end) },
    -- Kapatılan sekmelerin geçmişi: seç, kaldığın yerden açılsın.
    { key = 'y', mods = A, action = wezterm.action_callback(function(window, pane)
      require('ayarlar.oturum').gecmis(window, pane)
    end) },
    { key = 'LeftArrow', mods = AS, action = act.MoveTabRelative(-1) },
    { key = 'RightArrow', mods = AS, action = act.MoveTabRelative(1) },
    { key = 'Tab', mods = 'CTRL', action = act.ActivateTabRelative(1) },
    { key = 'Tab', mods = 'CTRL|SHIFT', action = act.ActivateTabRelative(-1) },

    -- Bölme (iTerm2 ile aynı).
    { key = 'd', mods = A, action = act.SplitHorizontal { domain = 'CurrentPaneDomain' } },
    { key = 'd', mods = AS, action = act.SplitVertical { domain = 'CurrentPaneDomain' } },
    { key = 'LeftArrow', mods = platform.panel, action = act.ActivatePaneDirection 'Left' },
    { key = 'RightArrow', mods = platform.panel, action = act.ActivatePaneDirection 'Right' },
    { key = 'UpArrow', mods = platform.panel, action = act.ActivatePaneDirection 'Up' },
    { key = 'DownArrow', mods = platform.panel, action = act.ActivatePaneDirection 'Down' },
    { key = 'Enter', mods = AS, action = act.TogglePaneZoomState },

    -- Ekranı ve geçmişi temizle.
    { key = 'k', mods = A, action = act.Multiple {
      act.ClearScrollback 'ScrollbackAndViewport',
      act.SendKey { key = 'L', mods = 'CTRL' },
    } },

    -- Arama ve hızlı seçim.
    { key = 'f', mods = A, action = act.Search 'CurrentSelectionOrEmptyString' },
    { key = 'Space', mods = AS, action = act.QuickSelect },

    -- Çalışma alanları: projeleri ayrı sekme gruplarında tut.
    { key = 's', mods = AS, action = act.ShowLauncherArgs { flags = 'FUZZY|WORKSPACES', title = L('Çalışma alanı', 'Workspace') } },

    -- Claude Code: Shift+Enter yeni satır (göndermeden).
    { key = 'Enter', mods = 'SHIFT', action = act.SendString '\x1b\r' },
  }

  if platform.mac then
    -- Mac metin düzenleme alışkanlıkları.
    local mac = {
      { key = 'LeftArrow', mods = 'OPT', action = act.SendString '\x1bb' },   -- kelime geri
      { key = 'RightArrow', mods = 'OPT', action = act.SendString '\x1bf' },  -- kelime ileri
      { key = 'LeftArrow', mods = 'CMD', action = act.SendString '\x01' },    -- satır başı
      { key = 'RightArrow', mods = 'CMD', action = act.SendString '\x05' },   -- satır sonu
      { key = 'Backspace', mods = 'CMD', action = act.SendString '\x15' },    -- satırı sil
      { key = 'Backspace', mods = 'OPT', action = act.SendString '\x17' },    -- kelimeyi sil
    }
    for _, k in ipairs(mac) do table.insert(config.keys, k) end
  end

  -- ⌘1…9: o sekmeye git (WezTerm'de zaten var; Windows'ta Ctrl+Shift+1…9 olur).
  -- ⌘C / ⌘V, ⌘+ / ⌘- (yazı boyutu), ⌘N (yeni pencere) de hazır gelir.
end

return M
