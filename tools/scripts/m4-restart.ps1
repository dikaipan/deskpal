<#
.SYNOPSIS
    M4 test helper: (re)starts the Deskpal Link server on the phone over USB and the Windows client.

.EXAMPLE
    .\tools\scripts\m4-restart.ps1 [-Launch com.laksa.deskpal/.debug.InputTestActivity]
#>
param(
    [string]$Launch = "",   # empty = desktop only; e.g. com.laksa.deskpal/.debug.InputTestActivity
    [switch]$Install,
    [switch]$Fullscreen,  # start the client fullscreen (toggle any time: Right Ctrl + F)
    [int]$Fps = 0         # 0 = automatic (monitor refresh rate, capped by the phone)
)
$ErrorActionPreference = "Continue"
$Root = Split-Path (Split-Path $PSScriptRoot)
$LogDir = Join-Path $Root "logs\m4"
New-Item -ItemType Directory -Force $LogDir | Out-Null

Stop-Process -Name deskpal-client -ErrorAction SilentlyContinue
if ($Install) { adb install -r (Join-Path $Root "android-host\app\build\outputs\apk\debug\app-debug.apk") }
adb forward tcp:47800 tcp:47800 | Out-Null
adb forward tcp:47801 tcp:47801 | Out-Null
adb forward tcp:47802 tcp:47802 | Out-Null
adb shell input keyevent KEYCODE_WAKEUP
adb shell am start -S -n com.laksa.deskpal/.ui.MainActivity --ez link_insecure_dev true | Out-Null
Start-Sleep 5
Start-Process -FilePath (Join-Path $Root "windows-client\build\RelWithDebInfo\deskpal-client.exe") `
    -ArgumentList (@("--insecure-dev", "--host", "127.0.0.1") + $(if ($Fullscreen) { @("--fullscreen") } else { @() }) + $(if ($Fps -gt 0) { @("--fps", "$Fps") } else { @() }) + $(if ($Launch) { @("--launch", $Launch) } else { @() })) `
    -RedirectStandardOutput (Join-Path $LogDir "client.log") -WorkingDirectory $LogDir | Out-Null
Start-Sleep 5
Get-Content (Join-Path $LogDir "client.log") | Select-Object -First 5
