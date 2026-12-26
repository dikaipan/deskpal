package com.laksa.deskpal.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.platform.LocalContext
import com.laksa.deskpal.tr

/** Counts laptop connections; after a few of them the app asks once in a while for support. */
internal object RatePrompt {
    /** Connections before the first question, and between "Later" and the next one. */
    private const val EVERY = 3

    private fun prefs(context: Context) = context.getSharedPreferences("rate", Context.MODE_PRIVATE)

    fun connected(context: Context) = prefs(context).let { it.edit().putInt("uses", it.getInt("uses", 0) + 1).apply() }

    fun due(context: Context): Boolean = prefs(context).let {
        !it.getBoolean("off", false) && it.getInt("uses", 0) >= it.getInt("askAt", EVERY)
    }

    fun later(context: Context) = prefs(context).let { it.edit().putInt("askAt", it.getInt("uses", 0) + EVERY).apply() }

    fun stop(context: Context) = prefs(context).edit().putBoolean("off", true).apply()
}

/** Shown only while nothing else is going on. */
@Composable
internal fun RateDialog(busy: Boolean) {
    val context = LocalContext.current
    var answered by remember { mutableStateOf(false) }
    if (busy || answered || !RatePrompt.due(context)) return
    val later = { RatePrompt.later(context); answered = true }
    val never = { RatePrompt.stop(context); answered = true }
    Dialog(onDismissRequest = later) {
        Surface(shape = MaterialTheme.shapes.extraLarge, color = WorkspacePalette.Panel) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Box(
                    Modifier.fillMaxWidth()
                        .background(Brush.linearGradient(listOf(WorkspacePalette.Night, WorkspacePalette.NightSoft)))
                        .padding(vertical = Space.XL + Space.S),
                    contentAlignment = Alignment.Center,
                ) { LineIcon(Icons.GitHub, size = 72.dp, tint = WorkspacePalette.Panel) }
                Column(
                    Modifier.padding(Space.XL),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(Space.M),
                ) {
                    Text(tr("Suka Deskpal?", "Enjoying Deskpal?"), style = MaterialTheme.typography.headlineMedium)
                    Text(
                        tr("Dibuat oleh Handika Juliansyah. Kalau Deskpal membantu Anda, dukung di GitHub.",
                            "Made by Handika Juliansyah. If Deskpal helps you, show your support on GitHub."),
                        style = MaterialTheme.typography.bodyMedium, color = WorkspacePalette.Muted, textAlign = TextAlign.Center,
                    )
                    Button(
                        onClick = {
                            never()
                            context.openSettings(Intent(Intent.ACTION_VIEW, Uri.parse(GITHUB_URL)))
                        },
                        modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
                        shape = RoundedCornerShape(Radius.Control),
                        colors = ButtonDefaults.buttonColors(containerColor = WorkspacePalette.Ink),
                    ) {
                        LineIcon(Icons.GitHub, size = 20.dp, tint = WorkspacePalette.Panel)
                        Spacer(Modifier.width(Space.S))
                        Text(tr("Dukung di GitHub", "Support on GitHub"), style = MaterialTheme.typography.labelLarge)
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        TextButton(onClick = never) { Text(tr("Jangan tanya lagi", "Don't ask again"), color = WorkspacePalette.Muted) }
                        TextButton(onClick = later) { Text(tr("Nanti", "Later")) }
                    }
                }
            }
        }
    }
}
