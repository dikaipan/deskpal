package com.laksa.deskpal.mirror

import com.laksa.deskpal.tr
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.ui.AppCard
import com.laksa.deskpal.ui.FeatureSwitch
import com.laksa.deskpal.ui.Icons
import com.laksa.deskpal.ui.LineIcon
import com.laksa.deskpal.ui.PrimaryAction
import com.laksa.deskpal.ui.SecondaryAction
import com.laksa.deskpal.ui.Segmented
import com.laksa.deskpal.ui.openSettings
import com.laksa.deskpal.ui.WorkspacePalette

@Composable
fun ModeSelector(mode: String, enabled: Boolean, onSelect: (String) -> Unit) {
    val modes = listOf(HostMode.WORKSPACE, HostMode.MIRROR)
    var explain by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                Segmented(listOf("Desktop", "Mirror"), modes.indexOf(mode), enabled) { onSelect(modes[it]) }
            }
            val label = tr("Apa beda Desktop dan Mirror?", "What is the difference between Desktop and Mirror?")
            IconButton(onClick = { explain = true }, Modifier.semantics { contentDescription = label }) {
                LineIcon(Icons.Info)
            }
        }
        Text(
            if (mode == HostMode.MIRROR) tr("Laptop menampilkan dan mengendalikan layar HP ini.", "The laptop shows and controls this phone's screen.")
            else tr("Laptop mendapat layar kerja sendiri, seperti komputer.", "The laptop gets its own workspace, like a computer."),
            style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted,
        )
    }
    if (explain) AlertDialog(
        onDismissRequest = { explain = false },
        title = { Text(tr("Desktop atau Mirror?", "Desktop or Mirror?")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(tr("Desktop (mirip Samsung DeX): laptop mendapat layar kerja terpisah, lebar seperti komputer, dengan taskbar dan jendela aplikasi. Layar HP tidak ikut tampil. Cocok untuk bekerja. Perlu diaktifkan sekali.",
                    "Desktop (similar to Samsung DeX): the laptop gets its own wide workspace with a taskbar and app windows, like a computer. The phone's screen is not shown. Good for working. Needs a one-time activation."))
                Text(tr("Mirror: laptop menampilkan persis layar HP, apa yang terlihat di HP terlihat juga di laptop. Cocok untuk membantu, memperlihatkan, atau memakai aplikasi dalam bentuk HP.",
                    "Mirror: the laptop shows exactly the phone's screen; what you see on the phone, the laptop sees too. Good for helping, showing, or using an app in its phone shape."))
            }
        },
        confirmButton = { TextButton(onClick = { explain = false }) { Text(tr("Mengerti", "Got it")) } },
    )
}

/** Options shown on the home page while Mirror mode is selected; the status card sits above. */
@Composable
fun MirrorSection(starter: Boolean, session: Boolean) {
    val context = LocalContext.current
    val useStarter by HostMode.useStarter.collectAsState()
    val control by MirrorControlService.enabled.collectAsState()
    val capture by MirrorCapture.state.collectAsState()
    val withStarter = starter && useStarter

    AppCard {
        Text(tr("Mirror ke laptop", "Mirror to laptop"), style = MaterialTheme.typography.titleLarge)
        Text(
            tr("Hanya laptop yang Anda percayai yang bisa melihat dan mengendalikannya.", "Only laptops you trust can see and control it."),
            style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted,
        )
        FeatureSwitch(
            tr("Tanpa dialog persetujuan", "Without the consent dialog"),
            if (!starter) tr("Perlu aktivasi (lihat mode Desktop).", "Needs activation (see Desktop mode).") else if (useStarter) tr("Langsung tampil di laptop.", "Shows on the laptop right away.")
            else tr("Android meminta persetujuan setiap sesi.", "Android asks for consent every session."),
            useStarter,
        ) { HostMode.setUseStarter(context, it) }
        if (!withStarter) {
            Text(
                if (control) tr("Kendali dari laptop: aktif.", "Control from the laptop: on.") else
                    tr("Kendali dari laptop: mati. Aktifkan layanan Aksesibilitas; tanpa itu laptop hanya bisa melihat.", "Control from the laptop: off. Turn on the Accessibility service; without it the laptop can only view."),
                style = MaterialTheme.typography.bodyMedium,
            )
            SecondaryAction(if (control) tr("Pengaturan Aksesibilitas", "Accessibility settings") else tr("Aktifkan kendali", "Turn on control")) {
                context.openSettings(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
            }
        }
        if (capture == CaptureState.WAITING_CONSENT || capture == CaptureState.PAUSED) {
            Text(
                if (capture == CaptureState.PAUSED) tr("Berbagi layar berhenti.", "Screen sharing stopped.") else tr("Laptop menunggu persetujuan Anda.", "The laptop is waiting for your approval."),
                style = MaterialTheme.typography.titleMedium,
            )
            PrimaryAction(if (capture == CaptureState.PAUSED) tr("Lanjutkan", "Resume") else tr("Setujui berbagi layar", "Allow screen sharing")) {
                context.startActivity(Intent(context, MirrorConsentActivity::class.java))
            }
        }
    }
}
