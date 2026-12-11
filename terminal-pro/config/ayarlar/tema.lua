-- Temalar: Ayarlar (⌘,) → Görünüm → Tema… ile seçilir, seçim hemen uygulanır.
--
-- Kendi temanı yapmak için seçicinin en altındaki "Yeni tema oluştur…" satırını seç:
-- şu anki temanın kopyası ~/.wezterm-temalar/ klasörüne yazılır ve düzenleyicide açılır.
-- Renkleri değiştirip kaydettiğin anda pencere yeni renklere geçer. O klasördeki her
-- .lua dosyası seçicide kendi adıyla görünür; paketi güncellesen de silinmez.

local wezterm = require 'wezterm'
local L = require('ayarlar.dil').t
local platform = require 'ayarlar.platform'

local M = {}

-- Hiç seçim yapılmadıysa kullanılan tema. 'sistem' = Mac/Windows açık-koyu moduna uyar.
-- kisisel.lua'da değiştirebilirsin: require('ayarlar.tema').varsayilan = 'Kent (iTerm)'
M.varsayilan = 'sistem'

local AYRAC = platform.windows and '\\' or '/'
M.klasor = wezterm.home_dir .. AYRAC .. '.wezterm-temalar'

-- ── macOS teması ─────────────────────────────────────────────────────────────────────────
-- Mac'in kendi görünümü: açık-koyu moduna uyar, Sistem Ayarları'ndaki vurgu rengini
-- (imleç, seçim) ve Terminal uygulamasının SF Mono yazı tipini kullanır. Pencere hafif
-- buzlu cam; "Saydamlığı azalt" açıksa düz. Sekme paneli ayrı tonda, ince çizgi ve
-- terminalden panele düşen yumuşak gölgeyle ayrılır.
local SF_MONO = '/System/Applications/Utilities/Terminal.app/Contents/Resources/Fonts'

-- Sistem Ayarları → Görünüm → Vurgu rengi (koyu, açık).
local VURGU = {
  ['-1'] = { '#98989d', '#8e8e93' }, -- grafit
  ['0'] = { '#ff453a', '#ff3b30' },
  ['1'] = { '#ff9f0a', '#ff9500' },
  ['2'] = { '#ffd60a', '#ffcc00' },
  ['3'] = { '#32d74b', '#28cd41' },
  ['4'] = { '#0a84ff', '#007aff' },
  ['5'] = { '#bf5af2', '#af52de' },
  ['6'] = { '#ff375f', '#ff2d55' },
}

local function mac_oku(alan, anahtar)
  local ok, _, cikti = pcall(wezterm.run_child_process, { 'defaults', 'read', alan, anahtar })
  if not ok or not cikti then return nil end
  local deger = cikti:gsub('%s+$', '')
  return deger ~= '' and deger or nil
end

local mac_onbellek
local function mac_temasi()
  if mac_onbellek then return mac_onbellek[1], mac_onbellek[2] end
  local koyu = require('ayarlar.gorunum').koyu_mu()
  local vurgu = (VURGU[mac_oku('-g', 'AppleAccentColor') or '4'] or VURGU['4'])[koyu and 1 or 2]
  local duz = mac_oku('com.apple.universalaccess', 'reduceTransparency') == '1'
  local r, g, b = wezterm.color.parse(vurgu):srgba_u8()
  local secim = string.format('rgba(%d,%d,%d,%.2f)', r, g, b, koyu and 0.42 or 0.28)
  local renkler
  if koyu then
    renkler = {
      background = '#1e1e1e', foreground = '#e5e5e7',
      cursor_bg = vurgu, cursor_border = vurgu, cursor_fg = '#1e1e1e',
      selection_bg = secim, selection_fg = '#ffffff',
      ansi = { '#3a3a3c', '#ff453a', '#32d74b', '#ffd60a', '#0a84ff', '#bf5af2', '#64d2ff', '#e5e5e7' },
      brights = { '#8e8e93', '#ff6961', '#30db5b', '#ffd426', '#409cff', '#da8fff', '#70d7ff', '#ffffff' },
    }
  else
    renkler = {
      background = '#ffffff', foreground = '#1d1d1f',
      cursor_bg = vurgu, cursor_border = vurgu, cursor_fg = '#ffffff',
      selection_bg = secim, selection_fg = '#1d1d1f',
      ansi = { '#1d1d1f', '#d70015', '#248a3d', '#a05a00', '#0040dd', '#8944ab', '#0071a4', '#8e8e93' },
      brights = { '#636366', '#ff3b30', '#34c759', '#c93400', '#007aff', '#af52de', '#32ade6', '#3a3a3c' },
    }
  end
  local pencere = {
    panel = koyu and '#28282a' or '#ececee',
    cizgi = koyu and 'rgba(0,0,0,0.65)' or 'rgba(0,0,0,0.13)',
    golge = koyu and 1.0 or 0.55,
    -- Mac kenar çubuğu gibi: panel buzlu cam, terminal düz.
    saydamlik = duz and 1.0 or 0.8,
    panel_saydamlik = duz and 1.0 or (koyu and 0.78 or 0.72),
    icerik_saydamlik = duz and nil or 1.0,
    bulaniklik = duz and 0 or 40,
    yazi_klasoru = SF_MONO,
    yazi_tipi = 'SF Mono',
  }
  mac_onbellek = { renkler, pencere }
  return renkler, pencere
