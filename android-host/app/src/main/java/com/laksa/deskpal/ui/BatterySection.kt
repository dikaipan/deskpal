package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import java.util.Locale

/** Brand-specific battery advice; the app never changes these settings itself. */
@Composable
fun BatteryHelp() {
    val context = LocalContext.current
    val exempt = context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)
    val thermal by com.laksa.deskpal.video.ThermalState.status.collectAsState()
    val brand = "${Build.MANUFACTURER} ${Build.BRAND}".lowercase(Locale.ROOT)
    val advice = when {
        "samsung" in brand -> tr("Pada pengaturan baterai aplikasi, pilih Tidak dibatasi dan pastikan aplikasi tidak masuk daftar aplikasi tidur.", "In the app's battery settings, choose Unrestricted and make sure the app is not in the sleeping apps list.")
        "xiaomi" in brand || "redmi" in brand || "poco" in brand -> tr("Pada penghemat baterai aplikasi pilih Tanpa pembatasan, dan izinkan Mulai otomatis bila ada.", "In the app's battery saver choose No restrictions, and allow Autostart if offered.")
        "vivo" in brand || "iqoo" in brand || "oppo" in brand || "realme" in brand || "oneplus" in brand ->
            tr("Pada pengaturan baterai aplikasi, izinkan aktivitas latar belakang dan Mulai otomatis bila ada.", "In the app's battery settings, allow background activity and Autostart if offered.")
        else -> tr("Pada pengaturan baterai aplikasi, izinkan aktivitas latar belakang atau pilih Tidak dibatasi.", "In the app's battery settings, allow background activity or choose Unrestricted.")
    }
    Text(tr("Penghemat baterai bisa menghentikan sambungan saat HP tidak dipakai. $advice", "Battery saving can cut the connection while the phone is idle. $advice"))
    Text(if (exempt) tr("Optimasi baterai sudah dikecualikan.", "Battery optimisation is already off for this app.") else tr("Optimasi baterai masih berlaku.", "Battery optimisation still applies."),
        style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
    SecondaryAction(tr("Buka pengaturan aplikasi", "Open app settings")) {
        context.openSettings(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}")))
    }
    SecondaryAction(tr("Buka optimasi baterai", "Open battery optimisation")) { context.openSettings(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)) }
    Text(thermal, style = MaterialTheme.typography.bodySmall)
    Text(tr("Bila HP panas, kualitas gambar diturunkan sementara.", "If the phone gets hot, picture quality is lowered for a while."), style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
}
