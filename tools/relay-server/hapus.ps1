# Mematikan dan melepas relay (jalankan sebagai Administrator). Data dan kode tidak dihapus.
param([string]$Folder)
$ErrorActionPreference = "Stop"
# Di Windows PowerShell 5.1 $PSScriptRoot belum terisi di nilai bawaan parameter.
if (-not $Folder) { $Folder = $PSScriptRoot }
$task = "Deskpal Relay"
Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
Unregister-ScheduledTask -TaskName $task -Confirm:$false
Get-Process deskpal-relay -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq "$Folder\deskpal-relay.exe" } | Stop-Process -Force
Get-NetFirewallRule -DisplayName $task -ErrorAction SilentlyContinue | Remove-NetFirewallRule
Write-Host "Relay dilepas. Folder $Folder dibiarkan; hapus sendiri bila tidak dipakai lagi."
