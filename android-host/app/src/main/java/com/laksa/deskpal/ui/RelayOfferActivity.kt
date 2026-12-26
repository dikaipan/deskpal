package com.laksa.deskpal.ui

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.relay.RelayOffer
import com.laksa.deskpal.tr

/** "A trusted laptop wants to turn on remote over the internet": Allow or No (ADR-025). */
class RelayOfferActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            DeskpalTheme {
                val request by RelayOffer.pending.collectAsState()
                LaunchedEffect(request) { if (request == null) finish() }
                val r = request ?: return@DeskpalTheme
                Surface(Modifier.fillMaxSize()) {
                    Column(
                        Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(tr("Izinkan remote lewat internet?", "Allow remote over the internet?"), style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center)
                        Text(r.laptop, style = MaterialTheme.typography.titleMedium, color = WorkspacePalette.Teal)
                        Text(tr("Laptop yang sudah dipercaya akan bisa menyambung ke HP ini dari jaringan lain, lewat server:",
                            "Trusted laptops will be able to connect to this phone from other networks, through the server:"), textAlign = TextAlign.Center)
                        AppCard(color = WorkspacePalette.Mint) {
                            Text(r.server, Modifier.fillMaxWidth(), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
                        }
                        Text(tr("Bila Anda tidak membuka undangan di laptop itu, pilih Jangan.", "If you did not open an invitation on that laptop, choose No."),
                            style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted, textAlign = TextAlign.Center)
                        PrimaryAction(tr("Izinkan", "Allow")) { RelayOffer.decide(r, true) }
                        LinkAction(tr("Jangan", "No")) { RelayOffer.decide(r, false) }
                    }
                }
            }
        }
    }
}
