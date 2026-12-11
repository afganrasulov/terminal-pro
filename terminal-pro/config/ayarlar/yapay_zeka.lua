-- Dil Türkçe seçiliyken kullandığın yapay zekâ araçları her zaman Türkçe cevap
-- versin; İngilizce seçilince bu ayar geri alınır. Yalnız bilgisayarda kurulu
-- olan araçlara dokunulur, dosyaların geri kalanı olduğu gibi kalır:
--   • Claude Code: ~/.claude/settings.json içindeki "language" ayarı
--   • Codex:       ~/.codex/AGENTS.md içinde işaretli kısa bir bölüm
--   • Gemini CLI:  ~/.gemini/GEMINI.md içinde işaretli kısa bir bölüm

local wezterm = require 'wezterm'
local platform = require 'ayarlar.platform'

local M = {}

local AYRAC = platform.windows and '\\' or '/'
local BASLA = '<!-- terminal-pro:dil -->'
local BITIR = '<!-- /terminal-pro:dil -->'
local TALIMAT = 'Her zaman Türkçe cevap ver; soru hangi dilde sorulursa sorulsun. '
  .. 'Always reply in Turkish, whatever language the question is in.'

local function yol(...) return table.concat({ wezterm.home_dir, ... }, AYRAC) end

local function oku(dosya)
  local f = io.open(dosya, 'r')
  if not f then return nil end
  local metin = f:read('*a')
  f:close()
  return metin
end

local function yaz(dosya, metin)
  local f = io.open(dosya, 'w')
  if not f then return false end
  f:write(metin)
  f:close()
  return true
end

local function klasor_var(klasor)
  local ok, liste = pcall(wezterm.glob, klasor)
  return ok and liste ~= nil and #liste > 0
end

-- Claude Code: "language" anahtarını yazı olarak değiştirir; dosyanın
-- biçimi ve diğer ayarları bozulmaz.
local function claude(turkce)
  if not klasor_var(yol('.claude')) then return end
  local dosya = yol('.claude', 'settings.json')
  local metin = oku(dosya)
  local istenen = turkce and 'turkish' or 'english'
  if not metin or metin:match('^%s*$') then
    if turkce then yaz(dosya, '{\n  "language": "' .. istenen .. '"\n}\n') end
    return
  end
  local simdiki = metin:match('"language"%s*:%s*"([^"]*)"')
  if simdiki then
    if simdiki:lower() ~= istenen then
      local yeni = metin:gsub('("language"%s*:%s*)"[^"]*"', '%1"' .. istenen .. '"', 1)
      yaz(dosya, yeni)
    end
  elseif turkce then
    local yeni, n = metin:gsub('^(%s*{)', '%1\n  "language": "' .. istenen .. '",', 1)
    if n == 1 then yaz(dosya, yeni) end
  end
end

-- Codex ve Gemini: genel talimat dosyasına işaretli bölüm ekler ya da siler.
local function talimat(klasor, ad, turkce)
  if not klasor_var(yol(klasor)) then return end
  local dosya = yol(klasor, ad)
  local metin = oku(dosya) or ''
  local bolum = BASLA .. '\n' .. TALIMAT .. '\n' .. BITIR
  local var = metin:find(BASLA, 1, true)
  if turkce and not var then
    local ayir = (metin == '' or metin:sub(-1) == '\n') and '' or '\n'
    yaz(dosya, metin .. ayir .. (metin == '' and '' or '\n') .. bolum .. '\n')
  elseif not turkce and var then
    local bas = metin:find(BASLA, 1, true)
    local _, son = metin:find(BITIR, 1, true)
    if bas and son then
      local yeni = (metin:sub(1, bas - 1) .. metin:sub(son + 1)):gsub('\n\n+$', '\n')
      yaz(dosya, yeni)
    end
  end
end

-- `dil` 'tr' ya da 'en'. Her açılışta çağrılır; zaten doğruysa hiçbir şey yazmaz.
function M.uygula(dil)
  local turkce = dil ~= 'en'
  pcall(claude, turkce)
  pcall(talimat, '.codex', 'AGENTS.md', turkce)
  pcall(talimat, '.gemini', 'GEMINI.md', turkce)
end

return M
