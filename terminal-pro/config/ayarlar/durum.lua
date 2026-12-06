-- Sağ üst durum alanı: çalışma alanı · boş bellek · pil · saat.
-- Gereksiz yük olmasın diye bellek 15 saniyede bir ölçülür.

local wezterm = require 'wezterm'
local platform = require 'ayarlar.platform'
local gorunum = require 'ayarlar.gorunum'

local M = {}

local OLCUM_ARALIGI = 15

-- Mac: `memory_pressure` sistemin söylediği boş bellek yüzdesi (önbellek dahil, gerçekçi).
local function mac_bellek()
  local ok, cikti = wezterm.run_child_process { '/usr/bin/memory_pressure', '-Q' }
  return ok and tonumber(cikti:match('(%d+)%%')) or nil
end

-- Windows: PowerShell arka planda ölçer ve dosyaya yazar; ekran hiç beklemez.
-- Bu tur bir önceki ölçümü okur.
local WIN_DOSYA = (os.getenv('TEMP') or wezterm.home_dir) .. '\\wezterm-bellek.txt'
local function windows_bellek()
  local f = io.open(WIN_DOSYA, 'r')
  local yuzde = f and tonumber((f:read('*a') or ''):match('(%d+)')) or nil
  if f then f:close() end
  wezterm.background_child_process {
    'powershell.exe', '-NoProfile', '-NonInteractive', '-WindowStyle', 'Hidden', '-Command',
    '$o = Get-CimInstance Win32_OperatingSystem; '
      .. '[int](100 * $o.FreePhysicalMemory / $o.TotalVisibleMemorySize) | '
      .. "Out-File -Encoding ascii '" .. WIN_DOSYA .. "'",
  }
  return yuzde
end

local function bos_bellek()
  if not (platform.mac or platform.windows) then return nil end
  local simdi = os.time()
  local onbellek = wezterm.GLOBAL.bellek
  local aralik = platform.windows and 30 or OLCUM_ARALIGI
  if onbellek and simdi - onbellek.zaman < aralik then
    return onbellek.yuzde
  end
  local yuzde = platform.mac and mac_bellek() or windows_bellek()
  -- Windows'ta ilk tur henüz ölçüm yok: eski değeri koru.
  if yuzde == nil and onbellek then yuzde = onbellek.yuzde end
  wezterm.GLOBAL.bellek = { zaman = simdi, yuzde = yuzde }
  return yuzde
end

local function pil()
  for _, b in ipairs(wezterm.battery_info()) do
    local yuzde = math.floor(b.state_of_charge * 100 + 0.5)
    local simge = b.state == 'Charging' and '󰂄' or '󰁹'
    return simge .. ' %' .. yuzde
  end
  return nil
end

function M.uygula(config)
  config.status_update_interval = 2000

  wezterm.on('update-status', function(window)
    local parcalar = {}
    local alan = window:active_workspace()
    if alan ~= 'default' then table.insert(parcalar, '󰕰 ' .. alan) end

    local bellek = bos_bellek()
    if bellek then
      -- Az bellek kalınca dikkat çeker.
      local renk = bellek < 15 and '#f38ba8' or (bellek < 30 and '#fab387' or nil)
      local metin = '󰍛 boş %' .. bellek
      if renk then
        table.insert(parcalar, wezterm.format { { Foreground = { Color = renk } }, { Text = metin } })
      else
        table.insert(parcalar, metin)
      end
    end

    local p = pil()
    if p then table.insert(parcalar, p) end
    table.insert(parcalar, wezterm.strftime '%H:%M')

    -- Soluk yazı, aralarda ince nokta: bilgi var ama göze batmıyor.
    local ayrac = wezterm.format { { Foreground = { Color = gorunum.durum_rengi or '#6c7086' } }, { Text = '  ·  ' } }
    local metinler = {}
    for _, parca in ipairs(parcalar) do
      -- Renkli parça (az bellek) zaten biçimli; diğerleri soluk.
      if parca:find('\27') then
        table.insert(metinler, parca)
      else
        table.insert(metinler, wezterm.format { { Foreground = { Color = gorunum.durum_rengi or '#6c7086' } }, { Text = parca } })
      end
    end
    -- Sağ uçta ayarlar dişlisine yer bırak (yalnız bu paketin sürümünde var).
    -- Dişli ve − + simgeleri de durumun bir parçası gibi: aynı ayraçla başlar.
    local son = require('ayarlar.sekmeler').yan_panel_var and (ayrac .. string.rep(' ', 7)) or '   '
    window:set_right_status(table.concat(metinler, ayrac) .. son)
  end)
end

return M
