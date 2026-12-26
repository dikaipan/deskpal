package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Opens a system screen; ROMs that lack it get a plain instruction instead of a crash. */
internal fun Context.openSettings(intent: Intent) {
    runCatching { startActivity(intent) }.onFailure {
        Toast.makeText(this, tr("Halaman itu tidak bisa dibuka. Cari lewat Pengaturan HP.", "That page could not open. Find it in the phone's Settings."), Toast.LENGTH_LONG).show()
    }
}

@Composable
internal fun Eyebrow(text: String) {
    Text(text, style = MaterialTheme.typography.titleSmall, color = WorkspacePalette.Muted)
}

@Composable
internal fun AppCard(
    modifier: Modifier = Modifier,
    color: androidx.compose.ui.graphics.Color = WorkspacePalette.Panel,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(modifier.fillMaxWidth(), MaterialTheme.shapes.large, color,
        border = BorderStroke(1.dp, WorkspacePalette.Line)) {
        Column(Modifier.animateContentSize().padding(Space.XL - Space.XS), verticalArrangement = Arrangement.spacedBy(Space.M), content = content)
    }
}

private val ButtonShape = RoundedCornerShape(Radius.Control)

@Composable
internal fun PrimaryAction(text: String, enabled: Boolean = true, onClick: () -> Unit) {
    Button(onClick, Modifier.fillMaxWidth().heightIn(min = 52.dp), enabled, shape = ButtonShape,
        elevation = ButtonDefaults.buttonElevation(defaultElevation = 2.dp, pressedElevation = 0.dp),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 14.dp)) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge)
        LineIcon(Icons.Right, size = 20.dp, tint = LocalContentColor.current)
    }
}

@Composable
internal fun SecondaryAction(text: String, enabled: Boolean = true, onClick: () -> Unit) {
    OutlinedButton(onClick, Modifier.fillMaxWidth().heightIn(min = 52.dp), enabled, shape = ButtonShape,
        border = BorderStroke(1.dp, if (enabled) WorkspacePalette.Teal.copy(alpha = .45f) else WorkspacePalette.Line),
        colors = ButtonDefaults.outlinedButtonColors(containerColor = WorkspacePalette.Panel, contentColor = WorkspacePalette.Teal),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 12.dp)) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.labelLarge)
        LineIcon(Icons.Right, size = 20.dp, tint = LocalContentColor.current)
    }
}

