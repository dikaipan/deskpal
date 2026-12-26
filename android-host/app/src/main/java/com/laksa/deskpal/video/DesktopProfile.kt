package com.laksa.deskpal.video

/**
 * Size and density of the desktop's virtual display, derived from the phone itself.
 *
 * The density always equals the phone's own: with a different one, React Native apps measure text
 * with the phone's density and cut it off (seen on I2405, docs/compat.md). The size of everything on
 * the laptop therefore depends on the pixel count: the desktop aims at [TARGET_HEIGHT_DP] dp of
 * height, as far as the encoder can take it.
 */
object DesktopProfile {
    data class Profile(val width: Int, val height: Int, val dpi: Int)

    /** [canEncode] answers whether the H.264 encoder accepts a frame of this size. */
    fun choose(phoneDpi: Int, canEncode: (width: Int, height: Int) -> Boolean): Profile {
        val dpi = phoneDpi.coerceIn(MIN_DPI, MAX_DPI)
        val wanted = dpi * TARGET_HEIGHT_DP / 160
        // The smallest size that reaches the target, else the largest the encoder takes.
        val usable = SIZES.filter { (width, height) -> width <= 1920 || canEncode(width, height) }
        val (width, height) = usable.firstOrNull { it.second >= wanted } ?: usable.last()
        return Profile(width, height, dpi)
    }

    private const val MIN_DPI = 160
    private const val MAX_DPI = 640
    private const val TARGET_HEIGHT_DP = 720
    /** 16:9, smallest first. */
    private val SIZES = listOf(1920 to 1080, 2560 to 1440, 3200 to 1800, 3456 to 1944)

    /**
     * The desktop turned tall: the phone's own screen size, so apps lay out as on the phone, or a
     * smaller copy of it if the encoder cannot do that. Null when none works.
     */
    fun upright(phoneWidth: Int, phoneHeight: Int, canEncode: (Int, Int) -> Boolean): Pair<Int, Int>? =
        listOf(phoneWidth, 1080, 720).filter { it <= phoneWidth }.map { width ->
            (width / 8 * 8) to (phoneHeight.toLong() * width / phoneWidth / 8 * 8).toInt()
        }.firstOrNull { canEncode(it.first, it.second) }
}
