-- Sekmeyi düzenle: ikon ve açıklama. Arka plan görseli seçimi.
--   ⌘⇧I  sekmeye ikon      ⌘⇧E  sekmeye açıklama (üzerinde bekleyince kartta görünür)
--   ⌘⇧B  arka plan görseli
-- Windows'ta ⌘ yerine Ctrl+Shift+Alt.

local wezterm = require 'wezterm'
local L = require('ayarlar.dil').t
local act = wezterm.action
local platform = require 'ayarlar.platform'
local sekmeler = require 'ayarlar.sekmeler'

local M = {}

-- Gruplu ikon listesi. İstediğin emojiyi "Kendi ikonunu yaz" ile de koyabilirsin.
M.ikonlar = {
  { L('Proje', 'Project'), { '🚀', '⭐', '🔥', '💡', '🎯', '🧪', '🛠', '📦', '🧩', '🏗' } },
  { L('İş', 'Work'), { '💼', '💰', '📈', '🛒', '📣', '🤝', '📊', '🧾', '🏦', '📅' } },
  { L('İçerik', 'Content'), { '🎬', '🎙', '📸', '✍️', '📚', '🎨', '🎵', '📝', '🖼', '📰' } },
  { L('Teknik', 'Tech'), { '🤖', '🧠', '🖥', '📱', '🌐', '🗄', '🔒', '⚙️', '🐳', '🦀' } },
  { L('Renk', 'Color'), { '🔴', '🟠', '🟡', '🟢', '🔵', '🟣', '⚫', '⚪', '🟤', '💎' } },
}

local function ikon_sec(window, pane)
  local secenekler = {
    { id = '__yaz', label = L('✏️  Kendi ikonunu yaz (herhangi bir emoji)', '✏️  Type your own icon (any emoji)') },
    { id = '__sil', label = L('✕  İkonu kaldır', '✕  Remove icon') },
  }
  for _, grup in ipairs(M.ikonlar) do
    for _, ikon in ipairs(grup[2]) do
      table.insert(secenekler, { id = ikon, label = ikon .. '   ' .. grup[1] })
    end
  end
  window:perform_action(act.InputSelector {
    title = L('Sekme ikonu', 'Tab icon'),
    description = L('İkon seç, Enter. Yazarak ara (ör. "iş"), Esc vazgeç.', 'Pick an icon, Enter. Type to search, Esc to cancel.'),
    fuzzy_description = L('Ara: ', 'Search: '),
    choices = secenekler,
    fuzzy = true,
    action = wezterm.action_callback(function(w, p, id)
      if not id then return end
      if id == '__sil' then
        sekmeler.degisken_koy(p, 'sekme_ikon', '')
      elseif id == '__yaz' then
        w:perform_action(act.PromptInputLine {
          description = L('İkon (bir emoji ya da karakter):', 'Icon (an emoji or a character):'),
          action = wezterm.action_callback(function(_, p2, satir)
            if satir then sekmeler.degisken_koy(p2, 'sekme_ikon', satir) end
          end),
        }, p)
      else
        sekmeler.degisken_koy(p, 'sekme_ikon', id)
      end
    end),
  }, pane)
end

-- Yazı kutusu; destekleyen sürümde şimdiki değer hazır gelir.
local function sor(window, pane, baslik, simdiki, sonra)
  local ayar = {
    description = baslik,
    action = wezterm.action_callback(function(w, p, satir) sonra(w, p, satir) end),
  }
  local ok, eylem = pcall(function()
    local a = {}
    for k, v in pairs(ayar) do a[k] = v end
    a.initial_value = simdiki
    return act.PromptInputLine(a)
  end)
  if not ok then eylem = act.PromptInputLine(ayar) end
  window:perform_action(eylem, pane)
end

