package com.laksa.deskpal.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.laksa.deskpal.R

/** Design tokens shared by every phone screen; the Windows picker uses the same values. */
internal object WorkspacePalette {
    val Paper = Color(0xFFF3F6F5)
    val Panel = Color.White
    val Ink = Color(0xFF10231F)
    val Muted = Color(0xFF5A6B66)
    val Line = Color(0xFFE2E9E6)
    val Teal = Color(0xFF0B7A6A)
    val Forest = Teal
    val Mint = Color(0xFFD9F2EA)
    val Lime = Mint
    val Night = Color(0xFF0C2A25)
    val NightSoft = Color(0xFF14493F)
    val Glow = Color(0xFF7BE0C3)
    val Amber = Color(0xFF8A5300)
    val AmberSoft = Color(0xFFFFEFD2)
    val Danger = Color(0xFFB3261E)
}

/** Spacing steps (docs/design/design-system.md); screens use these, not ad-hoc numbers. */
internal object Space {
    val XS = 4.dp
    val S = 8.dp
    val M = 12.dp
    val L = 16.dp
    val XL = 24.dp
}

/** Corner radii: controls, cards and large surfaces. */
internal object Radius {
    val Small = 10.dp
    val Control = 14.dp
    val Card = 20.dp
    val Large = 28.dp
}

@OptIn(ExperimentalTextApi::class)
private val DisplayFace = FontFamily(Font(R.font.outfit, variationSettings = FontVariation.Settings(FontVariation.weight(600))))
@OptIn(ExperimentalTextApi::class)
private val BodyFace = FontFamily(
    Font(R.font.manrope, weight = FontWeight.Normal, variationSettings = FontVariation.Settings(FontVariation.weight(400))),
    Font(R.font.manrope, weight = FontWeight.SemiBold, variationSettings = FontVariation.Settings(FontVariation.weight(600))),
)
private fun body(size: Int, height: Int = size + 7) = TextStyle(fontFamily = BodyFace, fontSize = size.sp, lineHeight = height.sp)
private fun display(size: Int, height: Int = size + 5) = TextStyle(fontFamily = DisplayFace, fontSize = size.sp, lineHeight = height.sp)

@Composable
internal fun DeskpalTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = lightColorScheme(
            primary = WorkspacePalette.Teal, onPrimary = WorkspacePalette.Panel,
            primaryContainer = WorkspacePalette.Mint, onPrimaryContainer = WorkspacePalette.Ink,
            background = WorkspacePalette.Paper, surface = WorkspacePalette.Paper,
            onSurface = WorkspacePalette.Ink, onBackground = WorkspacePalette.Ink,
            onSurfaceVariant = WorkspacePalette.Muted, outline = WorkspacePalette.Muted,
            outlineVariant = WorkspacePalette.Line, error = WorkspacePalette.Danger,
            surfaceContainerLow = WorkspacePalette.Panel, surfaceContainerHigh = WorkspacePalette.Panel,
            surfaceContainerHighest = WorkspacePalette.Line, secondary = WorkspacePalette.Teal,
            secondaryContainer = WorkspacePalette.Mint, onSecondaryContainer = WorkspacePalette.Ink,
        ),
        typography = Typography(
            displayLarge = display(52), displayMedium = display(44), displaySmall = display(38),
            headlineLarge = display(32), headlineMedium = display(27), headlineSmall = display(23),
            titleLarge = display(20), titleMedium = body(16).copy(fontWeight = FontWeight.SemiBold),
            titleSmall = body(15).copy(fontWeight = FontWeight.SemiBold),
            bodyLarge = body(16), bodyMedium = body(15), bodySmall = body(13),
            labelLarge = body(15).copy(fontWeight = FontWeight.SemiBold), labelMedium = body(13), labelSmall = body(12),
        ),
        shapes = Shapes(
            extraSmall = RoundedCornerShape(Radius.Small), small = RoundedCornerShape(Radius.Small),
            medium = RoundedCornerShape(Radius.Control), large = RoundedCornerShape(Radius.Card),
            extraLarge = RoundedCornerShape(Radius.Large),
        ),
        content = content,
    )
}
