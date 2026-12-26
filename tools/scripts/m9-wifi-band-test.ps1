<# Temporary, explicitly authorized same-band test; always restores the original preference. #>
#Requires -RunAsAdministrator
param([Parameter(Mandatory=$true)][ValidatePattern('^\d{1,3}(\.\d{1,3}){3}$')][string]$PhoneIp)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$log = Join-Path $root ('logs\m9\wifi-band-test-' + (Get-Date -Format yyyyMMdd-HHmmss) + '.json')
$keyword = 'RoamingPreferredBandType'
$adapter = 'Wi-Fi'
$setting = Get-NetAdapterAdvancedProperty -Name $adapter -RegistryKeyword $keyword
$initialWlan = netsh wlan show interfaces
$ssidMatch = $initialWlan | Select-String '^\s*SSID\s*:\s*(.+)$' | Select-Object -First 1
if (-not $ssidMatch) { throw 'Initial SSID unavailable; no change made.' }
$originalSsid = $ssidMatch.Matches[0].Groups[1].Value.Trim()
$original = [string]$setting.RegistryValue[0]
if ($original -ne '2') { throw 'Initial value differs from approved 5GHz preference; no change made.' }
if ('1' -notin $setting.ValidRegistryValues) { throw 'Driver has no expected 2.4GHz preference; no change made.' }
function Test-PhonePort {
    $socket = [Net.Sockets.TcpClient]::new()
    try {
        $pending = $socket.ConnectAsync($PhoneIp, 47800)
        if (-not $pending.Wait(2000)) { return $false }
        return $socket.Connected
    } catch { return $false } finally { $socket.Dispose() }
}
function Read-Band {
    return ((netsh wlan show interfaces | Select-String 'Band\s*:|Channel\s*:|State\s*:') -join "`n")
}
$report = [ordered]@{ started=(Get-Date -Format o); finished=$null; originalPreference=$original; originalSsid=$originalSsid; beforeBand=(Read-Band); beforeReachable=(Test-PhonePort); testBand=''; sameBandReachable=$false; restored=$false; restoredBand=''; error=$null }
try {
    Set-NetAdapterAdvancedProperty -Name $adapter -RegistryKeyword $keyword -RegistryValue '1' -NoRestart
    Restart-NetAdapter -Name $adapter -Confirm:$false
    Start-Sleep -Seconds 3
    netsh wlan connect name="$originalSsid" ssid="$originalSsid" interface="$adapter" | Out-Null
    for ($attempt=0; $attempt -lt 10; $attempt++) {
        Start-Sleep -Seconds 2
        $report.testBand = Read-Band
        if (Test-PhonePort) { $report.sameBandReachable=$true; break }
    }
} catch {
    $report.error = $_.Exception.Message
} finally {
    try {
        Set-NetAdapterAdvancedProperty -Name $adapter -RegistryKeyword $keyword -RegistryValue $original -NoRestart
        Restart-NetAdapter -Name $adapter -Confirm:$false
        $restored = Get-NetAdapterAdvancedProperty -Name $adapter -RegistryKeyword $keyword
        $report.restored = ([string]$restored.RegistryValue[0] -eq $original)
        Start-Sleep -Seconds 3
        netsh wlan connect name="$originalSsid" ssid="$originalSsid" interface="$adapter" | Out-Null
        Start-Sleep -Seconds 3
        $report.restoredBand = Read-Band
    } catch { $report.error = 'RESTORE FAILED: ' + $_.Exception.Message }
    $report.finished = Get-Date -Format o
    [IO.File]::WriteAllText($log, ($report | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
}
if (-not $report.restored) { throw "Preference restoration not confirmed. Inspect $log" }
