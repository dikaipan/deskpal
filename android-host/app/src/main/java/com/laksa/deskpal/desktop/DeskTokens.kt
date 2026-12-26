package com.laksa.deskpal.desktop

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.widget.TextView
import com.laksa.deskpal.R

/** The dark side of the design system (docs/design/design-system.md), for the Views on the desktop. */
internal object DeskTokens {
    val NIGHT = Color.rgb(12, 42, 37)
    val NIGHT_SOFT = Color.rgb(20, 73, 63)
    val NIGHT_DEEP = Color.rgb(8, 27, 24)
    val GLOW = Color.rgb(123, 224, 195)
    val MINT = Color.rgb(217, 242, 234)
    val DANGER = Color.rgb(255, 150, 140)

    const val RADIUS_SMALL = 10f
    const val RADIUS_CONTROL = 14f
    const val RADIUS_CARD = 20f

    /** Manrope, the body face of the phone screens; the system font if it cannot load. */
    fun applyFont(context: Context, view: TextView, weight: Int) {
        val face = runCatching { context.resources.getFont(R.font.manrope) }.getOrDefault(Typeface.SANS_SERIF)
        view.typeface = face
        view.fontVariationSettings = "'wght' $weight"
    }
}