/** Two-way choice drawn as one rounded track with a solid selected half. */
@Composable
internal fun Segmented(options: List<String>, selected: Int, enabled: Boolean, onSelect: (Int) -> Unit) {
    Surface(Modifier.fillMaxWidth(), ButtonShape, WorkspacePalette.Panel, border = BorderStroke(1.dp, WorkspacePalette.Line)) {
        Row(Modifier.padding(4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            options.forEachIndexed { index, label ->
                val on = index == selected
                Box(Modifier.weight(1f).heightIn(min = 44.dp).clip(RoundedCornerShape(Radius.Small))
                    .background(if (on) WorkspacePalette.Teal else WorkspacePalette.Panel)
                    .selectable(on, enabled = enabled, role = Role.RadioButton) { onSelect(index) },
                    contentAlignment = Alignment.Center) {
                    Text(label, style = MaterialTheme.typography.labelLarge,
                        color = if (on) WorkspacePalette.Panel else WorkspacePalette.Muted)
                }
            }
        }
    }
}

/** Half-width switch tile for the two things people change most often. */
@Composable
internal fun QuickToggle(modifier: Modifier, title: String, checked: Boolean, change: (Boolean) -> Unit) {
    Surface(modifier.clip(MaterialTheme.shapes.large).toggleable(checked, role = Role.Switch, onValueChange = change),
        MaterialTheme.shapes.large, if (checked) WorkspacePalette.Mint else WorkspacePalette.Panel,
        border = BorderStroke(1.dp, if (checked) WorkspacePalette.Teal.copy(alpha = .35f) else WorkspacePalette.Line)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Switch(checked, null)
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(if (checked) tr("Menyala", "On") else tr("Mati", "Off"), style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
        }
    }
}

@Composable
internal fun LinkAction(text: String, onClick: () -> Unit) {
    TextButton(onClick, Modifier.fillMaxWidth()) { Text(text, textAlign = TextAlign.Center) }
}

/** The one thing the person should know right now, with the matching action underneath. */
@Composable
internal fun StatusHero(symbol: String, title: String, message: String, attention: Boolean = false) {
    Column(
        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge)
            .background(Brush.linearGradient(listOf(WorkspacePalette.Night, WorkspacePalette.NightSoft)))
            .padding(horizontal = 24.dp, vertical = 30.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        LinkIllustration(symbol, if (attention) WorkspacePalette.AmberSoft else WorkspacePalette.Glow, linked = !attention)
        Text(title, style = MaterialTheme.typography.headlineMedium, color = WorkspacePalette.Panel, textAlign = TextAlign.Center)
        Text(message, style = MaterialTheme.typography.bodyMedium, color = WorkspacePalette.Mint, textAlign = TextAlign.Center)
    }
}

/** A phone, a laptop and the wireless link between them; the badge carries the state. */
@Composable
private fun LinkIllustration(symbol: String, accent: Color, linked: Boolean) {
    // Data flows from the phone to the laptop when linked; the badge breathes while something is needed.
    // Compose follows the system animation scale, so "Remove animations" stops both.
    val motion = rememberInfiniteTransition(label = "link")
    val flow by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(1800, easing = LinearEasing)), label = "flow")
    val pulse by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(2200, easing = LinearOutSlowInEasing)), label = "pulse")
    // Laid out on a 240 x 96 grid around (120, 48): the link and the badge are centred under the
    // title, and both devices are centred on the link with the same 8-unit gap.
    Canvas(Modifier.width(240.dp).height(96.dp)) {
        val u = size.width / 240f
        fun at(x: Float, y: Float) = Offset(x * u, y * u)
        val line = Stroke(2.5f * u, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val soft = accent.copy(alpha = .16f)
        fun box(x: Float, y: Float, w: Float, h: Float, r: Float) {
            drawRoundRect(soft, at(x, y), Size(w * u, h * u), CornerRadius(r * u))
            drawRoundRect(accent, at(x, y), Size(w * u, h * u), CornerRadius(r * u), style = line)
        }
        fun stroke(x1: Float, y1: Float, x2: Float, y2: Float, color: Color = accent) =
            drawLine(color, at(x1, y1), at(x2, y2), 2.5f * u, StrokeCap.Round)

        box(20f, 11f, 46f, 74f, 10f) // phone, centred vertically
        stroke(37f, 76f, 49f, 76f)
        box(178f, 24f, 52f, 40f, 6f) // laptop screen and base, together centred vertically
        stroke(174f, 72f, 234f, 72f)

        // Not linked yet: the dashes march towards the laptop.
        val dash = if (linked) null else PathEffect.dashPathEffect(floatArrayOf(5 * u, 7 * u), (1 - flow) * 24 * u)
        drawLine(accent.copy(alpha = if (linked) .35f else .7f), at(74f, 48f), at(166f, 48f), 2.5f * u, StrokeCap.Round, dash)
        // Dots start and end exactly on the line's ends, fading there; the badge covers the middle.
        if (linked) repeat(4) { i ->
            val t = (flow + i / 4f) % 1f
            drawCircle(accent.copy(alpha = (minOf(t, 1f - t) * 8f).coerceIn(0f, 1f)), 3f * u, at(74f + 92f * t, 48f))
        }

        drawCircle(accent.copy(alpha = .45f * (1 - pulse)), (20 + 12 * pulse) * u, at(120f, 48f))
        drawCircle(accent, 20f * u, at(120f, 48f))
        // The state mark is drawn, not typed: text glyphs sit off-centre in a circle.
        val ink = WorkspacePalette.Night
        val mark = 3f * u
        when (symbol) {
            "✓" -> {
                drawLine(ink, at(112f, 48.5f), at(117.5f, 54f), mark, StrokeCap.Round)
                drawLine(ink, at(117.5f, 54f), at(128f, 42.5f), mark, StrokeCap.Round)
            }
            "!" -> {
                drawLine(ink, at(120f, 39.5f), at(120f, 50f), mark, StrokeCap.Round)
                drawCircle(ink, 1.8f * u, at(120f, 56.5f))
            }
            else -> for (x in listOf(112f, 120f, 128f)) drawCircle(ink, 2.2f * u, at(x, 48f))
        }
    }
}

/** Numbered instructions; one action per line. */
@Composable
internal fun Steps(vararg steps: String) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        steps.forEachIndexed { index, step ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("${index + 1}.", Modifier.width(20.dp), style = MaterialTheme.typography.labelLarge, color = WorkspacePalette.Teal)
                Text(step, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}

/** A problem title that opens into what to do about it. */
@Composable
internal fun Topic(title: String, content: @Composable ColumnScope.() -> Unit) {
    var open by rememberSaveable(title) { mutableStateOf(false) }
    AppCard {
        Row(Modifier.fillMaxWidth().clickable { open = !open }.semantics { contentDescription = title },
            verticalAlignment = Alignment.CenterVertically) {
            Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            LineIcon(if (open) Icons.Down else Icons.Right, size = 20.dp, tint = WorkspacePalette.Muted)
        }
        if (open) content()
    }
}

@Composable
internal fun FeatureSwitch(title: String, description: String, checked: Boolean, change: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(description, style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted)
        }
        Switch(checked, change, modifier = Modifier.semantics { contentDescription = title })
    }
}
