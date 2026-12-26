package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import com.laksa.deskpal.relay.RemoteInternet

/** Settings card for the internet relay (R7): paste the phone code once, then a switch. */
@Composable
fun RemoteInternetSection() {
    val state by RemoteInternet.state.collectAsState()
    var code by remember { mutableStateOf("") }
    var invalid by remember { mutableStateOf(false) }
    AppCard {
        if (state.configured) {
            FeatureSwitch(tr("Remote lewat internet", "Remote over the internet"), tr("Laptop yang sudah dipercaya bisa menyambung dari jaringan lain.", "Trusted laptops can connect from other networks."),
                state.enabled, RemoteInternet::setEnabled)
            Text(state.status, style = MaterialTheme.typography.bodySmall)
            LinkAction(tr("Hapus kode server", "Remove server code")) { RemoteInternet.forget() }
        } else {
            Text(tr("Remote lewat internet", "Remote over the internet"), style = MaterialTheme.typography.titleMedium)
            Text(tr("Tempel kode HP dari server relay Anda. Laptop baru tetap dipasangkan lewat Wi-Fi yang sama.", "Paste the phone code from your relay server. New laptops still pair over the same Wi-Fi."),
                style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
            OutlinedTextField(code, { code = it; invalid = false }, Modifier.fillMaxWidth(), singleLine = true,
                label = { Text(tr("Kode HP", "Phone code")) }, isError = invalid, visualTransformation = PasswordVisualTransformation())
            if (invalid) Text(tr("Kode tidak dikenali. Salin seluruh baris \"deskpal-hp/…\".", "Code not recognised. Copy the whole \"deskpal-hp/…\" line."),
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
            SecondaryAction(tr("Simpan dan nyalakan", "Save and turn on"), onClick = { if (RemoteInternet.save(code)) code = "" else invalid = true })
        }
    }
}
