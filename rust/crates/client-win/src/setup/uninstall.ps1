$ErrorActionPreference = 'Stop'
$product = '@PRODUCT@'
$expected = Join-Path (Join-Path $env:LOCALAPPDATA 'Programs') $product
if ([IO.Path]::GetFullPath($PSScriptRoot) -ne [IO.Path]::GetFullPath($expected)) { throw 'Unexpected install location' }
Add-Type -AssemblyName System.Windows.Forms
if ([Windows.Forms.MessageBox]::Show('Hapus aplikasi? Data pairing tetap disimpan.', $product, 'YesNo') -ne 'Yes') { exit }
try {
    # Explicit files only. A running client causes an error; no forced process termination.
    Remove-Item -LiteralPath (Join-Path $PSScriptRoot 'deskpal-client.exe') -Force -ErrorAction Stop
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) ($product + '.lnk')
    if (Test-Path -LiteralPath $menu) { Remove-Item -LiteralPath $menu -Force }
    Remove-Item -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Laksa.Deskpal' -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath (Join-Path $PSScriptRoot 'NOTICE.txt') -ErrorAction SilentlyContinue
    # Berkas paket relay; server yang sudah dipasang (di ProgramData) tetap berjalan.
    foreach ($file in 'deskpal-relay.exe', 'menu-relay.ps1', 'pasang.ps1', 'tambah-pengguna.ps1', 'cabut-pengguna.ps1', 'hapus.ps1') {
        Remove-Item -LiteralPath (Join-Path $PSScriptRoot $file) -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $PSCommandPath -Force
    # Non-recursive: never delete user-added files or the separate identity/trust folder.
    if (@(Get-ChildItem -LiteralPath $PSScriptRoot -Force).Count -eq 0) { Remove-Item -LiteralPath $PSScriptRoot }
} catch { [Windows.Forms.MessageBox]::Show(('Tutup client lalu coba lagi. ' + $_.Exception.Message), $product); exit 1 }
