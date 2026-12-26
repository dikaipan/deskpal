package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.Brand
import com.laksa.deskpal.starter.StarterState

/** What the phone already has; the guide always shows the first thing still missing. */
internal data class SetupProgress(
    val developerOptions: Boolean,
    val activated: Boolean,
    val overlay: Boolean,
    val listening: Boolean,
)

@Composable
internal fun SetupGuide(
    progress: SetupProgress,
    starter: StarterState,
    onPairViaNotification: () -> Unit,
    onReconnect: () -> Unit,
    onStartHost: () -> Unit,
    onHelp: () -> Unit,
    onDone: () -> Unit,
) {
    val context = LocalContext.current
    val name = Brand.productName(context)
    var skippedDeveloper by remember { mutableStateOf(false) }
    val step = when {
        !progress.activated && !progress.developerOptions && !skippedDeveloper && !starter.paired -> 1
        !progress.activated -> 2
        !progress.overlay -> 3
        else -> 4
    }
    val scroll = rememberScrollState()
    LaunchedEffect(step) { scroll.scrollTo(0) }

    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(horizontal = 24.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (i in 1..4) {
                Box(Modifier.weight(1f).height(5.dp)
                    .background(if (i <= step) WorkspacePalette.Teal else WorkspacePalette.Line, CircleShape))
            }
        }
        Text(tr("Langkah $step dari 4", "Step $step of 4"), style = MaterialTheme.typography.titleSmall, color = WorkspacePalette.Teal)
        Column(Modifier.weight(1f).verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            when (step) {
                1 -> {
                    Text(tr("Buka menu pengembang HP", "Open the phone's developer menu"), style = MaterialTheme.typography.headlineLarge)
                    Text(tr("$name butuh satu menu Android yang masih tersembunyi. Cukup sekali.", "$name needs one hidden Android menu. Only once."), color = WorkspacePalette.Muted)
                    AppCard {
                        Steps(
                            tr("Tekan tombol di bawah untuk membuka Tentang ponsel.", "Tap the button below to open About phone."),
                            tr("Ketuk Nomor versi (atau Nomor build) 7 kali. Di sebagian HP ada di dalam Informasi perangkat lunak.", "Tap Version number (or Build number) 7 times. On some phones it is under Software information."),
                            tr("Masukkan PIN bila diminta, lalu kembali ke sini.", "Enter your PIN if asked, then come back here."),
                        )
                    }
                }
                2 -> {
                    Text(tr("Aktifkan $name", "Activate $name"), style = MaterialTheme.typography.headlineLarge)
                    Text(tr("Pastikan HP tersambung Wi-Fi.", "Make sure the phone is on Wi-Fi."), color = WorkspacePalette.Muted)
                    if (starter.paired) {
                        AppCard { Text(tr("HP ini sudah pernah dipasangkan. Tekan Aktifkan lagi. Bila gagal, pilih Pasangkan dari awal.", "This phone was paired before. Tap Activate again. If it fails, choose Pair from scratch.")) }
                    } else {
                        AppCard {
                            Steps(
                                tr("Tekan tombol di bawah.", "Tap the button below."),
                                tr("Nyalakan Debugging nirkabel, lalu ketuk tulisannya.", "Turn on Wireless debugging, then tap its name."),
                                tr("Pilih Pasangkan perangkat dengan kode. Biarkan kotaknya terbuka.", "Choose Pair device with pairing code. Keep the box open."),
                                tr("Tarik layar dari atas, ketuk Ketik kode di notifikasi $name, lalu masukkan 6 angka.", "Pull down from the top, tap Enter code in the $name notification, then type the 6 digits."),
                            )
                        }
                    }
                }
                3 -> {
                    Text(tr("Izinkan menu desktop", "Allow desktop menus"), style = MaterialTheme.typography.headlineLarge)
                    Text(tr("Supaya tombol Start dan menu jendela bisa muncul di layar laptop.", "So the Start button and window menus can appear on the laptop."), color = WorkspacePalette.Muted)
                    AppCard {
                        Steps(
                            tr("Tekan tombol di bawah.", "Tap the button below."),
                            tr("Nyalakan Tampil di atas aplikasi lain untuk $name.", "Turn on Display over other apps for $name."),
                            tr("Kembali ke sini.", "Come back here."),
                        )
                    }
                }
                else -> {
                    Text(tr("Sekarang buka laptop Anda", "Now open your laptop"), style = MaterialTheme.typography.headlineLarge)
                    AppCard {
                        Steps(
                            tr("Pasang dan buka $name di laptop Windows.", "Install and open $name on a Windows laptop."),
                            tr("Pakai Wi-Fi yang sama dengan HP ini.", "Use the same Wi-Fi as this phone."),
                            tr("Pilih ${Build.MODEL}, lalu tekan Sambungkan.", "Choose ${Build.MODEL}, then press Connect."),
                            tr("Cocokkan kode yang muncul di HP dan laptop.", "Compare the codes on the phone and the laptop."),
                        )
                    }
                    AppCard(color = WorkspacePalette.Mint) {
                        Text(if (progress.listening) tr("Menunggu laptop…", "Waiting for the laptop…") else tr("Koneksi belum menyala", "Connection is not on yet"), style = MaterialTheme.typography.titleMedium)
                        Text(if (progress.listening) tr("Layar kode muncul sendiri di HP ini.", "The code screen appears on this phone by itself.") else tr("Tekan Nyalakan koneksi di bawah.", "Tap Turn on connection below."),
                            style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            starter.busy?.let {
                LinearProgressIndicator(Modifier.fillMaxWidth())
                Text(it, style = MaterialTheme.typography.bodySmall)
            }
            if (step == 2) starter.error?.let {
                AppCard(color = WorkspacePalette.AmberSoft) { Text(it, color = WorkspacePalette.Amber) }
            }
        }
        when (step) {
            1 -> {
                PrimaryAction(tr("Buka Tentang ponsel", "Open About phone")) { context.openSettings(Intent(Settings.ACTION_DEVICE_INFO_SETTINGS)) }
                LinkAction(tr("Menu sudah terbuka, lanjut", "Menu is already open, continue")) { skippedDeveloper = true }
            }
            2 -> {
                val notifications = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                    context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                val pair = {
                    onPairViaNotification()
                    if (notifications) context.openSettings(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS))
                }
                if (starter.paired) {
                    PrimaryAction(tr("Aktifkan lagi", "Activate again"), starter.busy == null, onReconnect)
                    LinkAction(tr("Pasangkan dari awal", "Pair from scratch"), pair)
                } else {
                    PrimaryAction(if (notifications) tr("Buka Opsi pengembang", "Open Developer options") else tr("Izinkan notifikasi", "Allow notifications"), starter.busy == null, pair)
                    LinkAction(tr("Tidak berhasil?", "Not working?"), onHelp)
                }
            }
            3 -> PrimaryAction(tr("Buka pengaturan izin", "Open permission settings")) {
                context.openSettings(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}")))
            }
            else -> {
                if (!progress.listening) PrimaryAction(tr("Nyalakan koneksi", "Turn on connection"), onClick = onStartHost)
                else PrimaryAction(tr("Selesai", "Done"), onClick = onDone)
                LinkAction(tr("Laptop tidak menemukan HP ini?", "Laptop cannot find this phone?"), onHelp)
            }
        }
        if (step < 4) LinkAction(tr("Lewati panduan", "Skip guide"), onDone)
    }
}
