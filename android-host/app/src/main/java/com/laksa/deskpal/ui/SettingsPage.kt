package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.content.Intent
import android.net.Uri
import androidx.compose.animation.animateContentSize
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.audio.AudioState
import com.laksa.deskpal.link.ExchangeState
import com.laksa.deskpal.link.security.TrustStore
import com.laksa.deskpal.starter.DeskpalStarter

/**
 * Grouped settings: one card per question ("where to show", "what to share", "who may connect"),
 * one row per item. Rows that need explaining open in place.
 */
@Composable
internal fun SettingsPage(
    running: Boolean,
    onStartHost: () -> Unit,
    onStopHost: () -> Unit,
    addresses: List<String>,
    activated: Boolean,
    laptopConnected: Boolean,
    onPairViaNotification: () -> Unit,
    onReconnect: () -> Unit,
    developer: Boolean,
    onUnlockDeveloper: () -> Unit,
    developerTools: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val trusted by TrustStore.laptops.collectAsState()
    val clipboard by ExchangeState.clipboardAllowed.collectAsState()
    val clipboardStatus by ExchangeState.clipboardStatus.collectAsState()
    val fileStatus by ExchangeState.fileStatus.collectAsState()
    val audio by AudioState.allowed.collectAsState()
    val starter by DeskpalStarter.state.collectAsState()
    var taps by remember { mutableIntStateOf(0) }

    Text(tr("Pengaturan", "Settings"), style = MaterialTheme.typography.headlineLarge)

    Group(tr("Mode Desktop", "Desktop mode")) {
        ExpandRow(Icons.Window, tr("Aktivasi desktop", "Desktop activation"),
            if (activated) activeLabel(starter.paired, rememberUsbPlugged())
            else tr("Belum aktif. Pasangkan lewat kode di notifikasi", "Not active. Pair with a code in a notification")) {
            ActivationGuide(activated, onPairViaNotification, onReconnect)
        }
    }

    Group(tr("Tampilkan desktop di", "Show the desktop on")) {
        ExpandRow(Icons.Laptop, "Laptop", tr("Cara memasangkan lewat Wi-Fi", "How to pair over Wi-Fi")) { WifiPairingGuide(addresses) }
        Divider()
        ExpandRow(Icons.Tv, "TV", tr("Tanpa laptop, lewat layar nirkabel", "No laptop, over wireless display")) { TvGuide(activated, laptopConnected) }
        Divider()
        ExpandRow(Icons.Globe, tr("Laptop di jaringan lain", "Laptop on another network"), tr("Cara menyambung lewat internet", "How to connect over the internet")) { InternetPairingGuide() }
    }

    Group(tr("Berbagi dengan laptop", "Sharing with the laptop")) {
        SwitchRow(Icons.Sound, tr("Suara ke laptop", "Sound to laptop"), tr("Suara aplikasi diputar di speaker laptop", "App sound plays on the laptop speakers"), audio) { AudioState.allow(context, it) }
        Divider()
        // The stored status only describes a running session; before one, say when it takes effect.
        SwitchRow(Icons.Copy, tr("Salin-tempel dua arah", "Two-way copy-paste"),
            if (clipboard && clipboardStatus == tr("Clipboard nonaktif", "Clipboard off")) tr("Berlaku saat laptop tersambung", "Takes effect when a laptop connects") else clipboardStatus,
            clipboard) { ExchangeState.setClipboardAllowed(context, it) }
        Divider()
        ExpandRow(Icons.Upload, tr("Kirim berkas", "Send files"), fileStatus) {
            Text(tr("Seret berkas ke jendela Deskpal di laptop. Tersimpan di folder Download HP, paling besar 2 GB.", "Drag files onto the Deskpal window on the laptop. Saved in the phone's Download folder, 2 GB at most."),
                style = MaterialTheme.typography.bodyMedium)
        }
    }

    Eyebrow(tr("Laptop yang dipercaya", "Trusted laptops"))
    TrustedLaptopsSection(trusted) { TrustStore.revoke(it.fingerprintHex) }

    Eyebrow(tr("Jaringan lain", "Other networks"))
    RemoteInternetSection()

    Group(tr("Koneksi", "Connection")) {
        SwitchRow(Icons.Power, tr("Terima sambungan", "Accept connections"),
            if (running) tr("Menyala. Mematikan juga menutup desktop yang sedang berjalan.", "On. Turning it off also closes a running desktop.") else tr("Mati. Laptop tidak bisa menemukan HP ini.", "Off. Laptops cannot find this phone."),
            running) { if (it) onStartHost() else onStopHost() }
        Divider()
        ExpandRow(Icons.Battery, tr("Sering putus?", "Disconnects often?"), tr("Atur penghemat baterai", "Adjust battery saving")) { BatteryHelp() }
    }

    // Developer tools exist only in debug builds, behind seven taps on the version.
    Text(
        tr("Versi ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})", "Version ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})"),
        Modifier.fillMaxWidth().clickable(enabled = BuildConfig.DEBUG && !developer) { if (++taps >= 7) onUnlockDeveloper() },
        style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted,
    )
    DeveloperCredit()
    if (BuildConfig.DEBUG && developer) developerTools()
}

/** Who made this, with a way to their GitHub. */
@Composable
private fun DeveloperCredit() {
    val context = LocalContext.current
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .clickable(role = Role.Button) { context.openSettings(Intent(Intent.ACTION_VIEW, Uri.parse(GITHUB_URL))) },
        horizontalArrangement = Arrangement.spacedBy(Space.S, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LineIcon(Icons.GitHub, size = 20.dp, tint = WorkspacePalette.Ink)
        Text("Developed by Handika Juliansyah", style = MaterialTheme.typography.labelMedium)
    }
}

internal const val GITHUB_URL = "https://github.com/dikaipan/deskpal"

@Composable
private fun Group(title: String, rows: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
        Eyebrow(title)
        Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.large, WorkspacePalette.Panel,
            border = BorderStroke(1.dp, WorkspacePalette.Line)) {
            Column(content = rows)
        }
    }
}

@Composable
private fun Divider() = HorizontalDivider(Modifier.padding(start = 52.dp), color = WorkspacePalette.Line)

@Composable
private fun RowContent(symbol: ImageVector, title: String, subtitle: String, modifier: Modifier, trailing: @Composable () -> Unit) {
    Row(modifier.fillMaxWidth().heightIn(min = 68.dp).padding(horizontal = Space.L, vertical = Space.M),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.M)) {
        LineIcon(symbol)
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(subtitle, style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
        }
        trailing()
    }
}

/** The whole row is the switch. */
@Composable
private fun SwitchRow(symbol: ImageVector, title: String, subtitle: String, checked: Boolean, change: (Boolean) -> Unit) {
    RowContent(symbol, title, subtitle, Modifier.toggleable(checked, role = Role.Switch, onValueChange = change)) {
        Switch(checked, null)
    }
}

@Composable
private fun ExpandRow(symbol: ImageVector, title: String, subtitle: String, content: @Composable ColumnScope.() -> Unit) {
    var open by rememberSaveable(title) { mutableStateOf(false) }
    Column(Modifier.animateContentSize()) {
        RowContent(symbol, title, subtitle, Modifier.clip(MaterialTheme.shapes.large).clickable(role = Role.Button) { open = !open }) {
            LineIcon(if (open) Icons.Down else Icons.Right, size = 20.dp, tint = WorkspacePalette.Muted)
        }
        if (open) Column(Modifier.padding(start = Space.L, end = Space.L, bottom = Space.L),
            verticalArrangement = Arrangement.spacedBy(Space.M), content = content)
    }
}
