# Jendela "Server internet" (relay) yang dibuka dari Deskpal desktop. Memakai skrip di folder ini.
# -Uji: hanya menyiapkan berkas di -Folder, tanpa mengubah Windows (untuk pengujian).
param([string]$Folder = "$env:ProgramData\DeskpalRelay", [switch]$En, [switch]$Uji)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
function T($id, $english) { if ($En) { $english } else { $id } }
function Say($text) { [void][Windows.Forms.MessageBox]::Show([string]$text, "Deskpal Relay") }

$form = New-Object Windows.Forms.Form -Property @{
    Text = T "Deskpal - Server internet" "Deskpal - Internet server"; ClientSize = "460,430"
    FormBorderStyle = "FixedDialog"; MaximizeBox = $false; StartPosition = "CenterScreen"
    Font = New-Object Drawing.Font("Segoe UI", 9.5); AutoScaleMode = "Dpi"
}
function Add-Item($type, $text, $x, $y, $w, $h) {
    $c = New-Object "Windows.Forms.$type" -Property @{ Text = $text; Location = "$x,$y"; Size = "$w,$h" }
    $form.Controls.Add($c)
    $c
}
$null = Add-Item Label (T "Jadikan PC ini perantara, supaya HP bisa dipakai dari jaringan lain. PC harus terus menyala." "Make this PC the go-between so phones work from other networks. It must stay on.") 16 12 428 40
$null = Add-Item Label (T "Alamat PC ini dari internet (IP publik atau nama DDNS)" "This PC's internet address (public IP or DDNS name)") 16 58 428 20
$address = Add-Item TextBox "" 16 80 320 26
$port = Add-Item NumericUpDown "" 348 80 96 26
$port.Maximum = 65535; $port.Minimum = 1; $port.Value = 47900
$install = Add-Item Button (T "Pasang / perbarui server" "Install / update server") 16 114 428 34
$state = Add-Item Label "" 16 154 428 20
$null = Add-Item Label (T "Pengguna (satu undangan per HP)" "Users (one invitation per phone)") 16 188 428 20
$users = Add-Item ListBox "" 16 210 428 100
$name = Add-Item TextBox "" 16 318 236 26
$add = Add-Item Button (T "Tambah pengguna" "Add user") 260 316 184 30
$revoke = Add-Item Button (T "Cabut yang dipilih" "Revoke selected") 16 352 200 30
$remove = Add-Item Button (T "Lepas server" "Remove server") 260 390 184 30

function Update-View {
    $installed = Test-Path "$Folder\alamat.txt"
    if ($installed -and -not $address.Text) {
        $saved = (Get-Content "$Folder\alamat.txt" -Raw).Trim()
        $at = $saved.LastIndexOf(':')
        $address.Text = $saved.Substring(0, $at); $port.Value = [int]$saved.Substring($at + 1)
    }
    $state.Text = if ($installed) { T "Server sudah disiapkan di PC ini." "The server is set up on this PC." }
                  else { T "Server belum dipasang." "The server is not installed." }
    $users.Items.Clear()
    if (Test-Path "$Folder\devices.txt") {
        Get-Content "$Folder\devices.txt" | Where-Object { $_ -and -not $_.StartsWith("#") } |
            ForEach-Object { [void]$users.Items.Add(($_ -split ' ', 4)[3]) }
    }
    $add.Enabled = $revoke.Enabled = $remove.Enabled = $installed
}
# Galat skrip ditampilkan sebagai pesan, bukan menutup jendela.
function Invoke-Action([scriptblock]$work) {
    $form.UseWaitCursor = $true
    try { & $work } catch { Say $_.Exception.Message }
    $form.UseWaitCursor = $false
    Update-View
}

$install.Add_Click({ Invoke-Action {
    $host_ = $address.Text.Trim()
    if ($host_ -notmatch '^[A-Za-z0-9.-]+$') { throw (T "Isi alamat tanpa spasi atau port." "Enter the address without spaces or port.") }
    $out = & "$PSScriptRoot\pasang.ps1" -Address $host_ -Port ([int]$port.Value) -Folder $Folder -Uji:$Uji 3>&1 6>&1
    Say ($out -join "`n")
} })
$add.Add_Click({ Invoke-Action {
    $who = $name.Text.Trim()
    $null = & "$PSScriptRoot\tambah-pengguna.ps1" -Nama $who -Folder $Folder 6>&1
    $save = New-Object Windows.Forms.SaveFileDialog -Property @{
        Title = T "Simpan undangan, lalu kirim hanya ke orangnya" "Save the invitation, then send it only to that person"
        Filter = "Deskpal (*.deskpal)|*.deskpal"; FileName = "$who.deskpal"
    }
    if ($save.ShowDialog($form) -eq "OK") { Copy-Item "$Folder\kode\$who.deskpal" $save.FileName -Force }
    $name.Clear()
} })
$revoke.Add_Click({ Invoke-Action {
    $who = [string]$users.SelectedItem
    if (-not $who) { return }
    if ([Windows.Forms.MessageBox]::Show((T "Cabut akses '$who'?" "Revoke access for '$who'?"), "Deskpal Relay", "YesNo") -eq "Yes") {
        & "$PSScriptRoot\cabut-pengguna.ps1" -Nama $who -Folder $Folder 6>&1 | Out-Null
    }
} })
$remove.Add_Click({ Invoke-Action {
    if ($Uji) { Say "Uji: tidak ada yang dilepas."; return }
    if ([Windows.Forms.MessageBox]::Show((T "Matikan dan lepas server? Semua HP tidak bisa lagi tersambung lewat internet." "Stop and remove the server? No phone can connect over the internet afterwards."), "Deskpal Relay", "YesNo") -eq "Yes") {
        $out = & "$PSScriptRoot\hapus.ps1" -Folder $Folder 6>&1
        Say ($out -join "`n")
    }
} })

Update-View
[void]$form.ShowDialog()
