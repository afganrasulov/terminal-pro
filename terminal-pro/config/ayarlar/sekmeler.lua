-- Sekmeler: konuya göre ad, arka planda iş bitince nokta, okunur genişlik.
--
-- Sekme adı şu sırayla seçilir:
--   1. Sen ad verdiysen (⌘⇧R ya da kabukta `sekme <ad>`) o ad.
--   2. İçinde çalışan program kendi başlığını koyduysa o başlık
--      (Claude Code konuşmanın konusunu yazar).
--   3. Yalnız kabuk açıksa bulunduğun klasörün adı.

local wezterm = require 'wezterm'
local L = require('ayarlar.dil').t

local M = {}

-- Sekme adının önünde sıra numarası (⌘1…9 için) görünsün mü?
M.numara_goster = true

-- Sol sekme paneli (yalnız bu paketin WezTerm sürümünde; resmî sürümde sekmeler üstte kalır).
M.yan_panel_genislik = '260pt'
M.arama_yazisi = L('Sekme ara', 'Search tabs') .. (require('ayarlar.platform').windows and '   Ctrl+Shift+P' or '   ⌘P')

-- true: en son kullandığın sekme kendiliğinden en üste çıkar (sürükle-bırak kapanır).
M.son_kullanilan_ustte = false

-- Sol panelde yumuşak geçişler (satırlar kayar, kart ve menü belirerek açılır).
-- Sistemde "Hareketi azalt" açıksa satırlar kaymaz, yalnız belirme kalır.
M.animasyon = true

-- Sol panel destekleniyor mu? (Ayar dosyası yüklenirken bir kez belirlenir.)
M.yan_panel_var = false

local KABUKLAR = { zsh = true, bash = true, fish = true, sh = true, pwsh = true, powershell = true, cmd = true, nu = true }

local B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
function M.base64(s)
  return ((s:gsub('.', function(x)
    local r, b = '', x:byte()
    for i = 8, 1, -1 do r = r .. (b % 2 ^ i - b % 2 ^ (i - 1) > 0 and '1' or '0') end
    return r
  end) .. '0000'):gsub('%d%d%d?%d?%d?%d?', function(x)
    if #x < 6 then return '' end
    local c = 0
    for i = 1, 6 do c = c + (x:sub(i, i) == '1' and 2 ^ (6 - i) or 0) end
    return B64:sub(c + 1, c + 1)
  end) .. ({ '', '==', '=' })[#s % 3 + 1])
end

-- Bir bölmenin kullanıcı değişkenini koyar (kabuktaki `sekme` komutunun yaptığı gibi).
-- Boş değer değişkeni temizler.
function M.degisken_koy(pane, ad, deger)
  pcall(function()
    pane:inject_output('\x1b]1337;SetUserVar=' .. ad .. '=' .. M.base64(deger or '') .. '\x07')
  end)
end

local function dosya_adi(yol)
  if not yol or yol == '' then return nil end
  yol = yol:gsub('[/\\]+$', '')
  return yol:match('([^/\\]+)$') or yol
end

local function klasor(pane)
  local cwd = pane.current_working_dir
  if not cwd then return nil end
  local yol = type(cwd) == 'userdata' and cwd.file_path or tostring(cwd):gsub('^file://[^/]*', '')
  if yol == wezterm.home_dir or yol == wezterm.home_dir .. '/' then return '~' end
  return dosya_adi(yol)
end

local function program(pane)
  local ad = dosya_adi(pane.foreground_process_name or '')
  return ad and ad:gsub('%.exe$', ''):lower() or ''
end

function M.sekme_adi(tab)
  if tab.tab_title and #tab.tab_title > 0 then
    return tab.tab_title
  end
  local pane = tab.active_pane
  local kabuk_adi = (pane.user_vars or {}).sekme
  if kabuk_adi and #kabuk_adi > 0 then
    return kabuk_adi
  end
  local prog = program(pane)
  local baslik = (pane.title or ''):gsub('^%s+', ''):gsub('%s+$', '')
  -- Program kendi başlığını koymadıysa başlık program adı ya da yol olur: klasörü göster.
  local anlamsiz = baslik == '' or KABUKLAR[baslik:lower()] or baslik:lower() == prog
    or baslik:find('^[~/]') or baslik:find('^%a:\\')
  if KABUKLAR[prog] or anlamsiz then
    return klasor(pane) or baslik
  end
  return baslik
end

-- Renk verilmemiş (yeni) sekmelerin rengi ve doluluğu (yüzde). Renk kartındaki
-- "Yeni sekmelerde bu renk" bunu ~/.wezterm-tercihler.json'a kaydeder.
M.varsayilan_renk = '#788296'
M.varsayilan_doluluk = 10

-- Sol paneli açar. Sürüm desteklemiyorsa hiçbir şey yapmaz ve false döner.
function M.yan_paneli_ac(config, genislik)
  local ok = pcall(function()
    config.side_tab_bar_width = genislik
    config.side_tab_bar_search_placeholder = M.arama_yazisi
  end)
  pcall(function() config.side_tab_bar_recent_first = M.son_kullanilan_ustte end)
  pcall(function() config.side_tab_bar_animations = M.animasyon end)
  M.yan_panel_var = ok
  if ok then
    -- Sekmeler solda; üst çubukta yalnız pencere düğmeleri ve durum bilgisi kalır.
    config.show_tabs_in_tab_bar = false
    config.show_new_tab_button_in_tab_bar = false
    config.tab_max_width = 60
  end
  return ok
end

function M.uygula(config)
  M.yan_paneli_ac(config, M.yan_panel_genislik)
  config.use_fancy_tab_bar = true
  if not M.yan_panel_var then
    config.tab_max_width = 34
    config.show_new_tab_button_in_tab_bar = true
  end
  config.hide_tab_bar_if_only_one_tab = false
  config.switch_to_last_active_tab_when_closing_tab = true

  wezterm.on('format-tab-title', function(tab, _, _, _, _, max_width)
    local ad = M.sekme_adi(tab)
    -- Arka plandaki sekmede yeni çıktı var (ör. Claude işini bitirdi): ●
    local isaret = ''
    if not tab.is_active then
      for _, p in ipairs(tab.panes) do
        if p.has_unseen_output then isaret = '● ' break end
      end
    end
    local sira = M.numara_goster and (tostring(tab.tab_index + 1) .. '  ') or ''
    local ikon = (tab.active_pane.user_vars or {}).sekme_ikon
    -- Sol panel ikonu kendi sütununda çizer; yazıya yalnız üst çubukta eklenir.
    ikon = (ikon and ikon ~= '' and not M.yan_panel_var) and (ikon .. '  ') or ''
    local metin = wezterm.truncate_right(' ' .. sira .. isaret .. ikon .. ad .. ' ', max_width)
    -- Kabukta `sekme <ad>` ile verilen renk (iTerm2'deki sekme rengi gibi).
    local renk = (tab.active_pane.user_vars or {}).sekme_renk
    -- Sol panel rengi kendisi çizer (doluluğuyla birlikte); yalnız üst çubukta boyanır.
    if renk and renk:match('^#%x%x%x%x%x%x$') and not M.yan_panel_var then
      local zemin = wezterm.color.parse(renk)
      if not tab.is_active then zemin = zemin:darken(0.35) end
      return { { Background = { Color = tostring(zemin) } }, { Foreground = { Color = '#ffffff' } }, { Text = metin } }
    end
    return metin
  end)

  -- Pencere başlığı: etkin sekmenin adı.
  wezterm.on('format-window-title', function(tab)
    return M.sekme_adi(tab)
  end)
end

return M
