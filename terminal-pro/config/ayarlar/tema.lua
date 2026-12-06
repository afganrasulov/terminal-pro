-- Temalar: Ayarlar (⌘,) → Görünüm → Tema… ile seçilir, seçim hemen uygulanır.
--
-- Kendi temanı yapmak için seçicinin en altındaki "Yeni tema oluştur…" satırını seç:
-- şu anki temanın kopyası ~/.wezterm-temalar/ klasörüne yazılır ve düzenleyicide açılır.
-- Renkleri değiştirip kaydettiğin anda pencere yeni renklere geçer. O klasördeki her
-- .lua dosyası seçicide kendi adıyla görünür; paketi güncellesen de silinmez.

local wezterm = require 'wezterm'
local platform = require 'ayarlar.platform'

local M = {}

-- Hiç seçim yapılmadıysa kullanılan tema. 'sistem' = Mac/Windows açık-koyu moduna uyar.
-- kisisel.lua'da değiştirebilirsin: require('ayarlar.tema').varsayilan = 'Kent (iTerm)'
M.varsayilan = 'sistem'

local AYRAC = platform.windows and '\\' or '/'
M.klasor = wezterm.home_dir .. AYRAC .. '.wezterm-temalar'

-- Pakette gelen temalar. `sema` WezTerm'in içindeki hazır bir renk düzenidir;
-- `renkler` doğrudan renk listesidir.
M.hazir = {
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
    local r = hazir_renkler(t)
    if r then table.insert(liste, { ad = t.ad, aciklama = t.aciklama, renkler = r }) end
  end
  for _, t in ipairs(kendi_temalar()) do
    table.insert(liste, { ad = t.ad, renkler = t.renkler, yol = t.yol, kendi = true })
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
  require('ayarlar.gorunum').cubuk_renkleri(config, t.renkler, koyu_mu(t.renkler.background))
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
    window:toast_notification('Tema', 'Dosya yazılamadı: ' .. yol, nil, 4000)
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
      { Text = '  · Mac/Windows açık-koyu moduna uyar' },
      'ResetAttributes',
      { Text = M.secili == 'sistem' and '  ✓' or '' },
    } },
  }
  for _, t in ipairs(M.liste()) do
    table.insert(secenekler, { id = 'tema:' .. t.ad, label = etiket(t, t.ad == M.secili) })
  end
  table.insert(secenekler, { id = 'yeni', label = ' ＋       Yeni tema oluştur…' })
  if wezterm.home_dir then
    table.insert(secenekler, { id = 'klasor', label = ' ▤        Tema klasörünü aç' })
  end

  window:perform_action(wezterm.action.InputSelector {
    title = 'Tema',
    description = 'Seç, hemen uygulansın. Yazarak ara · Esc kapat',
    fuzzy_description = 'Ara: ',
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
