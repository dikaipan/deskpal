package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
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
import androidx.compose.ui.unit.sp
import com.laksa.deskpal.link.PairingDecision
import com.laksa.deskpal.link.PairingManager
import com.laksa.deskpal.link.security.PairingCode

/** "A laptop wants to connect": code, laptop name, Trust / Allow once / Reject (ADR-009). */
class PairingActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            DeskpalTheme {
                val request by PairingManager.pending.collectAsState()
                LaunchedEffect(request) { if (request == null) finish() }
                val r = request ?: return@DeskpalTheme
                Surface(Modifier.fillMaxSize()) {
                    Column(
                        Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(tr("Laptop ingin tersambung", "A laptop wants to connect"), style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center)
                        Text(r.laptopName, style = MaterialTheme.typography.titleMedium, color = WorkspacePalette.Teal)
                        Text(tr("Apakah laptop menampilkan angka yang sama?", "Does the laptop show the same number?"), textAlign = TextAlign.Center)
                        AppCard(color = WorkspacePalette.Mint) {
                            Text(PairingCode.display(r.code), Modifier.fillMaxWidth(), style = MaterialTheme.typography.displayMedium,
                                letterSpacing = 4.sp, textAlign = TextAlign.Center)
                        }
                        Text(
                            tr("Bila angkanya beda, atau Anda tidak sedang menyambungkan laptop, pilih Tolak.", "If the numbers differ, or you are not connecting a laptop, choose Reject."),
                            style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted, textAlign = TextAlign.Center,
                        )
                        PrimaryAction(tr("Sama, percayai laptop ini", "Same, trust this laptop")) { PairingManager.decide(r.id, PairingDecision.TRUST) }
                        SecondaryAction(tr("Sama, sekali ini saja", "Same, just this once")) { PairingManager.decide(r.id, PairingDecision.ONCE) }
                        LinkAction(tr("Tolak", "Reject")) { PairingManager.decide(r.id, PairingDecision.REJECT) }
                    }
                }
            }
        }
    }
}