end

-- Pakette gelen temalar. `sema` WezTerm'in içindeki hazır bir renk düzenidir;
-- `renkler` doğrudan renk listesidir.
M.hazir = {
  { ad = 'macOS', aciklama = 'Mac’in modu, vurgu rengi, SF Mono, buzlu cam', mac = true },
  {
    ad = 'Kent (iTerm)',
    aciklama = 'iTerm2’deki Kent profili',
    renkler = {
      foreground = '#dcdcdc',
      background = '#15191f',
      cursor_bg = '#ffffff',
      cursor_fg = '#000000',
      cursor_border = '#ffffff',
      selection_bg = '#b3d7ff',
      selection_fg = '#000000',
      ansi = { '#14191e', '#b43c2a', '#00c200', '#c7c400', '#2744c7', '#c040be', '#00c5c7', '#c7c7c7' },
      brights = { '#686868', '#dd7975', '#58e790', '#ece100', '#a7abf2', '#e17ee1', '#60fdff', '#ffffff' },
    },
    pencere = { ikon = '#c8d94a' },
  },
  { ad = 'Catppuccin Mocha', sema = 'Catppuccin Mocha' },
  { ad = 'Catppuccin Latte', sema = 'Catppuccin Latte' },
  { ad = 'Tokyo Night', sema = 'Tokyo Night' },
  { ad = 'GitHub Dark', sema = 'GitHub Dark' },
  { ad = 'Gruvbox', sema = 'Gruvbox dark, medium (base16)' },
  { ad = 'Nord', sema = 'Nord (Gogh)' },
  { ad = 'Rosé Pine', sema = 'Rosé Pine (Gogh)' },
  { ad = 'Dracula', sema = 'Dracula (Official)' },
}

-- ── Okuma ────────────────────────────────────────────────────────────────────────────────
local function hazir_renkler(t)
  if t.renkler then return t.renkler end
  return wezterm.color.get_builtin_schemes()[t.sema]
end

