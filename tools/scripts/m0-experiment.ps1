<#
.SYNOPSIS
    M0 experiment helper: device info, freeform toggle, and scrcpy virtual-display runs.

.DESCRIPTION
    Experiment only (PLAN.md M0). scrcpy lives OUTSIDE the product repo in D:elana-ref;
    no scrcpy code is part of Deskpal (ADR-002). Uses ADB from the laptop, which is NOT allowed
    in the product. See docs/m0-experiment-guide.md for the full procedure.

    Actions:
      info      Print model, brand, Android version, and current freeform settings.
      freeform  Save current values to logs\m0\, then enable freeform settings.
      restore   Restore values saved by 'freeform'.
      run       Start scrcpy on a new 1920x1080 virtual display, logging to logs\m0\.

.EXAMPLE
    .\tools\scripts\m0-experiment.ps1 -Action info
    .\tools\scripts\m0-experiment.ps1 -Action freeform
    .\tools\scripts\m0-experiment.ps1 -Action run -App com.android.chrome
    .\tools\scripts\m0-experiment.ps1 -Action run -App com.android.chrome -ExtraArgs "--no-vd-system-decorations"
#>
param(
    [Parameter(Mandatory)][ValidateSet("info","freeform","restore","run")][string]$Action,
    [string]$Serial,
    [string]$App = "com.android.settings",
    # Desktop-like density. Without "/dpi" scrcpy copies the phone's density (e.g. 348 on a Fold5),
    # which makes a 1080p virtual display look like a giant phone.
    [string]$Size = "1920x1080/160",
    [string]$ExtraArgs = "",
    [string]$Scrcpy
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
$LogDir   = Join-Path $RepoRoot "logs\m0"
New-Item -ItemType Directory -Force $LogDir | Out-Null

if (-not $Scrcpy) {
    $built = Join-Path (Split-Path $RepoRoot -Parent) "lelana-ref\scrcpy-v4.1\dist\win64\scrcpy.exe"
    $Scrcpy = if (Test-Path $built) { $built } else { "scrcpy.exe" }
}
$cmd = Get-Command $Scrcpy -ErrorAction SilentlyContinue
if ($cmd) { $Scrcpy = $cmd.Source }

# Use the adb bundled next to scrcpy when present, to avoid adb server version clashes.
$adb = "adb.exe"
if ($cmd) {
    $bundled = Join-Path (Split-Path $Scrcpy -Parent) "adb.exe"
    if (Test-Path $bundled) { $adb = $bundled }
}

$adbArgs = @()
if ($Serial) { $adbArgs += @("-s", $Serial) }

function Adb([string[]]$a) {
    $out = & $adb @adbArgs @a
    if ($LASTEXITCODE -ne 0) { throw "adb $($a -join ' ') failed" }
    return $out
}
function Prop([string]$name) { (Adb @("shell","getprop",$name) | Out-String).Trim() }
function GetGlobal([string]$key) { (Adb @("shell","settings","get","global",$key) | Out-String).Trim() }

$FreeformKeys = @("enable_freeform_support","force_resizable_activities","force_desktop_mode_on_external_displays")

$model  = Prop "ro.product.model"
$brand  = Prop "ro.product.brand"
$tag    = ("$brand-$model" -replace '[^A-Za-z0-9_-]','_')
$stateFile = Join-Path $LogDir "freeform-backup-$tag.txt"

switch ($Action) {
    "info" {
        "Brand/Model : $brand / $model"
        "Android     : $(Prop 'ro.build.version.release') (API $(Prop 'ro.build.version.sdk'))"
        "Build       : $(Prop 'ro.build.display.id')"
        "ROM (MIUI/HyperOS/ColorOS/OneUI hints): $(Prop 'ro.miui.ui.version.name') $(Prop 'ro.build.version.oplusrom') $(Prop 'ro.build.version.oneui')"
        foreach ($k in $FreeformKeys) { "{0,-42}= {1}" -f $k, (GetGlobal $k) }
    }
    "freeform" {
        if (-not (Test-Path $stateFile)) {
            $FreeformKeys | ForEach-Object { "$_=$(GetGlobal $_)" } | Set-Content -Encoding utf8 $stateFile
            "Saved original values to $stateFile"
        }
        foreach ($k in $FreeformKeys) { Adb @("shell","settings","put","global",$k,"1") | Out-Null }
        foreach ($k in $FreeformKeys) { "{0,-42}= {1}" -f $k, (GetGlobal $k) }
        "Some ROMs only apply this after a reboot. If windows do not appear as freeform, reboot and rerun 'run'."
    }
    "restore" {
        if (-not (Test-Path $stateFile)) { throw "No backup found at $stateFile" }
        foreach ($line in Get-Content $stateFile) {
            $k, $v = $line -split '=', 2
            if ($v -eq "null" -or $v -eq "") { Adb @("shell","settings","delete","global",$k) | Out-Null }
            else { Adb @("shell","settings","put","global",$k,$v) | Out-Null }
            "$k restored to $v"
        }
    }
    "run" {
        $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
        $log = Join-Path $LogDir "$stamp-$tag.log"
        $scArgs = @("--new-display=$Size", "--start-app=$App", "--print-fps", "--display-ime-policy=local")
        if ($Serial) { $scArgs += "--serial=$Serial" }
        if ($ExtraArgs) { $scArgs += ($ExtraArgs -split ' ' | Where-Object { $_ }) }
        "Logging to $log"
        "$Scrcpy $($scArgs -join ' ')" | Set-Content -Encoding utf8 $log
        # scrcpy logs to stderr; in PowerShell 5.1 that becomes ErrorRecords, so don't stop on them.
        $ErrorActionPreference = "Continue"
        # Tee-Object -Append writes UTF-16 in PS 5.1; write UTF-8 lines explicitly instead.
        & $Scrcpy @scArgs 2>&1 | ForEach-Object {
            $line = "$_"
            $line
            Add-Content -Encoding utf8 -Path $log -Value $line
        }
    }
}
