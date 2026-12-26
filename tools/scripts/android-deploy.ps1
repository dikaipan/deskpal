<#
.SYNOPSIS
    Build the Android host (debug), install it on the connected phone, and start it.

.EXAMPLE
    .\tools\scripts\android-deploy.ps1
    .\tools\scripts\android-deploy.ps1 -Serial SERIAL_HP -Logcat
#>
param(
    [string]$Serial,
    [switch]$NoBuild,
    # Stream this app's logs (app + privileged process) after starting. Ctrl+C to stop.
    [switch]$Logcat
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$HostDir  = Join-Path $RepoRoot "android-host"
$Apk      = Join-Path $HostDir "app\build\outputs\apk\debug\app-debug.apk"
$Package  = "com.laksa.deskpal"

$adbArgs = @()
if ($Serial) { $adbArgs += @("-s", $Serial) }

if (-not $NoBuild) {
    Push-Location $HostDir
    try {
        & .\gradlew.bat assembleDebug --console=plain
        if ($LASTEXITCODE -ne 0) { throw "Gradle build failed" }
    } finally {
        Pop-Location
    }
}

& adb @adbArgs install -r $Apk
if ($LASTEXITCODE -ne 0) { throw "adb install failed" }
& adb @adbArgs shell am start -n "$Package/.ui.MainActivity" | Out-Null
"Started $Package"

if ($Logcat) {
    & adb @adbArgs logcat -c
    & adb @adbArgs logcat -v time -s DeskpalPrivileged DeskpalPrivConn DeskpalHost DeskpalDisplay DeskpalTask DeskpalWakeLock DeskpalEncoder DeskpalRecorder DeskpalCapture DeskpalTestPattern AndroidRuntime
}
