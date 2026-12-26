package com.laksa.deskpal.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Own line icons as SVG path data on a 24 x 24 grid, drawn with one stroke weight and no backing tile. */
internal object Icons {
    val Laptop = icon("M5 5h14v11H5z M2 19h20")
    val Tv = icon("M3 5h18v12H3z M8 21h8 M12 17v4")
    val Globe = icon("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z M3 12h18 M12 3c-5 5-5 13 0 18 M12 3c5 5 5 13 0 18")
    val Sound = icon("M4 9v6h4l5 4V5L8 9z M16 9a4 4 0 0 1 0 6 M19 6a8 8 0 0 1 0 12")
    val Copy = icon("M9 9h11v11H9z M15 9V4H4v11h5")
    val Upload = icon("M12 16V4 M7 9l5-5 5 5 M4 20h16")
    val Power = icon("M12 3v8 M7 6a8 8 0 1 0 10 0")
    val Battery = icon("M3 8h15v8H3z M21 11v2 M7 11v2 M11 11v2")
    val Language = icon("M3 6h10 M8 4v2 M11 6c-1 5-4 8-8 10 M5 10c2 3 4 5 7 6 M13 20l4-9 4 9 M14.5 17h5")
    val Search = icon("M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13z M15.5 15.5L20 20")
    val Code = icon("M10 4L8 20 M16 4l-2 16 M5 9h15 M4 15h15")
    val Warning = icon("M12 4L2.5 20h19z M12 10v4 M12 17v.5")
    val Window = icon("M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z")
    val Restart = icon("M4 12a8 8 0 1 0 3-6 M4 4v4h4")
    val Down = icon("M6 9l6 6 6-6")
    val Info = icon("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z M12 11v6 M12 7v.5")
    val Right = icon("M9 6l6 6-6 6")

    /** GitHub mark, path from GitHub Octicons (MIT), used only to link to a GitHub profile. */
    val GitHub: ImageVector = ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 16f, viewportHeight = 16f)
        .addPath(addPathNodes("M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"),
            fill = SolidColor(Color.Black))
        .build()

    private fun icon(path: String): ImageVector =
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f)
            .addPath(addPathNodes(path), stroke = SolidColor(Color.Black), strokeLineWidth = 1.8f,
                strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round)
            .build()
}

/** Decorative: the text next to it carries the meaning. */
@Composable
internal fun LineIcon(icon: ImageVector, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = WorkspacePalette.Teal) {
    Image(rememberVectorPainter(icon), null, modifier.size(size), colorFilter = ColorFilter.tint(tint))
}
