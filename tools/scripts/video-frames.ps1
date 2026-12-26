<#
.SYNOPSIS
    Save still frames from an MP4 as PNG, using only Windows' built-in media stack (no FFmpeg).
    Used to check M2 recordings.

.EXAMPLE
    .\tools\scripts\video-frames.ps1 -Video .\m2-test_pattern.mp4 -Seconds 1,7,14
#>
param(
    [Parameter(Mandatory)] [string]$Video,
    [double[]]$Seconds = @(1, 5, 10),
    [string]$OutDir = (Split-Path -Parent (Resolve-Path $Video)),
    [int]$Width = 960,
    [int]$Height = 540
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$null = [Windows.Media.Editing.MediaComposition, Windows.Media.Editing, ContentType = WindowsRuntime]
$null = [Windows.Media.Editing.MediaClip, Windows.Media.Editing, ContentType = WindowsRuntime]
$null = [Windows.Storage.Streams.DataReader, Windows.Storage.Streams, ContentType = WindowsRuntime]

$asTaskGeneric = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
} | Select-Object -First 1

function Await($operation, [type]$resultType) {
    $task = $asTaskGeneric.MakeGenericMethod($resultType).Invoke($null, @($operation))
    $task.Wait() | Out-Null
    $task.Result
}

$path = (Resolve-Path $Video).Path
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($path)) ([Windows.Storage.StorageFile])
$clip = Await ([Windows.Media.Editing.MediaClip]::CreateFromFileAsync($file)) ([Windows.Media.Editing.MediaClip])
$composition = [Windows.Media.Editing.MediaComposition]::new()
# PowerShell 5.1 cannot call Add() on the projected WinRT vector directly; go through the interface.
[System.Collections.Generic.ICollection[Windows.Media.Editing.MediaClip]].GetMethod('Add').Invoke($composition.Clips, @($clip)) | Out-Null
"Duration: {0:N2} s" -f $clip.OriginalDuration.TotalSeconds

$base = [IO.Path]::GetFileNameWithoutExtension($path)
foreach ($s in $Seconds) {
    $stream = Await ($composition.GetThumbnailAsync([TimeSpan]::FromSeconds($s), $Width, $Height,
        [Windows.Media.Editing.VideoFramePrecision]::NearestFrame)) ([Windows.Graphics.Imaging.ImageStream])
    $size = [uint32]$stream.Size
    $reader = [Windows.Storage.Streams.DataReader]::new($stream.GetInputStreamAt(0))
    $null = Await ($reader.LoadAsync($size)) ([uint32])
    $bytes = New-Object byte[] $size
    $reader.ReadBytes($bytes)
    $out = Join-Path $OutDir ("{0}-{1}s.jpg" -f $base, $s)
    [IO.File]::WriteAllBytes($out, $bytes)
    "Saved $out"
}
