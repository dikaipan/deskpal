package com.laksa.deskpal.video

import android.content.Context
import android.hardware.display.DisplayManager
import android.media.MediaCodecList
import android.media.MediaFormat
import android.util.Log
import android.view.Display

/**
 * Picks the stream frame rate (Han, 2026-09-28: "the highest the devices allow, with a setting").
 *
 * The client asks for its monitor refresh rate (or a value the user set, e.g. `--fps 60`);
 * the phone never goes above what its own screen refreshes at (the virtual display follows the
 * panel's vsync) nor above what the H.264 encoder supports at the stream size.
 */
object FrameRatePolicy {
    private const val TAG = "DeskpalFrameRate"
    const val DEFAULT_FPS = 60
    private const val MIN_FPS = 24

    /** [requested] = 0 means "no preference" (older clients): [DEFAULT_FPS]. */
    fun choose(context: Context, requested: Int, width: Int, height: Int): Int {
        val phone = phoneMaxRefresh(context)
        val encoder = encoderMaxFps(width, height)
        val wanted = if (requested > 0) requested else DEFAULT_FPS
        val fps = minOf(wanted, phone, encoder).coerceAtLeast(MIN_FPS)
        Log.i(TAG, "fps=$fps (client asked $requested, phone max $phone, encoder max $encoder at ${width}x$height)")
        return fps
    }

    /** Bitrate that keeps quality per frame roughly constant: 8 Mbps at 60 fps, capped at 20 Mbps. */
    /** Over the internet relay the upload is the bottleneck (not yet measured on a real link). */
    fun forLink(bitrate: Int, remote: Boolean): Int = if (remote) minOf(bitrate, 4_000_000) else bitrate

    fun bitrateFor(fps: Int): Int = (8_000_000L * fps / DEFAULT_FPS).coerceIn(4_000_000L, 20_000_000L).toInt()

    private fun phoneMaxRefresh(context: Context): Int = runCatching {
        val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
        display.supportedModes.maxOf { it.refreshRate }.toInt()
    }.getOrDefault(DEFAULT_FPS)

    /** Whether a hardware or software H.264 encoder takes this size at 60 fps. */
    fun canEncode(width: Int, height: Int): Boolean = runCatching {
        MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
            .filter { it.isEncoder && MediaFormat.MIMETYPE_VIDEO_AVC in it.supportedTypes.map(String::lowercase) }
            .any { it.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC).videoCapabilities.areSizeAndRateSupported(width, height, DEFAULT_FPS.toDouble()) }
    }.getOrDefault(false)

    private fun encoderMaxFps(width: Int, height: Int): Int = runCatching {
        MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
            .filter { it.isEncoder && MediaFormat.MIMETYPE_VIDEO_AVC in it.supportedTypes.map(String::lowercase) }
            .mapNotNull { info ->
                val video = info.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC).videoCapabilities
                if (video.isSizeSupported(width, height)) video.getSupportedFrameRatesFor(width, height).upper.toInt() else null
            }
            .maxOrNull() ?: DEFAULT_FPS
    }.getOrDefault(DEFAULT_FPS)
}
