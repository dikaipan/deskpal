package com.laksa.deskpal.mirror

import com.laksa.deskpal.link.LinkProtocol

/**
 * Pure geometry and text rules of Mirror mode (checked by R6Checks).
 *
 * The video keeps one size for the whole session (the protocol announces it once). When the phone
 * rotates, Android letterboxes the screen inside that frame; [toScreen] undoes exactly that.
 */
object MirrorMapping {
    /** Mirror or desktop for a new session: the laptop's request (HELLO flags) wins over the phone's choice. */
    fun wantsMirror(helloFlags: Int, chosenMirror: Boolean): Boolean = when {
        helloFlags and LinkProtocol.HELLO_FLAG_DESKTOP != 0 -> false
        helloFlags and LinkProtocol.HELLO_FLAG_MIRROR != 0 -> true
        else -> chosenMirror
    }


    /** Video size for a screen: same shape, long side at most [maxLong], both sides multiples of 16. */
    fun videoSize(screenWidth: Int, screenHeight: Int, maxLong: Int = 1920): Pair<Int, Int> {
        val scale = minOf(1f, maxLong.toFloat() / maxOf(screenWidth, screenHeight))
        fun side(value: Int) = maxOf(64, (value * scale).toInt() / 16 * 16)
        return side(screenWidth) to side(screenHeight)
    }

    class Point(val x: Float, val y: Float, /** false: the pointer is on a black bar. */ val inside: Boolean)

    /** Video pixel → pixel of the screen as it is rotated now; points on the bars are clamped. */
    fun toScreen(x: Float, y: Float, videoWidth: Int, videoHeight: Int, screenWidth: Int, screenHeight: Int): Point {
        val scale = minOf(videoWidth.toFloat() / screenWidth, videoHeight.toFloat() / screenHeight)
        val sx = (x - (videoWidth - screenWidth * scale) / 2) / scale
        val sy = (y - (videoHeight - screenHeight * scale) / 2) / scale
        return Point(
            sx.coerceIn(0f, screenWidth - 1f),
            sy.coerceIn(0f, screenHeight - 1f),
            sx >= 0f && sy >= 0f && sx < screenWidth && sy < screenHeight,
        )
    }

    /**
     * New content and cursor of a text field after typing [insert] over the selection.
     * [delete]: -1 = Backspace, 1 = Delete; used with an empty [insert]. Selection -1 means the end.
     */
    fun editText(text: String, selectionStart: Int, selectionEnd: Int, insert: String, delete: Int = 0): Pair<String, Int> {
        var start = if (selectionStart < 0) text.length else selectionStart.coerceAtMost(text.length)
        var end = if (selectionEnd < 0) text.length else selectionEnd.coerceAtMost(text.length)
        if (start > end) start = end.also { end = start }
        if (start == end && delete < 0 && start > 0) start -= Character.charCount(text.codePointBefore(start))
        if (start == end && delete > 0 && end < text.length) end += Character.charCount(text.codePointAt(end))
        return (text.substring(0, start) + insert + text.substring(end)) to (start + insert.length)
    }
}
