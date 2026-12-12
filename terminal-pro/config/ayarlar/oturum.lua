-- Oturum: pencereleri geri yükleme, kapatılan sekmeyi geri alma, Claude'u park etme (RAM).
-- Mac ve Windows'ta aynı çalışır; resmî WezTerm'de de çalışır.
--
--   • Geri yükleme: WezTerm kapanıp açılınca sekmeler klasörleri, adları ve renkleriyle geri gelir.
--     Claude çalışan sekmede Claude hemen başlamaz (RAM); istem satırında devam komutu hazır bekler, Enter yeter.
--   • Geri alma: ⌘⇧T (Windows: Ctrl+Shift+Alt+T) en son kapatılan sekmeyi geri açar.
--   • Geçmiş: ⌘Y (Windows: Ctrl+Shift+Y) kapatılan sekmelerin listesi; seçtiğin sekme klasöründe,
--     adı ve rengiyle açılır, Claude konuşması varsa kaldığı yerden devam eder. Uygulama kapanınca da kalır.
--   • Park: uzun süre boşta duran Claude oturumu `/exit` ile kapanır, sekme açık kalır, istem satırına
--     devam komutu yazılır. Bellek azalınca daha kısa sürede boşta kalanlar da park edilir.

local wezterm = require 'wezterm'
local L = require('ayarlar.dil').t
local mux = wezterm.mux
local platform = require 'ayarlar.platform'

local M = {}

