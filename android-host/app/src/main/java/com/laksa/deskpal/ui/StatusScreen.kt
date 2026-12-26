package com.laksa.deskpal.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.ipc.CapabilityReport

@Composable
internal fun CapabilitySection(r: CapabilityReport) {
    Section("Laporan kemampuan") {
        val rows = listOf(
            "Perangkat" to "${r.manufacturer} ${r.model}",
            "Android" to "${r.release} (API ${r.sdkInt})",
            "Build" to r.buildId,
            "Security patch" to r.securityPatch,
            "Fitur freeform" to yesNo(r.featureFreeformWindowManagement),
            "Aktivitas di layar sekunder" to yesNo(r.featureActivitiesOnSecondaryDisplays),
            "enable_freeform_support" to (r.settingEnableFreeformSupport ?: "—"),
            "force_resizable_activities" to (r.settingForceResizableActivities ?: "—"),
            "force_desktop_mode_on_external_displays" to (r.settingForceDesktopModeOnExternalDisplays ?: "—"),
            "Flag layar virtual TRUSTED/ALWAYS_UNLOCKED" to yesNo(r.vdTrustedFlagsSupported),
            "Flag layar virtual OWN_FOCUS" to yesNo(r.vdOwnFocusSupported),
            "Izin CAPTURE_VIDEO_OUTPUT" to yesNo(r.permCaptureVideoOutput),
            "Izin INJECT_EVENTS" to yesNo(r.permInjectEvents),
            "Izin MANAGE_ACTIVITY_TASKS" to yesNo(r.permManageActivityTasks),
            "Izin WRITE_SECURE_SETTINGS" to yesNo(r.permWriteSecureSettings),
            "Hidden API" to if (r.hiddenApiErrors.isEmpty()) "semua OK" else "${r.hiddenApiErrors.size} gagal",
        )
        rows.forEach { (k, v) ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(k, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                Text(v, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
            }
        }
        r.hiddenApiErrors.forEach { Text(it, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace) }
    }
}

@Composable
internal fun Section(title: String, content: @Composable () -> Unit) {
    Card(Modifier.fillMaxWidth(), shape = RoundedCornerShape(20.dp), colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            content()
        }
    }
}

private fun yesNo(value: Boolean) = if (value) "ya" else "tidak"
