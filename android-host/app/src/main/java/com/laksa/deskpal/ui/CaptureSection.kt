package com.laksa.deskpal.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.video.CaptureState
import com.laksa.deskpal.video.CaptureTarget
import com.laksa.deskpal.video.StreamStats
import java.util.Locale

/** M2 debug tool: record the virtual display to a file. */
@Composable
fun CaptureSection(
    enabled: Boolean,
    onStart: (CaptureTarget, Boolean) -> Unit,
    onStop: () -> Unit,
    state: CaptureState,
) {
    var target by remember { mutableStateOf(CaptureTarget.TEST_PATTERN) }
    var freeform by remember { mutableStateOf(false) }

    Section("Uji video (M2)") {
        Text("Membuat layar virtual 1920×1080, membuka aplikasi di sana, dan merekamnya 30 detik ke file.")
        CaptureTarget.entries.forEach { t ->
            Row(
                Modifier.selectable(selected = target == t, onClick = { target = t }),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(selected = target == t, onClick = { target = t })
                Text(t.label)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(checked = freeform, onCheckedChange = { freeform = it })
            Text("Jendela freeform")
        }

        when (state) {
            is CaptureState.Recording -> {
                Text("Merekam ${state.target.label} di display ${state.displayId}: ${state.elapsedSec}/${state.durationSec} detik")
                StatsText(state.stats)
                OutlinedButton(onClick = onStop) { Text("Hentikan") }
            }
            else -> {
                Button(onClick = { onStart(target, freeform) }, enabled = enabled) { Text("Rekam 30 detik") }
                if (!enabled) Text("Butuh proses privileged terhubung.", style = MaterialTheme.typography.bodySmall)
            }
        }
        when (state) {
            is CaptureState.Done -> {
                Text("Selesai. File:")
                state.files.forEach { Text(it.path, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace) }
                StatsText(state.stats)
            }
            is CaptureState.Failed -> Text("Gagal: ${state.message}")
            else -> Unit
        }
    }
}

@Composable
private fun StatsText(s: StreamStats) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            String.format(
                Locale.US, "%d frame · %.1f fps · %.0f kbps · jeda maks %.0f ms",
                s.frames, s.averageFps, s.averageKbps, s.maxFrameGapUs / 1000.0,
            ),
            style = MaterialTheme.typography.bodySmall,
            fontFamily = FontFamily.Monospace,
        )
    }
}