-- ── Ayarlar (kisisel.lua'dan değiştirilebilir) ─────────────────────────────────────────────
M.geri_yukle = true            -- açılışta son oturumu geri getir
M.gecmis_boyu = 50             -- kapatılan sekmeler listesinde en çok kaç sekme tutulur
M.park_acik = true             -- boşta Claude oturumlarını park et
M.park_saat = 6                -- bu kadar saat boşta kalan Claude park edilir
M.dusuk_bellek = 15            -- boş bellek bu yüzdenin altına inince…
M.dusuk_bellek_dakika = 30     -- …bu kadar dakika boşta kalanlar da park edilir
M.devam_komutu = 'claude --resume {id}'  -- istem satırına yazılan komut ({id} = konuşma)
M.parkta_devam_yaz = true      -- park sonrası devam komutunu yaz (kabuğun kendisi yazıyorsa false)

-- ── Yardımcılar ───────────────────────────────────────────────────────────────────────────
local KAYIT = wezterm.home_dir .. (platform.windows and '\\.wezterm-oturum.json' or '/.wezterm-oturum.json')
local GECMIS = wezterm.home_dir .. (platform.windows and '\\.wezterm-kapananlar.json' or '/.wezterm-kapananlar.json')
local OTURUMLAR = wezterm.home_dir .. (platform.windows and '\\.claude\\sessions\\' or '/.claude/sessions/')

local json_coz = (wezterm.serde and wezterm.serde.json_decode) or wezterm.json_parse
local json_yaz = (wezterm.serde and wezterm.serde.json_encode) or wezterm.json_encode

local function dosya_oku(yol)
  local f = io.open(yol, 'r')
  if not f then return nil end
  local metin = f:read('*a')
  f:close()
  return metin
end

local function dosya_yaz(yol, metin)
  local gecici = yol .. '.yeni'
  local f = io.open(gecici, 'w')
  if not f then return end
  f:write(metin)
  f:close()
  os.remove(yol)
  os.rename(gecici, yol)
end

-- wezterm.GLOBAL sayı-anahtarlı tabloları okuyamıyor: karmaşık veriyi JSON metni olarak tut.
local function g_oku(anahtar)
  local metin = wezterm.GLOBAL[anahtar]
  if type(metin) ~= 'string' then return {} end
  local ok, deger = pcall(json_coz, metin)
  return (ok and type(deger) == 'table') and deger or {}
end

local function g_yaz(anahtar, deger)
  wezterm.GLOBAL[anahtar] = json_yaz(deger)
end

local function simdi_ms() return os.time() * 1000 end

local sekmeler = require 'ayarlar.sekmeler'

local function cwd_yolu(pane)
  local cwd = pane:get_current_working_dir()
  if not cwd then return nil end
  if type(cwd) == 'userdata' then return cwd.file_path end
  return (tostring(cwd):gsub('^file://[^/]*', ''))
end

-- Sekmenin adını, rengini (ve doluluğunu), ikonunu, açıklamasını ve son kullanımını geri koyar.
local DEGISKENLER = { 'sekme', 'sekme_renk', 'sekme_renk_doluluk', 'sekme_ikon', 'sekme_aciklama', 'sekme_son', 'sekme_acilis' }
local function degiskenleri_koy(pane, kayit)
  -- Eski kayıt biçimi (ad / renk).
  kayit.sekme = kayit.sekme or (kayit.ad ~= kayit.sekme_basligi and kayit.ad or nil)
  kayit.sekme_renk = kayit.sekme_renk or kayit.renk
  for _, ad in ipairs(DEGISKENLER) do
    local deger = kayit[ad]
    if deger and deger ~= '' then sekmeler.degisken_koy(pane, ad, tostring(deger)) end
  end
end

local function devam_metni(id)
  return (M.devam_komutu:gsub('{id}', id))
end

-- Bölmede çalışan Claude'un oturum kaydı (yoksa nil). Ucuz yol: önce programın adına bakılır.
local function claude_oturumu(pane)
  local ad = (pane:get_foreground_process_name() or ''):lower()
  if not (ad:find('claude') or ad:find('node')) then return nil end
  local bilgi = pane:get_foreground_process_info()
  if not bilgi then return nil end
  for _, pid in ipairs { bilgi.pid, bilgi.ppid } do
    local metin = pid and dosya_oku(OTURUMLAR .. tostring(pid) .. '.json')
    if metin then
      local ok, kayit = pcall(json_coz, metin)
      if ok and kayit and kayit.sessionId then return kayit end
    end
  end
  return nil
end

-- ── Anlık durum ──────────────────────────────────────────────────────────────────────────
-- Her sekmenin ilk bölmesi: klasör, ad, renk, Claude konuşması.
local function durum_al(claude_tara)
  -- Önündeki sekmelerin son kullanım zamanı şimdi.
  local son_kullanim = g_oku('son_kullanim')
  for _, gw in ipairs(wezterm.gui and wezterm.gui.gui_windows() or {}) do
    local ok, tab = pcall(function() return gw:active_tab() end)
    if ok and tab then son_kullanim[tostring(tab:tab_id())] = os.time() end
  end
  g_yaz('son_kullanim', son_kullanim)
  local onceki = g_oku('claude_onbellek')
  -- Claude kapandıktan sonra da sekmenin son konuşması hatırlanır (geçmişten devam için).
  local son_konusma = g_oku('claude_son')
  local claude = {}
  local pencereler = {}
  for _, pencere in ipairs(mux.all_windows()) do
    local liste = {}
    for _, sekme in ipairs(pencere:tabs()) do
      local pane = sekme:panes()[1]
      local degisken = pane:get_user_vars() or {}
      local anahtar = tostring(pane:pane_id())
      local oturum
      if claude_tara then
        local k = claude_oturumu(pane)
        oturum = k and k.sessionId or nil
      else
        oturum = onceki[anahtar]
      end
      claude[anahtar] = oturum
      if oturum then son_konusma[anahtar] = oturum end
      local son = son_kullanim[tostring(sekme:tab_id())] or tonumber(degisken.sekme_son)
      -- Açılış anı bölmeye yazılır: sekme adı (gün ve saat) yeniden açılışta da kalır.
      for _, b in ipairs(sekme:panes()) do
        local d = b:get_user_vars() or {}
        if not d.sekme_acilis or d.sekme_acilis == '' then
          sekmeler.degisken_koy(b, 'sekme_acilis', tostring(sekmeler.acilis(b:pane_id(), d)))
        end
      end
      local acilis = tonumber(degisken.sekme_acilis) or sekmeler.acilis(pane:pane_id(), degisken)
      table.insert(liste, {
        sekme_id = sekme:tab_id(),
        pane_id = pane:pane_id(),
        cwd = cwd_yolu(pane),
        sekme_basligi = sekme:get_title() ~= '' and sekme:get_title() or nil,
        sekme = degisken.sekme,
        sekme_renk = degisken.sekme_renk,
        sekme_renk_doluluk = degisken.sekme_renk_doluluk,
        sekme_ikon = degisken.sekme_ikon,
        sekme_aciklama = degisken.sekme_aciklama,
        sekme_son = son,
        sekme_acilis = acilis,
        claude = oturum,
        son_claude = son_konusma[anahtar],
      })
    end
    local etkin = pencere:active_tab()
    local aktif_id = etkin and etkin:tab_id()
    local aktif = 1
    for i, k in ipairs(liste) do if k.sekme_id == aktif_id then aktif = i end end
    table.insert(pencereler, { sekmeler = liste, aktif = aktif })
  end
  g_yaz('claude_onbellek', claude)
  g_yaz('claude_son', son_konusma)
  return pencereler
end

-- ── Kapatılan sekmeler (geçmiş) ─────────────────────────────────────────────────────────────
local function gecmis_oku()
  local ok, liste = pcall(json_coz, dosya_oku(GECMIS) or '')
  return (ok and type(liste) == 'table') and liste or {}
end

local function gecmis_yaz(liste)
  while #liste > M.gecmis_boyu do table.remove(liste, 1) end
  dosya_yaz(GECMIS, json_yaz(liste))
end

-- Kaybolan sekmeleri geçmişe ekler (en yenisi sonda).
local function kapananlari_bul(pencereler)
  local simdi = {}
  for _, p in ipairs(pencereler) do
    for _, s in ipairs(p.sekmeler) do simdi[tostring(s.sekme_id)] = s end
  end
  local yeni = {}
  for id, s in pairs(g_oku('son_sekmeler')) do
    if not simdi[id] then
      s.zaman = os.time()
      s.claude = s.claude or s.son_claude
      s.son_claude = nil
      table.insert(yeni, s)
    end
  end
  if #yeni > 0 then
    local liste = gecmis_oku()
    for _, s in ipairs(yeni) do table.insert(liste, s) end
    gecmis_yaz(liste)
  end
  g_yaz('son_sekmeler', simdi)
end

-- ── Park ─────────────────────────────────────────────────────────────────────────────────
local function park_et(pane, id)
  wezterm.log_info('Claude park ediliyor: ' .. id)
  pane:send_text('\x03')                                 -- yarım kalan yazıyı temizle
  wezterm.time.call_after(0.5, function()
    pane:send_text('/exit\r')
    if not M.parkta_devam_yaz then return end
    wezterm.time.call_after(4, function()
      local ad = (pane:get_foreground_process_name() or ''):lower()
      if not ad:find('claude') then pane:send_text(devam_metni(id)) end
    end)
  end)
end

-- Sağ tık menüsünden: bu sekmedeki Claude'u şimdi park et.
function M.elle_park(window, pane)
  local k = claude_oturumu(pane)
  if not k then
    window:toast_notification('Terminal Pro', L('Bu sekmede çalışan Claude yok.', 'No Claude is running in this tab.'), nil, 3000)
    return
  end
  if k.status ~= 'idle' then
    window:toast_notification('Terminal Pro', L('Claude şu an çalışıyor; işi bitince park edebilirsin.', 'Claude is working; you can park it when it is done.'), nil, 4000)
    return
  end
  park_et(pane, k.sessionId)
end

local function park_tara()
  if not M.park_acik then return end
  local bellek = (wezterm.GLOBAL.bellek or {}).yuzde
  local sinir_ms = M.park_saat * 3600 * 1000
  if bellek and bellek < M.dusuk_bellek then sinir_ms = M.dusuk_bellek_dakika * 60 * 1000 end
  -- Önünde durduğun sekmeye dokunma.
  local onundeki = {}
  for _, gw in ipairs(wezterm.gui and wezterm.gui.gui_windows() or {}) do
    local ok, pane = pcall(function() return gw:active_pane() end)
    if ok and pane then onundeki[pane:pane_id()] = true end
  end
  for _, pencere in ipairs(mux.all_windows()) do
    for _, sekme in ipairs(pencere:tabs()) do
      for _, pane in ipairs(sekme:panes()) do
        if not onundeki[pane:pane_id()] then
          local k = claude_oturumu(pane)
          local degisme = k and (k.statusUpdatedAt or k.updatedAt)
          if k and k.status == 'idle' and degisme and simdi_ms() - degisme > sinir_ms then
            park_et(pane, k.sessionId)
          end
        end
      end
    end
  end
end

-- ── Geri açma ────────────────────────────────────────────────────────────────────────────
local function sekme_adi(k)
  local ad = k.sekme or k.sekme_basligi
  if ad and ad ~= '' then return ad end
  return (k.cwd or ''):gsub('[/\\]+$', ''):match('[^/\\]+$') or 'Sekme'
end

local function once(zaman)
  local fark = os.time() - (zaman or os.time())
  if fark < 60 then return L('az önce', 'just now') end
  if fark < 3600 then return math.floor(fark / 60) .. L(' dk önce', ' min ago') end
  if fark < 86400 then return math.floor(fark / 3600) .. L(' saat önce', ' h ago') end
  local gun = math.floor(fark / 86400)
  return gun == 1 and L('dün', 'yesterday') or (gun .. L(' gün önce', ' days ago'))
end

local function kisa_yol(yol)
  if not yol then return '' end
  local ev = wezterm.home_dir
  if yol:sub(1, #ev) == ev then yol = '~' .. yol:sub(#ev + 1) end
  return (yol:gsub('[/\\]+$', ''))
end

local function ac(window, k)
  local sekme, pane = window:mux_window():spawn_tab { cwd = k.cwd }
  if k.sekme_basligi then sekme:set_title(k.sekme_basligi) end
  degiskenleri_koy(pane, k)
  if k.claude then
    wezterm.time.call_after(1, function() pane:send_text(devam_metni(k.claude) .. '\r') end)
  end
end

-- ⌘⇧T: en son kapatılanı geri aç.
function M.geri_al(window, _)
  local liste = gecmis_oku()
  local k = table.remove(liste)
  if not k then
    window:toast_notification('Terminal Pro', L('Geri açılacak sekme yok', 'No tab to reopen'), nil, 2000)
    return
  end
  gecmis_yaz(liste)
  ac(window, k)
end

-- ⌘Y: kapatılan sekmelerin listesi, en yenisi üstte.
function M.gecmis(window, pane)
  local liste = gecmis_oku()
  if #liste == 0 then
    window:toast_notification('Terminal Pro', L('Henüz kapatılan sekme yok', 'No closed tabs yet'), nil, 2500)
    return
  end
  local gorunum = require 'ayarlar.gorunum'
  local soluk = gorunum.durum_rengi or '#808080'
  local secenekler = {}
  for i = #liste, 1, -1 do
    local k = liste[i]
    local ikon = (k.sekme_ikon and k.sekme_ikon ~= '') and (k.sekme_ikon .. '  ') or ''
    local ek = { once(k.zaman), kisa_yol(k.cwd) }
    if k.claude then table.insert(ek, 1, L('󰚩 Claude konuşması', '󰚩 Claude conversation')) end
    table.insert(secenekler, {
      id = tostring(i),
      label = wezterm.format {
        { Text = ikon .. sekme_adi(k) .. '   ' },
        { Foreground = { Color = soluk } },
        { Text = table.concat(ek, '  ·  ') },
      },
    })
  end
  table.insert(secenekler, { id = 'temizle', label = wezterm.format {
    { Foreground = { Color = soluk } }, { Text = L('✕  Geçmişi temizle', '✕  Clear history') } } })
  window:perform_action(wezterm.action.InputSelector {
    title = L('Kapatılan sekmeler', 'Closed tabs'),
    description = L('Seç, kaldığın yerden açılsın. Yazarak ara · Esc kapat', 'Pick one to continue where you left off. Type to search · Esc to close'),
    fuzzy_description = L('Ara: ', 'Search: '),
    choices = secenekler,
    fuzzy = false,
    action = wezterm.action_callback(function(w, _, id)
      if not id then return end
      if id == 'temizle' then
        gecmis_yaz({})
        return
      end
      local guncel = gecmis_oku()
      local i = tonumber(id)
      local k = guncel[i]
      if not k then return end
      table.remove(guncel, i)
      gecmis_yaz(guncel)
      ac(w, k)
    end),
  }, pane)
end

-- ── Açılış: son oturumu geri getir ───────────────────────────────────────────────────────
local function geri_getir()
  local metin = dosya_oku(KAYIT)
  local ok, kayit = pcall(json_coz, metin or '')
  if not (ok and kayit and kayit.pencereler and #kayit.pencereler > 0) then return false end
  for _, p in ipairs(kayit.pencereler) do
    local pencere
    local acilacak
    for i, s in ipairs(p.sekmeler or {}) do
      local sekme, pane
      if i == 1 then
        sekme, pane, pencere = mux.spawn_window { cwd = s.cwd }
      else
        sekme, pane = pencere:spawn_tab { cwd = s.cwd }
      end
      if i == (p.aktif or 1) then acilacak = sekme end
      if s.sekme_basligi then sekme:set_title(s.sekme_basligi) end
      degiskenleri_koy(pane, s)
      if s.sekme_son then
        local son = g_oku('son_kullanim')
        son[tostring(sekme:tab_id())] = s.sekme_son
        g_yaz('son_kullanim', son)
      end
      if s.claude then
        -- Claude hemen başlamaz: komut istem satırında hazır, Enter'a basınca açılır.
        wezterm.time.call_after(2, function() pane:send_text(devam_metni(s.claude)) end)
      end
    end
    if acilacak then acilacak:activate() end
  end
  return true
end

function M.uygula(config)
  wezterm.on('gui-startup', function(cmd)
    local bos = not cmd or (not cmd.args and not cmd.cwd)
    if not (M.geri_yukle and bos and geri_getir()) then
      mux.spawn_window(cmd or {})
    end
    wezterm.GLOBAL.kayit_acik = true
  end)

  -- Durum her 2 sn; Claude taraması 15 sn; park 5 dk; diske yazma yalnız değişince.
  wezterm.on('update-status', function()
    if not wezterm.GLOBAL.kayit_acik then return end
    local simdi = os.time()
    local z = g_oku('oturum_zaman')
    if simdi - (z.durum or 0) < 2 then return end
    local tara = simdi - (z.claude or 0) >= 15
    local pencereler = durum_al(tara)
    kapananlari_bul(pencereler)
    local metin = json_yaz { pencereler = pencereler }
    if metin ~= wezterm.GLOBAL.son_kayit then
      dosya_yaz(KAYIT, metin)
      wezterm.GLOBAL.son_kayit = metin
    end
    if simdi - (z.park or simdi) >= 300 then
      park_tara()
      z.park = simdi
    end
    z.park = z.park or simdi
    z.durum = simdi
    if tara then z.claude = simdi end
    g_yaz('oturum_zaman', z)
  end)
end

return M
