<#
.SYNOPSIS
Collect battery and thermal readings for an authorized development device without changing settings.
.EXAMPLE
.\tools\scripts\m9-collect-health.ps1 -Serial SERIAL_HP -DurationSeconds 120 -Label audio-on
#>
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [ValidateRange(1, 7200)][int]$DurationSeconds = 120,
    [ValidateRange(1, 60)][int]$IntervalSeconds = 10,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Label = 'session'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$directory = Join-Path $root 'logs\m9'
New-Item -ItemType Directory -Force -Path $directory | Out-Null
$output = Join-Path $directory ("health-{0}-{1}.csv" -f $Label, (Get-Date -Format 'yyyyMMdd-HHmmss'))
$state = & adb -s $Serial get-state 2>&1
if ($LASTEXITCODE -ne 0 -or ($state -join '').Trim() -ne 'device') { throw "Device not ready: $state" }
$timer = [System.Diagnostics.Stopwatch]::StartNew()
while ($timer.Elapsed.TotalSeconds -le $DurationSeconds) {
    $battery = (& adb -s $Serial shell dumpsys battery 2>&1) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Battery reading failed: $battery" }
    $level = if ($battery -match '(?m)^\s*level:\s*(\d+)') { [int]$Matches[1] } else { $null }
    $temperature = if ($battery -match '(?m)^\s*temperature:\s*(-?\d+)') { [double]$Matches[1] / 10 } else { $null }
    $thermal = (& adb -s $Serial shell dumpsys thermalservice 2>&1) -join "`n"
    $status = if ($LASTEXITCODE -eq 0 -and $thermal -match '(?im)Thermal Status:\s*(\d+)') { [int]$Matches[1] } else { $null }
    [pscustomobject]@{
        elapsed_s = [math]::Round($timer.Elapsed.TotalSeconds, 2)
        timestamp = (Get-Date -Format o)
        battery_percent = $level
        battery_temperature_c = $temperature
        thermal_status = $status
        scenario = $Label
    } | Export-Csv -LiteralPath $output -NoTypeInformation -Append -Encoding UTF8
    if ($timer.Elapsed.TotalSeconds -ge $DurationSeconds) { break }
    Start-Sleep -Seconds ([math]::Min($IntervalSeconds, [math]::Max(1, [math]::Ceiling($DurationSeconds - $timer.Elapsed.TotalSeconds))))
}
"Saved: $output"
