package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalContext
import com.laksa.deskpal.Brand

/** Troubleshooting written by symptom, each with the button that leads to the fix. */
@Composable
internal fun HelpPage(
    addresses: List<String>,
    activationPaired: Boolean,
    onReconnect: () -> Unit,
    onPairViaNotification: () -> Unit,
    onGuide: () -> Unit,
) {
    val context = LocalContext.current
    val name = Brand.productName(context)
    Text(tr("Ada masalah?", "Having trouble?"), style = MaterialTheme.typography.headlineLarge)

    // The three things that solve most problems, before any reading.
    Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.large, WorkspacePalette.Night) {
        Row(Modifier.padding(vertical = Space.L), horizontalArrangement = Arrangement.SpaceEvenly) {
            QuickCheck("1", tr("Wi-Fi sama", "Same Wi-Fi"))
            QuickCheck("2", tr("VPN mati", "VPN off"))
            QuickCheck("3", tr("$name terbuka", "$name open"))
        }
    }

    Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.large, WorkspacePalette.Panel,
        border = BorderStroke(1.dp, WorkspacePalette.Line)) {
        Column {
            HelpRow(Icons.Laptop, tr("Cara memasangkan laptop", "How to pair a laptop")) { WifiPairingGuide(addresses) }
            HelpRow(Icons.Globe, tr("Laptop di jaringan lain", "Laptop on another network")) { InternetPairingGuide() }
            HelpRow(Icons.Tv, tr("Cara menampilkan di TV", "How to show on a TV")) {
                Steps(
                    tr("Di TV, buka fitur layar nirkabel.", "On the TV, open its wireless display feature."),
                    tr("Di HP, buka Pengaturan, bagian TV, lalu ikuti langkahnya.", "On the phone, open Settings, the TV row, and follow the steps."),
                )
                SecondaryAction(tr("Buka layar nirkabel", "Open wireless display")) { context.openSettings(Intent(Settings.ACTION_CAST_SETTINGS)) }
            }
            HelpRow(Icons.Search, tr("HP tidak ditemukan", "Phone not found")) {
                Steps(tr("Izinkan $name di firewall laptop, lalu Cari ulang.", "Allow $name in the laptop firewall, then search again."), tr("Atau pilih Ketik alamat HP:", "Or choose Enter phone address:"))
                AddressList(addresses)
                SecondaryAction(tr("Pengaturan Wi-Fi", "Wi-Fi settings")) { context.openSettings(Intent(Settings.ACTION_WIFI_SETTINGS)) }
            }
            HelpRow(Icons.Code, tr("Kode tidak muncul", "No code appears")) {
                Steps(tr("Biarkan $name terbuka di HP.", "Keep $name open on the phone."), tr("Izinkan notifikasi, lalu sambungkan lagi. Kode berlaku 60 detik.", "Allow notifications, then connect again. The code lasts 60 seconds."))
            }
            HelpRow(Icons.Warning, tr("Aktivasi gagal", "Activation failed")) {
                Steps(tr("Izinkan Debugging nirkabel di Wi-Fi ini.", "Allow Wireless debugging on this Wi-Fi."), tr("Biarkan kotak kode pairing tetap terbuka.", "Keep the pairing code box open."))
                if (activationPaired) SecondaryAction(tr("Aktifkan lagi", "Activate again"), onClick = onReconnect)
                SecondaryAction(tr("Pasangkan dari awal", "Pair from scratch")) {
                    onPairViaNotification()
                    context.openSettings(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS))
                }
            }
            HelpRow(Icons.Window, tr("Menu Start tidak muncul", "Start menu does not appear")) {
                SecondaryAction(tr("Izinkan tampil di atas aplikasi", "Allow display over other apps")) {
                    context.openSettings(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}")))
                }
            }
            HelpRow(Icons.Sound, tr("Tidak ada suara", "No sound")) {
                Steps(tr("Nyalakan Suara ke laptop di Beranda.", "Turn on Sound to laptop on Home."), tr("Cek volume laptop. Sebagian aplikasi melarang suaranya diteruskan.", "Check the laptop volume. Some apps do not allow their sound to be forwarded."))
            }
            HelpRow(Icons.Battery, tr("Sering putus", "Disconnects often")) { BatteryHelp() }
            HelpRow(Icons.Restart, tr("Setelah HP restart", "After the phone restarts"), last = true) {
                Text(tr("Sambungkan Wi-Fi, buka $name, tekan Aktifkan lagi.", "Connect Wi-Fi, open $name, tap Activate again."), style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
    SecondaryAction(tr("Ulangi panduan awal", "Run the first guide again"), onClick = onGuide)
    Text("${Build.MODEL} · Android ${Build.VERSION.RELEASE}", style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
}

@Composable
private fun QuickCheck(number: String, label: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(Space.S)) {
        Box(Modifier.size(34.dp).background(WorkspacePalette.Glow, CircleShape), contentAlignment = Alignment.Center) {
            Text(number, style = MaterialTheme.typography.titleMedium, color = WorkspacePalette.Night)
        }
        Text(label, style = MaterialTheme.typography.labelMedium, color = WorkspacePalette.Mint)
    }
}

/** One problem per line; tapping it opens the fix in place. */
@Composable
private fun HelpRow(symbol: ImageVector, title: String, last: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
    var open by rememberSaveable(title) { mutableStateOf(false) }
    val turn by animateFloatAsState(if (open) 90f else 0f, label = "chevron")
    Column(Modifier.animateContentSize()) {
        Row(Modifier.fillMaxWidth().clickable(role = Role.Button) { open = !open }.padding(horizontal = Space.L, vertical = Space.M),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.M)) {
            LineIcon(symbol)
            Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            LineIcon(Icons.Right, Modifier.rotate(turn), 20.dp, WorkspacePalette.Muted)
        }
        if (open) Column(Modifier.padding(start = Space.L, end = Space.L, bottom = Space.L),
            verticalArrangement = Arrangement.spacedBy(Space.M), content = content)
        if (!last) HorizontalDivider(color = WorkspacePalette.Line)
    }
}
