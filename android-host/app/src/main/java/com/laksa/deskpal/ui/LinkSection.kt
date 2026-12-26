package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.link.LinkProtocol
import com.laksa.deskpal.link.LinkState
import com.laksa.deskpal.link.security.TrustedLaptop
import com.laksa.deskpal.link.security.groupedHex
import java.text.DateFormat
import java.util.Date

/** Deskpal Link status (M6): encrypted server, addresses for manual connection, debug-only dev mode. */
@Composable
fun LinkSection(
    linkName: String,
    state: LinkState,
    enabled: Boolean,
    onStartSecure: () -> Unit,
    onStart: (insecureDev: Boolean) -> Unit,
    onStop: () -> Unit,
) {
    Section(linkName) {
        when (state) {
            is LinkState.Listening -> {
                if (state.secure) {
                    Text("Aktif dan terenkripsi. Laptop di Wi-Fi yang sama menemukan HP ini sebagai \"${state.phoneName}\".")
                    Text("Sidik jari HP: ${state.fingerprintHex.groupedHex()}", fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                } else {
                    Text("Mode uji TANPA enkripsi (--insecure-dev).", color = MaterialTheme.colorScheme.error)
                }
                Text("Alamat HP (untuk --host bila laptop tidak menemukan HP), port ${LinkProtocol.PORT_CONTROL}:")
                state.addresses.forEach { Text(it, fontFamily = FontFamily.Monospace) }
                Text(state.client?.let { "Terhubung: $it" } ?: "Belum ada laptop terhubung")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = onStop) { Text("Hentikan") }
                    if (!state.secure) Button(onClick = onStartSecure) { Text("Kembali ke mode aman") }
                }
            }
            else -> {
                if (state is LinkState.Failed) Text("Gagal: ${state.message}")
                else Text("Mati. Laptop tidak bisa menemukan atau menyambung ke HP ini.")
                Button(onClick = onStartSecure) { Text("Nyalakan") }
            }
        }
        if (BuildConfig.DEBUG && (state as? LinkState.Listening)?.secure != false) DevModeRow(enabled, onStart)
    }
}

@Composable
private fun DevModeRow(enabled: Boolean, onStart: (Boolean) -> Unit) {
    var insecureDev by remember { mutableStateOf(false) }
    HorizontalDivider()
    Text("Build debug: mode uji tanpa enkripsi, hanya untuk Wi-Fi sendiri.", style = MaterialTheme.typography.bodySmall)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked = insecureDev, onCheckedChange = { insecureDev = it })
        Text("Saya paham (--insecure-dev)")
    }
    OutlinedButton(onClick = { onStart(insecureDev) }, enabled = enabled && insecureDev) { Text("Mulai mode uji") }
}

/** Trusted laptops with a remove button each (PLAN M6). */
@Composable
fun TrustedLaptopsSection(laptops: List<TrustedLaptop>, onRevoke: (TrustedLaptop) -> Unit) {
    var confirm by remember { mutableStateOf<TrustedLaptop?>(null) }
    AppCard {
        if (laptops.isEmpty()) {
            Text(tr("Belum ada. Laptop muncul di sini setelah Anda memilih Percayai saat memasangkannya.", "None yet. Laptops appear here after you choose Trust when pairing."),
                style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
        }
        val format = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT)
        laptops.sortedByDescending { it.lastSeenMs }.forEach { laptop ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(laptop.name, style = MaterialTheme.typography.titleSmall)
                    Text(tr("Terakhir tersambung ${format.format(Date(laptop.lastSeenMs))}", "Last connected ${format.format(Date(laptop.lastSeenMs))}"), style = MaterialTheme.typography.bodySmall,
                        color = WorkspacePalette.Muted)
                }
                TextButton(onClick = { confirm = laptop }) { Text(tr("Hapus", "Remove")) }
            }
        }
    }
    confirm?.let { laptop ->
        AlertDialog(
            onDismissRequest = { confirm = null },
            title = { Text(tr("Hapus \"${laptop.name}\"?", "Remove \"${laptop.name}\"?")) },
            text = { Text(tr("Laptop ini harus dipasangkan lagi untuk tersambung. Bila sedang tersambung, sambungannya diputus.", "This laptop must pair again to connect. If it is connected now, it is disconnected.")) },
            confirmButton = { TextButton(onClick = { onRevoke(laptop); confirm = null }) { Text(tr("Hapus", "Remove")) } },
            dismissButton = { TextButton(onClick = { confirm = null }) { Text(tr("Batal", "Cancel")) } },
        )
    }
}
