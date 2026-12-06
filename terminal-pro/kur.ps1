# WezTerm + hazır ayarlar — Windows kurulumu.
# Çalıştır (PowerShell):  powershell -ExecutionPolicy Bypass -File .\kur.ps1
# Var olan ayarların silinmez; önce yedeklenir.
$ErrorActionPreference = 'Stop'

$Klasor = Join-Path $PSScriptRoot 'config'
$Hedef = Join-Path $env:USERPROFILE '.config\wezterm'

if (-not (Get-Command wezterm -ErrorAction SilentlyContinue) -and
    -not (Test-Path "$env:ProgramFiles\WezTerm\wezterm-gui.exe")) {
  Write-Host '→ WezTerm kuruluyor…'
  winget install --id wez.wezterm -e --accept-source-agreements --accept-package-agreements
} else {
  Write-Host '✓ WezTerm zaten kurulu'
}

New-Item -ItemType Directory -Force -Path (Join-Path $env:USERPROFILE '.config') | Out-Null
if (Test-Path $Hedef) {
  $Yedek = "$Hedef.yedek-$(Get-Date -Format yyyyMMdd-HHmmss)"
  Move-Item $Hedef $Yedek
  Write-Host "✓ Eski ayarların yedeklendi: $Yedek"
}
$Eski = Join-Path $env:USERPROFILE '.wezterm.lua'
if (Test-Path $Eski) {
  Move-Item $Eski "$Eski.yedek-$(Get-Date -Format yyyyMMdd-HHmmss)"
  Write-Host '✓ Eski .wezterm.lua yedeklendi'
}

# Windows'ta bağlantı (symlink) yönetici ister; klasörü kopyalıyoruz.
Copy-Item -Recurse $Klasor $Hedef
$Kisisel = Join-Path $Hedef 'kisisel.lua'
if (-not (Test-Path $Kisisel)) {
  Copy-Item (Join-Path $Hedef 'kisisel.ornek.lua') $Kisisel
}
Write-Host "✓ Ayarlar kopyalandı: $Hedef"
Write-Host ''
Write-Host 'Bitti. WezTerm''i aç; Ctrl+Shift+/ ile tüm kısayolları görebilirsin.'
