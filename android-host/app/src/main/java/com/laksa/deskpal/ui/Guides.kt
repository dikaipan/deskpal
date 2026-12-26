package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.Manifest
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.ui.Modifier
import com.laksa.deskpal.starter.DeskpalStarter
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.provider.Settings
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import com.laksa.deskpal.Brand
import com.laksa.deskpal.tv.TvActivity
import kotlinx.coroutines.delay

/** Whether Android offers a second screen right now; it changes outside any flow, so it is polled. */
@Composable
internal fun rememberTvConnected(): Boolean {
    val context = LocalContext.current
    var connected by remember { mutableStateOf(TvActivity.secondDisplay(context) != null) }
    LaunchedEffect(Unit) {
        while (true) {
            connected = TvActivity.secondDisplay(context) != null
            delay(1000)
        }
    }
    return connected
}

/** Plugged into a computer's USB port (a wall charger reports AC instead); polled like the TV. */
@Composable
internal fun rememberUsbPlugged(): Boolean {
    val context = LocalContext.current
    fun read() = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        ?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) == BatteryManager.BATTERY_PLUGGED_USB
    var plugged by remember { mutableStateOf(read()) }
    LaunchedEffect(Unit) {
        while (true) {
            plugged = read()
            delay(1000)
        }
    }
    return plugged
}

/** The desktop process outlives the cable: unpaired and unplugged, it stays until the phone restarts. */
internal fun activeLabel(paired: Boolean, usb: Boolean): String = when {
    paired -> tr("Aktif", "Active")
    usb -> tr("Aktif lewat USB", "Active over USB")
    else -> tr("Aktif sampai HP dinyalakan ulang", "Active until the phone restarts")
}

/** Desktop mode activation on the phone itself; the code is typed into a notification. No laptop or cable. */
@Composable
internal fun ActivationGuide(activated: Boolean, onPairViaNotification: () -> Unit, onReconnect: () -> Unit) {
    val context = LocalContext.current
    val name = Brand.productName(context)
    val starter by DeskpalStarter.state.collectAsState()
    // Without the permission the first tap only asks for it; developer options open on the next one.
    fun notificationsAllowed() = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
        context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    val pair = {
        val allowed = notificationsAllowed()
        onPairViaNotification()
        if (allowed) context.openSettings(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS))
    }
    if (activated) Text(activeLabel(starter.paired, rememberUsbPlugged()), style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Teal)
    Steps(
        tr("Sambungkan HP ke Wi-Fi.", "Connect the phone to Wi-Fi."),
        tr("Tekan Pasangkan dengan kode. Di Opsi pengembang, nyalakan Debugging nirkabel, lalu ketuk tulisannya.", "Tap Pair with code. In Developer options, turn on Wireless debugging, then tap its name."),
        tr("Pilih Pasangkan perangkat dengan kode. Biarkan kotaknya terbuka.", "Choose Pair device with pairing code. Keep the box open."),
        tr("Tarik layar dari atas, ketuk Ketik kode di notifikasi $name, lalu masukkan 6 angka.", "Pull down from the top, tap Enter code in the $name notification, then type the 6 digits."),
    )
    starter.busy?.let { LinearProgressIndicator(Modifier.fillMaxWidth()); Text(it, style = MaterialTheme.typography.bodySmall) }
    starter.error?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Amber) }
    if (starter.paired && !activated) PrimaryAction(tr("Aktifkan lagi", "Activate again"), starter.busy == null, onReconnect)
    SecondaryAction(tr("Pasangkan dengan kode", "Pair with code"), starter.busy == null, pair)
}

/** First pairing with a laptop on the same Wi-Fi. */
@Composable
internal fun WifiPairingGuide(addresses: List<String>) {
    val name = Brand.productName(LocalContext.current)
    Steps(
        tr("Sambungkan HP dan laptop ke Wi-Fi yang sama. Matikan VPN.", "Connect the phone and laptop to the same Wi-Fi. Turn off VPN."),
        tr("Buka $name di laptop, pilih ${Build.MODEL}, lalu tekan Sambungkan.", "Open $name on the laptop, choose ${Build.MODEL}, then press Connect."),
        tr("Cocokkan kode 6 angka di laptop dan di HP.", "Compare the 6-digit code on the laptop and the phone."),
        tr("Di HP pilih Percayai. Lain kali tersambung tanpa kode.", "On the phone choose Trust. Next time it connects without a code."),
    )
    if (addresses.isNotEmpty()) {
        Text(tr("HP tidak muncul di laptop? Pilih Ketik alamat HP, lalu masukkan:", "Phone not listed on the laptop? Choose Enter phone address and type:"), style = MaterialTheme.typography.bodySmall,
            color = WorkspacePalette.Muted)
        AddressList(addresses)
    }
}

/** A laptop on another network, through the relay server. */
@Composable
internal fun InternetPairingGuide() {
    val name = Brand.productName(LocalContext.current)
    Steps(
        tr("Pasangkan dulu laptop lewat Wi-Fi yang sama.", "First pair the laptop over the same Wi-Fi."),
        tr("Anda memerlukan server relay sendiri yang memberi dua kode: kode HP dan kode laptop.", "You need your own relay server, which gives two codes: a phone code and a laptop code."),
        tr("Tempel kode HP di Pengaturan, bagian Jaringan lain, lalu nyalakan.", "Paste the phone code in Settings, under Other networks, then turn it on."),
        tr("Di $name pada laptop, pilih Ketik alamat HP dan tempel kode laptop.", "In $name on the laptop, choose Enter phone address and paste the laptop code."),
    )
}

/** The desktop on a TV: state, steps and the two buttons. Always shown, so the feature can be found. */
@Composable
internal fun TvGuide(activated: Boolean, laptopConnected: Boolean) {
    val context = LocalContext.current
    val connected = rememberTvConnected()
    Text(
        when {
            laptopConnected -> tr("Desktop sedang dipakai laptop. Akhiri sesi itu dulu.", "A laptop is using the desktop. End that session first.")
            !activated -> tr("Aktifkan desktop dulu di Pengaturan, baris Aktivasi desktop.", "Activate the desktop first in Settings, the Desktop activation row.")
            connected -> tr("TV tersambung.", "TV connected.")
            else -> tr("TV belum tersambung.", "No TV connected yet.")
        },
        style = MaterialTheme.typography.bodySmall,
        color = if (connected && activated && !laptopConnected) WorkspacePalette.Teal else WorkspacePalette.Amber,
    )
    Steps(
        tr("Di TV, buka fitur layar nirkabel (Screen Mirroring atau Screen Share).", "On the TV, open the wireless display feature (Screen Mirroring or Screen Share)."),
        tr("Di HP, tekan Buka layar nirkabel, lalu pilih TV Anda.", "On the phone, tap Open wireless display and choose your TV."),
        tr("Kembali ke sini dan tekan Tampilkan di TV.", "Come back here and tap Show on TV."),
        tr("Biarkan layar TV di HP tetap terbuka selama dipakai.", "Keep the TV screen open on the phone while using it."),
    )
    if (connected && activated && !laptopConnected) {
        PrimaryAction(tr("Tampilkan di TV", "Show on TV")) { context.startActivity(TvActivity.intent(context)) }
    }
    SecondaryAction(tr("Buka layar nirkabel", "Open wireless display")) { context.openSettings(Intent(Settings.ACTION_CAST_SETTINGS)) }
    Text(tr("Fitur baru: belum diuji dengan TV sungguhan. Mouse dan keyboard untuk TV belum tersedia.", "New feature: not yet tested with a real TV. Mouse and keyboard for TV are not available yet."),
        style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
}
