package com.laksa.deskpal.desktop

import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.graphics.drawable.StateListDrawable

/** Small vector-style icons for the taskbar, drawn in code (no third-party icon set, ADR-002). */
internal abstract class IconDrawable : Drawable() {
    protected val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    override fun setAlpha(alpha: Int) { paint.alpha = alpha }
    override fun setColorFilter(colorFilter: ColorFilter?) { paint.colorFilter = colorFilter }
    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}

/** Four rounded tiles in brand colors: the Start button. */
internal class StartIcon : IconDrawable() {
    private val colors = intArrayOf(DeskTokens.GLOW, DeskTokens.MINT, DeskTokens.MINT, DeskTokens.GLOW)
    override fun draw(canvas: Canvas) {
        val b = bounds
        val s = minOf(b.width(), b.height()) * 0.62f
        val gap = s * 0.1f
        val tile = (s - gap) / 2
        val x0 = b.exactCenterX() - s / 2
        val y0 = b.exactCenterY() - s / 2
        for (i in 0..3) {
            paint.color = colors[i]
            val x = x0 + (i % 2) * (tile + gap)
            val y = y0 + (i / 2) * (tile + gap)
            canvas.drawRoundRect(RectF(x, y, x + tile, y + tile), tile * 0.28f, tile * 0.28f, paint)
        }
    }
}

/** Window-grid outline: the "arrange all windows" button. */
internal class TileIcon : IconDrawable() {
    override fun draw(canvas: Canvas) {
        val b = bounds
        val s = minOf(b.width(), b.height()) * 0.52f
        val x0 = b.exactCenterX() - s / 2
        val y0 = b.exactCenterY() - s / 2
        val gap = s * 0.12f
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = s * 0.09f
        val half = (s - gap) / 2
        canvas.drawRoundRect(RectF(x0, y0, x0 + half, y0 + s), s * 0.1f, s * 0.1f, paint)
        canvas.drawRoundRect(RectF(x0 + half + gap, y0, x0 + s, y0 + half), s * 0.1f, s * 0.1f, paint)
        canvas.drawRoundRect(RectF(x0 + half + gap, y0 + half + gap, x0 + s, y0 + s), s * 0.1f, s * 0.1f, paint)
        paint.style = Paint.Style.FILL
    }
}

/** Wi-Fi fan: [bars] 0..3 bars lit, -1 = offline (crossed). */
internal class WifiIcon : IconDrawable() {
    var bars = 3
        set(value) { field = value; invalidateSelf() }

    override fun draw(canvas: Canvas) {
        val b = bounds
        val cx = b.exactCenterX()
        val bottom = b.bottom - b.height() * 0.2f
        val r = b.height() * 0.62f
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = b.height() * 0.1f
        paint.strokeCap = Paint.Cap.ROUND
        for (i in 1..3) {
            paint.alpha = if (bars >= i) 255 else 70
            val ri = r * i / 3f
            canvas.drawArc(RectF(cx - ri, bottom - ri, cx + ri, bottom + ri), 225f, 90f, false, paint)
        }
        paint.style = Paint.Style.FILL
        paint.alpha = if (bars >= 0) 255 else 70
        canvas.drawCircle(cx, bottom, paint.strokeWidth * 0.7f, paint)
        paint.alpha = 255
    }
}

/** Battery outline with fill, [percent] 0..100, [charging] adds a bolt. */
internal class BatteryIcon : IconDrawable() {
    var percent = 100
        set(value) { field = value; invalidateSelf() }
    var charging = false
        set(value) { field = value; invalidateSelf() }

    override fun draw(canvas: Canvas) {
        val b = bounds
        val h = b.height() * 0.46f
        val w = h * 1.9f
        val left = b.exactCenterX() - w / 2
        val top = b.exactCenterY() - h / 2
        val body = RectF(left, top, left + w, top + h)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = h * 0.12f
        canvas.drawRoundRect(body, h * 0.25f, h * 0.25f, paint)
        paint.style = Paint.Style.FILL
        canvas.drawRoundRect(RectF(body.right + h * 0.06f, top + h * 0.3f, body.right + h * 0.18f, top + h * 0.7f), 2f, 2f, paint)
        val inset = h * 0.2f
        val fillW = (w - 2 * inset) * percent.coerceIn(0, 100) / 100f
        paint.color = when {
            charging -> Color.rgb(80, 220, 120)
            percent <= 15 -> Color.rgb(255, 90, 90)
            else -> Color.WHITE
        }
        canvas.drawRoundRect(RectF(left + inset, top + inset, left + inset + fillW, top + h - inset), h * 0.12f, h * 0.12f, paint)
        paint.color = Color.WHITE
        if (charging) {
            val cx = body.centerX()
            val cy = body.centerY()
            val s = h * 0.42f
            val bolt = Path().apply {
                moveTo(cx + s * 0.2f, cy - s); lineTo(cx - s * 0.5f, cy + s * 0.1f); lineTo(cx, cy + s * 0.1f)
                lineTo(cx - s * 0.2f, cy + s); lineTo(cx + s * 0.5f, cy - s * 0.1f); lineTo(cx, cy - s * 0.1f); close()
            }
            paint.color = Color.rgb(20, 24, 32)
            canvas.drawPath(bolt, paint)
            paint.color = Color.WHITE
        }
    }
}

/** Rounded background that lights up under the mouse (hover) and when pressed. */
internal fun hoverBackground(radius: Float, selected: Boolean = false): Drawable {
    fun shape(alpha: Int) = GradientDrawable().apply { cornerRadius = radius; setColor(Color.argb(alpha, 255, 255, 255)) }
    val states = StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_hovered), shape(if (selected) 60 else 36))
        addState(intArrayOf(), shape(if (selected) 40 else 0))
    }
    return RippleDrawable(ColorStateList.valueOf(Color.argb(50, 255, 255, 255)), states, shape(255))
}