-- Sekmeyi düzenle: önce başlık, sonra açıklama. Sol panelde çift tık ya da ⌘⇧R.
function M.sekmeyi_duzenle(window, pane)
  local tab = window:active_tab()
  local degisken = pane:get_user_vars() or {}
  local ad = (tab:get_title() ~= '' and tab:get_title()) or degisken.sekme or ''
  sor(window, pane, 'Sekme başlığı  (boş: otomatik ad · Esc: vazgeç)', ad, function(w, p, yeni_ad)
    if yeni_ad == nil then return end
    w:active_tab():set_title('')
    sekmeler.degisken_koy(p, 'sekme', yeni_ad)
    local aciklama = (p:get_user_vars() or {}).sekme_aciklama or ''
    sor(w, p, 'Açıklama  (sekmenin üzerinde bekleyince görünür · boş: kaldır)', aciklama, function(_, p2, yeni)
      if yeni ~= nil then sekmeler.degisken_koy(p2, 'sekme_aciklama', yeni) end
    end)
  end)
end

-- Sekme rengi (iTerm'deki sekme rengi gibi). `sekme` komutunun paletiyle aynı.
M.renkler = {
  { '#4682dc', L('🔵  Mavi', '🔵  Blue') }, { '#3caa6e', L('🟢  Yeşil', '🟢  Green') }, { '#d7783c', L('🟠  Turuncu', '🟠  Orange') },
  { '#aa64d2', L('🟣  Mor', '🟣  Purple') }, { '#d25064', L('🔴  Kırmızı', '🔴  Red') }, { '#32aab4', L('🩵  Turkuaz', '🩵  Teal') },
  { '#c8a532', L('🟡  Sarı', '🟡  Yellow') }, { '#788296', L('⚪  Gri', '⚪  Gray') },
}

local function renk_sec(window, pane)
  local secenekler = { { id = '', label = L('✕   Rengi kaldır', '✕   Remove color') } }
  for _, r in ipairs(M.renkler) do table.insert(secenekler, { id = r[1], label = r[2] }) end
  window:perform_action(act.InputSelector {
    title = L('Sekme rengi', 'Tab color'),
    choices = secenekler,
    action = wezterm.action_callback(function(_, p, id)
      if id ~= nil then sekmeler.degisken_koy(p, 'sekme_renk', id) end
    end),
  }, pane)
end

local function aciklama_yaz(window, pane)
  local simdiki = (pane:get_user_vars() or {}).sekme_aciklama or ''
  window:perform_action(act.PromptInputLine {
    description = L('Sekme açıklaması (boş bırak: kaldır)', 'Tab description (leave empty to remove)')
      .. (simdiki ~= '' and (L('\nŞu an: ', '\nNow: ') .. simdiki) or ''),
    action = wezterm.action_callback(function(_, p, satir)
      if satir then sekmeler.degisken_koy(p, 'sekme_aciklama', satir) end
    end),
  }, pane)
end

-- ── Arka plan görseli ───────────────────────────────────────────────────────────────
local AYAR = wezterm.home_dir .. (platform.windows and '\\.wezterm-arkaplan.json' or '/.wezterm-arkaplan.json')
local json_coz = (wezterm.serde and wezterm.serde.json_decode) or wezterm.json_parse
local json_yaz = (wezterm.serde and wezterm.serde.json_encode) or wezterm.json_encode

local function arkaplan_oku()
  local f = io.open(AYAR, 'r')
  if not f then return nil end
  local metin = f:read('*a')
  f:close()
  local ok, a = pcall(json_coz, metin)
  return ok and type(a) == 'table' and a or nil
end

local function arkaplan_yaz(a)
  if not a then
    os.remove(AYAR)
  else
    local f = io.open(AYAR, 'w')
    if f then f:write(json_yaz(a)) f:close() end
  end
  wezterm.reload_configuration()
end

local function dosya_sec()
  if platform.mac then
    -- macOS'un kendi duvar kâğıtlarından başlar; istediğin klasöre geçebilirsin.
    local ok, cikti = wezterm.run_child_process {
      'osascript', '-e',
      'POSIX path of (choose file of type {"public.image"} with prompt "Arka plan görseli seç" '
        .. 'default location (POSIX file "/System/Library/Desktop Pictures"))',
    }
    local yol = ok and cikti:gsub('%s+$', '') or nil
    -- macOS duvar kâğıtları HEIC; WezTerm okuyamıyor → JPEG'e çevir (en çok 3840 px, RAM için).
    if yol and yol:lower():match('%.hei[cf]$') then
      for _, eski in ipairs(wezterm.glob(wezterm.home_dir .. '/.wezterm-arkaplan-*.jpg')) do
        os.remove(eski)
      end
      local hedef = wezterm.home_dir .. '/.wezterm-arkaplan-' .. os.time() .. '.jpg'
      local donustu = wezterm.run_child_process { 'sips', '-s', 'format', 'jpeg', '-Z', '3840', yol, '--out', hedef }
      return donustu and hedef or nil
    end
    return yol
  elseif platform.windows then
    local ok, cikti = wezterm.run_child_process {
      'powershell.exe', '-NoProfile', '-STA', '-Command',
      'Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; '
        .. "$d.Filter = 'Görseller|*.png;*.jpg;*.jpeg;*.webp;*.gif'; "
        .. "if ($d.ShowDialog() -eq 'OK') { $d.FileName }",
    }
    return ok and cikti:gsub('%s+$', '') or nil
  end
  return nil
end

local function arkaplan_menusu(window, pane)
  local a = arkaplan_oku()
  local secenekler = { { id = 'sec', label = L('🖼   Görsel seç…', '🖼   Choose image…') } }
  if a then
    table.insert(secenekler, { id = 'koyu', label = L('🌑   Daha koyu (yazı daha okunur)', '🌑   Darker (text easier to read)') })
    table.insert(secenekler, { id = 'acik', label = L('🌕   Daha açık (görsel daha belirgin)', '🌕   Lighter (image more visible)') })
    table.insert(secenekler, { id = 'kaldir', label = L('✕    Arka planı kaldır', '✕    Remove background') })
  end
  window:perform_action(act.InputSelector {
    title = L('Arka plan', 'Background'),
    description = a and (L('Şu an: ', 'Now: ') .. (a.yol:match('[^/\\]+$') or a.yol) .. string.format(L('  ·  karartma %%%d', '  ·  dimmed %%%d'), math.floor(a.karartma * 100 + 0.5)))
      or 'Uygulamanın arkasına istediğin görseli koy.',
    choices = secenekler,
    action = wezterm.action_callback(function(_, _, id)
      if id == 'sec' then
        local yol = dosya_sec()
        if yol and yol ~= '' then
          arkaplan_yaz { yol = yol, karartma = (a and a.karartma) or 0.82 }
        end
      elseif id == 'koyu' and a then
        a.karartma = math.min(0.95, a.karartma + 0.06)
        arkaplan_yaz(a)
      elseif id == 'acik' and a then
        a.karartma = math.max(0.4, a.karartma - 0.06)
        arkaplan_yaz(a)
      elseif id == 'kaldir' then
        arkaplan_yaz(nil)
      end
    end),
  }, pane)
end

-- Görseli pencerenin tamamına yayar; üstüne temanın zemin rengi yarı saydam biner,
-- böylece yazı her görselde okunur kalır.
function M.arkaplani_uygula(config, zemin)
  local a = arkaplan_oku()
  if not a or not a.yol then return end
  local f = io.open(a.yol, 'r')
  if not f then return end
  f:close()
  config.background = {
    { source = { File = a.yol }, width = 'Cover', height = 'Cover',
      horizontal_align = 'Center', vertical_align = 'Middle' },
    { source = { Color = zemin or '#15191f' }, width = '100%', height = '100%', opacity = a.karartma or 0.82 },
  }
  -- Bütünlük: üst çubuk ve sol panel tamamen saydam; görsel bütün pencerede aynı koyulukta
  -- (karartma katmanı tek). Panel ile terminali yalnız ince ayırıcı çizgi ayırır.
  local renk = wezterm.color.parse(zemin or '#15191f')
  local r, g, b = renk:srgba_u8()
  local cubuk = string.format('rgba(%d,%d,%d,0)', r, g, b)
  config.window_frame = config.window_frame or {}
  config.window_frame.active_titlebar_bg = cubuk
  config.window_frame.inactive_titlebar_bg = cubuk
  -- Sekme kartları da cam gibi: görsel altından görünür.
  local yazi = wezterm.color.parse(((config.color_schemes or {})[config.color_scheme] or {}).foreground or '#dcdcdc')
  local yr, yg, yb = yazi:srgba_u8()
  local cam = function(a) return string.format('rgba(%d,%d,%d,%.2f)', yr, yg, yb, a) end
  if config.colors and config.colors.tab_bar then
    local t = config.colors.tab_bar
    t.background = cubuk
    t.inactive_tab_edge = cubuk
    if t.inactive_tab then t.inactive_tab.bg_color = cam(0.06) end
    if t.active_tab then t.active_tab.bg_color = cam(0.06) end
    if t.inactive_tab_hover then t.inactive_tab_hover.bg_color = cam(0.11) end
  end
end

function M.uygula(config)
  local AS = platform.ana_shift
  config.keys = config.keys or {}
  for _, k in ipairs {
    { key = 'i', mods = AS, action = wezterm.action_callback(ikon_sec) },
    { key = 'e', mods = AS, action = wezterm.action_callback(aciklama_yaz) },
    { key = 'b', mods = AS, action = wezterm.action_callback(arkaplan_menusu) },
  } do table.insert(config.keys, k) end
  -- Üst çubuktaki panel düğmesi: sekme panelini bu pencerede gizler ya da gösterir.
  wezterm.on('side-tab-toggle', function(window)
    local o = window:get_config_overrides() or {}
    o.side_tab_bar_collapsed = not o.side_tab_bar_collapsed or nil
    window:set_config_overrides(o)
  end)
  -- Sol paneldeki sağ tık menüsünden gelenler.
  wezterm.on('side-tab-icon', function(window, pane) ikon_sec(window, pane) end)
  wezterm.on('side-tab-color', function(window, pane) renk_sec(window, pane) end)
  wezterm.on('side-tab-park', function(window, pane) require('ayarlar.oturum').elle_park(window, pane) end)
  -- Ayarlar panelinden (dişli) gelenler.
  wezterm.on('settings-background', function(window, pane) arkaplan_menusu(window, pane) end)
  wezterm.on('settings-closed-tabs', function(window, pane) require('ayarlar.oturum').gecmis(window, pane) end)
  wezterm.on('settings-undo-close', function(window, pane) require('ayarlar.oturum').geri_al(window, pane) end)
  wezterm.on('settings-workspaces', function(window, pane)
    window:perform_action(act.ShowLauncherArgs { flags = 'FUZZY|WORKSPACES', title = L('Çalışma alanı', 'Workspace') }, pane)
  end)
  wezterm.on('settings-open-config', function()
    local yol = wezterm.config_dir .. (platform.windows and '\\kisisel.lua' or '/kisisel.lua')
    local f = io.open(yol, 'r')
    if f then f:close() else
      -- Yoksa örnekten oluştur, boş dosya açılmasın.
      local o = io.open(wezterm.config_dir .. (platform.windows and '\\kisisel.ornek.lua' or '/kisisel.ornek.lua'), 'r')
      local w = io.open(yol, 'w')
      if w then w:write(o and o:read('*a') or '') w:close() end
      if o then o:close() end
    end
    if platform.mac then
      wezterm.background_child_process { 'open', '-t', yol }
    else
      wezterm.background_child_process { 'notepad.exe', yol }
    end
  end)
  -- Sol panelde bir sekmeye çift tıklayınca.
  wezterm.on('side-tab-edit', function(window, pane) M.sekmeyi_duzenle(window, pane) end)
  local kisayollar = require 'ayarlar.kisayollar'
  table.insert(kisayollar.liste, #kisayollar.liste, { 'Sekmeye ikon', '⇧I' })
  table.insert(kisayollar.liste, #kisayollar.liste, { 'Yalnız açıklama', '⇧E' })
  table.insert(kisayollar.liste, #kisayollar.liste, { 'Arka plan görseli', '⇧B' })
end

return M