-- ~/.wezterm-temalar/*.lua: her dosya { ad = '…', renkler = { … } } döndürür.
local function kendi_temalar()
  local liste = {}
  local ok, dosyalar = pcall(wezterm.glob, M.klasor .. AYRAC .. '*.lua')
  if not ok then return liste end
  table.sort(dosyalar)
  for _, yol in ipairs(dosyalar) do
    local yuklendi, t = pcall(dofile, yol)
    if yuklendi and type(t) == 'table' and type(t.renkler) == 'table' then
      t.ad = t.ad or yol:match('([^/\\]+)%.lua$')
      t.yol = yol
      table.insert(liste, t)
    end
  end
  return liste
end

-- Tüm temalar: önce paketle gelenler, sonra senin yaptıkların.
function M.liste()
  local liste = {}
  for _, t in ipairs(M.hazir) do
    if t.mac then
      if platform.mac then
        local r, p = mac_temasi()
        table.insert(liste, { ad = t.ad, aciklama = t.aciklama, renkler = r, pencere = p })
      end
    else
      local r = hazir_renkler(t)
      if r then table.insert(liste, { ad = t.ad, aciklama = t.aciklama, renkler = r, pencere = t.pencere }) end
    end
  end
  for _, t in ipairs(kendi_temalar()) do
    table.insert(liste, { ad = t.ad, renkler = t.renkler, pencere = t.pencere, yol = t.yol, kendi = true })
  end
  return liste
end

local function bul(ad)
  for _, t in ipairs(M.liste()) do
    if t.ad == ad then return t end
  end
end

-- Zemin rengi koyu mu (algılanan parlaklık).
local function koyu_mu(renk)
  local ok, c = pcall(wezterm.color.parse, renk or '#000000')
  if not ok then return true end
  local r, g, b = c:srgba_u8()
  return (0.299 * r + 0.587 * g + 0.114 * b) < 140
end

-- ── Uygulama ─────────────────────────────────────────────────────────────────────────────
-- Seçili temayı ayarlara yazar. `secim` nil ise varsayılan kullanılır.
function M.uygula(config, secim)
  M.secili = secim or M.varsayilan
  local t = M.secili ~= 'sistem' and bul(M.secili) or nil
  if not t then
    M.secili = 'sistem'
    -- Açıkça "Sistem" seçildiyse kisisel.lua'daki renkleri de ezer.
    if secim then
      local gorunum = require 'ayarlar.gorunum'
      config.color_scheme = gorunum.koyu_mu() and gorunum.koyu_tema or gorunum.acik_tema
      local sema = wezterm.color.get_builtin_schemes()[config.color_scheme] or {}
      gorunum.cubuk_renkleri(config, sema, gorunum.koyu_mu())
    end
    return
  end
  if t.yol then
    -- Kendi temanı kaydettiğin anda pencere güncellensin.
    pcall(wezterm.add_to_config_reload_watch_list, t.yol)
  end
  config.color_schemes = config.color_schemes or {}
  config.color_schemes[t.ad] = t.renkler
  config.color_scheme = t.ad
  local koyu = koyu_mu(t.renkler.background)
  local p = t.pencere or {}
  -- Sekme paneli ve üst çubuk istenirse terminalden ayrı tonda.
  require('ayarlar.gorunum').cubuk_renkleri(config,
    { background = p.panel or t.renkler.background, foreground = t.renkler.foreground }, koyu)
  if p.panel and p.panel_saydamlik and p.panel_saydamlik < 1 then
    local r, g, b = wezterm.color.parse(p.panel):srgba_u8()
    local cam = string.format('rgba(%d,%d,%d,%.2f)', r, g, b, p.panel_saydamlik)
    config.window_frame.active_titlebar_bg = cam
    config.window_frame.inactive_titlebar_bg = cam
    local t = config.colors.tab_bar
    t.background, t.inactive_tab_edge, t.new_tab.bg_color = cam, cam, cam
  end
  pcall(function()
    if p.cizgi then config.side_tab_bar_divider_color = p.cizgi end
    if p.golge then config.side_tab_bar_shadow = p.golge end
    if p.ikon then config.side_tab_bar_icon_color = p.ikon end
    if p.icerik_saydamlik then config.side_tab_bar_content_opacity = p.icerik_saydamlik end
  end)
  if p.saydamlik then config.window_background_opacity = p.saydamlik end
  if p.bulaniklik then config.macos_window_background_blur = p.bulaniklik end
  if p.yazi_tipi then
    local f = p.yazi_klasoru and io.open(p.yazi_klasoru .. '/SF-Mono-Regular.otf', 'r')
    if f then f:close() end
    if not p.yazi_klasoru or f then
      if p.yazi_klasoru then config.font_dirs = { p.yazi_klasoru } end
      config.font = wezterm.font_with_fallback { p.yazi_tipi, 'JetBrains Mono', 'Symbols Nerd Font Mono' }
    end
  end
end

-- ── Seçici ───────────────────────────────────────────────────────────────────────────────
-- Her temanın yanında küçük bir önizleme: kendi zemininde altı renk noktası.
local function onizleme(r)
  local zemin = r.background or '#000000'
  local parca = { { Background = { Color = zemin } }, { Text = ' ' } }
  local renkler = r.ansi or {}
  for _, i in ipairs { 2, 3, 4, 5, 6, 7 } do
    table.insert(parca, { Foreground = { Color = renkler[i] or r.foreground or '#ffffff' } })
    table.insert(parca, { Text = '●' })
  end
  table.insert(parca, { Text = ' ' })
  table.insert(parca, 'ResetAttributes')
  return parca
end

local function etiket(t, secili)
  local parca = onizleme(t.renkler)
  table.insert(parca, { Text = '  ' .. t.ad })
  local not_ = t.kendi and 'senin teman' or t.aciklama
  if not_ then
    table.insert(parca, { Attribute = { Intensity = 'Half' } })
    table.insert(parca, { Text = '  · ' .. not_ })
    table.insert(parca, 'ResetAttributes')
  end
  if secili then table.insert(parca, { Text = '  ✓' }) end
  return wezterm.format(parca)
end

local function sec(ad)
  local tercihler = require 'ayarlar.tercihler'
  local t = tercihler.oku()
  t.tema = ad
  tercihler.yaz(t)
end

-- Dosya adı için sade bir ad: "Benim temam 2" → benim-temam-2
local function dosya_adi(ad)
  local s = ad:lower():gsub('ı', 'i'):gsub('ğ', 'g'):gsub('ü', 'u'):gsub('ş', 's'):gsub('ö', 'o'):gsub('ç', 'c')
  return (s:gsub('[^%w]+', '-'):gsub('^-+', ''):gsub('-+$', ''))
end

local function deger(v)
  if type(v) == 'table' then
    local p = {}
    for _, x in ipairs(v) do table.insert(p, string.format('%q', tostring(x))) end
    return '{ ' .. table.concat(p, ', ') .. ' }'
  end
  return string.format('%q', tostring(v))
end

-- Şu anki temanın kopyasını yeni bir dosyaya yazar, seçer ve düzenleyicide açar.
local function yeni_tema(window)
  local kaynak = bul(M.secili) or bul('Catppuccin Mocha') or M.liste()[1]
  local r = kaynak and kaynak.renkler or {}
  local ad, n = 'Benim temam', 1
  while bul(ad) do
    n = n + 1
    ad = 'Benim temam ' .. n
  end
  local sira = {
    { 'background', 'zemin' }, { 'foreground', 'yazı' },
    { 'cursor_bg', 'imleç' }, { 'cursor_fg', 'imlecin üstündeki harf' }, { 'cursor_border', 'imleç kenarı' },
    { 'selection_bg', 'seçili alan' }, { 'selection_fg', 'seçili yazı' },
    { 'ansi', 'siyah, kırmızı, yeşil, sarı, mavi, mor, camgöbeği, beyaz' },
    { 'brights', 'aynı sıra, parlak tonlar' },
  }
  local satirlar = {
    '-- ' .. ad .. ' — "' .. (kaynak and kaynak.ad or '') .. '" temasından kopyalandı.',
    '-- Renkleri değiştirip kaydet: pencere hemen yeni renklere geçer.',
    '-- Ad satırını değiştirirsen seçicide yeni adla görünür (sonra Tema…’dan yeniden seç).',
    '',
    'return {',
    '  ad = ' .. string.format('%q', ad) .. ',',
    '  renkler = {',
  }
  for _, s in ipairs(sira) do
    if r[s[1]] then
      table.insert(satirlar, string.format('    %s = %s, -- %s', s[1], deger(r[s[1]]), s[2]))
    end
  end
  table.insert(satirlar, '  },')
  -- Pencere: sekme panelinin tonu, ayırıcı çizgi, gölge, saydamlık, yazı tipi.
  local p = kaynak and kaynak.pencere or {}
  local pencere_satirlari = {
    { 'panel', 'sekme panelinin ve üst çubuğun rengi', '#28282a' },
    { 'cizgi', 'panel ile terminal arasındaki çizgi', 'rgba(0,0,0,0.65)' },
    { 'golge', 'çizginin soluna düşen gölge, 0 ile 1 arası', 1.0 },
    { 'ikon', 'sekme adlarının önündeki terminal simgesinin rengi', '#c8d94a' },
    { 'saydamlik', 'pencere saydamlığı, 1 = düz', 0.7 },
    { 'panel_saydamlik', 'sekme paneli ne kadar dolu, 1 = düz', 0.5 },
    { 'icerik_saydamlik', 'terminal alanı ne kadar dolu, 1 = düz', 0.97 },
    { 'bulaniklik', 'saydam pencerenin arkası ne kadar bulanık (Mac)', 30 },
    { 'yazi_tipi', 'yazı tipi', 'SF Mono' },
    { 'yazi_klasoru', 'yazı tipinin klasörü (sistemde kurulu değilse)', SF_MONO },
  }
  table.insert(satirlar, '  pencere = {')
  for _, s in ipairs(pencere_satirlari) do
    local v = p[s[1]]
    if v ~= nil then
      table.insert(satirlar, string.format('    %s = %s, -- %s', s[1], type(v) == 'number' and tostring(v) or deger(v), s[2]))
    else
      local ornek = type(s[3]) == 'number' and tostring(s[3]) or deger(s[3])
      table.insert(satirlar, string.format('    -- %s = %s, -- %s', s[1], ornek, s[2]))
    end
  end
  table.insert(satirlar, '  },')
  table.insert(satirlar, '}')
  table.insert(satirlar, '')

  if platform.windows then
    wezterm.run_child_process { 'cmd', '/c', 'mkdir', M.klasor }
  else
    wezterm.run_child_process { 'mkdir', '-p', M.klasor }
  end
  local yol = M.klasor .. AYRAC .. dosya_adi(ad) .. '.lua'
  local f = io.open(yol, 'w')
  if not f then
    window:toast_notification(L('Tema', 'Theme'), L('Dosya yazılamadı: ', 'Could not write file: ') .. yol, nil, 4000)
    return
  end
  f:write(table.concat(satirlar, '\n'))
  f:close()
  sec(ad)
  if platform.mac then
    wezterm.background_child_process { 'open', '-t', yol }
  else
    wezterm.background_child_process { 'notepad.exe', yol }
  end
end

function M.secici(window, pane)
  local secenekler = {
    { id = 'sistem', label = wezterm.format {
      { Text = ' ◐        Sistem' },
      { Attribute = { Intensity = 'Half' } },
      { Text = L('  · Mac/Windows açık-koyu moduna uyar', '  · follows Mac/Windows light/dark mode') },
      'ResetAttributes',
      { Text = M.secili == 'sistem' and '  ✓' or '' },
    } },
  }
  for _, t in ipairs(M.liste()) do
    table.insert(secenekler, { id = 'tema:' .. t.ad, label = etiket(t, t.ad == M.secili) })
  end
  table.insert(secenekler, { id = 'yeni', label = L(' ＋       Yeni tema oluştur…', ' ＋       Create a new theme…') })
  if wezterm.home_dir then
    table.insert(secenekler, { id = 'klasor', label = L(' ▤        Tema klasörünü aç', ' ▤        Open themes folder') })
  end

  window:perform_action(wezterm.action.InputSelector {
    title = L('Tema', 'Theme'),
    description = L('Seç, hemen uygulansın. Yazarak ara · Esc kapat', 'Pick one to apply it now. Type to search · Esc to close'),
    fuzzy_description = L('Ara: ', 'Search: '),
    choices = secenekler,
    action = wezterm.action_callback(function(w, _, id)
      if not id then return end
      if id == 'sistem' then
        sec('sistem')
      elseif id == 'yeni' then
        yeni_tema(w)
      elseif id == 'klasor' then
        if platform.mac then
          wezterm.run_child_process { 'mkdir', '-p', M.klasor }
          wezterm.background_child_process { 'open', M.klasor }
        else
          wezterm.run_child_process { 'cmd', '/c', 'mkdir', M.klasor }
          wezterm.background_child_process { 'explorer.exe', M.klasor }
        end
      else
        sec(id:sub(6))
      end
    end),
  }, pane)
end

function M.olaylar()
  wezterm.on('settings-theme', function(window, pane) M.secici(window, pane) end)
end

return M
