package com.laksa.deskpal.video

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Bundle
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer

data class VideoConfig(
    val width: Int = 1920,
    val height: Int = 1080,
    val maxFps: Int = 60,
    val bitrate: Int = 8_000_000,
    /** Seconds between automatic keyframes. The stream also requests one on demand. */
    val keyframeIntervalSec: Int = 2,
    /** Re-encode the last frame after this long without changes, so a static screen still produces frames. */
    val repeatFrameAfterUs: Long = 100_000,
    /** KEY_LOW_LATENCY (API 30+); switchable to measure its effect. */
    val lowLatency: Boolean = true,
    /** Let the encoder drop frames above [maxFps] (KEY_MAX_FPS_TO_ENCODER). */
    val limitFpsInEncoder: Boolean = true,
)

/** Receives encoder output on the encoder thread. Buffers are only valid during the call. */
interface EncodedSink {
    fun onFormat(format: MediaFormat)
    fun onFrame(buffer: ByteBuffer, info: MediaCodec.BufferInfo)
}

/**
 * H.264 hardware encoder fed by an input Surface (PLAN §5.3).
 *
 * The Surface from [start] is handed to the privileged process, which renders the virtual
 * display into it (PLAN §3.2-A). Output is drained on a dedicated thread and passed to [sink].
 */
class VideoEncoder(private val config: VideoConfig, private val sink: EncodedSink) {

    private var codec: MediaCodec? = null
    private var thread: Thread? = null
    @Volatile private var running = false

    /** Encoder name and the settings it accepted, for logs and measurements. */
    var description: String = ""
        private set

    fun start(): Surface {
        check(codec == null) { "already started" }
        val codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        val highProfile = supportsHighProfile(codec)
        try {
            codec.configure(buildFormat(highProfile), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        } catch (e: Exception) {
            if (!highProfile) {
                codec.release()
                throw e
            }
            Log.w(TAG, "High profile rejected, falling back to encoder default", e)
            codec.reset()
            codec.configure(buildFormat(highProfile = false), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        }
        val surface = codec.createInputSurface()
        codec.start()
        this.codec = codec
        description = "${codec.name} ${config.width}x${config.height} ${config.maxFps}fps " +
            "${config.bitrate / 1_000_000}Mbps ${if (highProfile) "High" else "default profile"} " +
            "VBR (CBR supported: ${supportsCbr(codec)}) lowLatency=${config.lowLatency} " +
            "fpsCap=${config.limitFpsInEncoder} repeatAfterUs=${config.repeatFrameAfterUs}"
        Log.i(TAG, "started: $description")

        running = true
        thread = Thread({ drain(codec) }, "deskpal-encoder").apply {
            priority = Thread.MAX_PRIORITY
            start()
        }
        return surface
    }

    /** Asks for an IDR frame as soon as possible (new client, lost packets). */
    fun requestKeyframe() {
        codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) })
    }
    fun setBitrate(bitrate: Int) {
        codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, bitrate) })
    }

    /** Stops encoding. Call after the virtual display rendering into our surface is gone. */
    fun stop() {
        val codec = codec ?: return
        runCatching { codec.signalEndOfInputStream() }
        thread?.join(1000)
        running = false
        thread?.join(1000)
        thread = null
        runCatching { codec.stop() }
        codec.release()
        this.codec = null
        Log.i(TAG, "stopped")
    }

    private fun drain(codec: MediaCodec) {
        val info = MediaCodec.BufferInfo()
        try {
            while (running) {
                val index = codec.dequeueOutputBuffer(info, 100_000)
                when {
                    index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> sink.onFormat(codec.outputFormat)
                    index >= 0 -> {
                        val eos = info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0
                        if (info.size > 0) {
                            val buffer = codec.getOutputBuffer(index)!!
                            buffer.position(info.offset).limit(info.offset + info.size)
                            sink.onFrame(buffer, info)
                        }
                        codec.releaseOutputBuffer(index, false)
                        if (eos) break
                    }
                }
            }
        } catch (e: IllegalStateException) {
            // Codec released while dequeueing during shutdown.
            if (running) Log.e(TAG, "encoder failed", e)
        }
    }

    private fun buildFormat(highProfile: Boolean): MediaFormat =
        MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, config.width, config.height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, config.bitrate)
            setInteger(MediaFormat.KEY_FRAME_RATE, config.maxFps)
            if (config.limitFpsInEncoder) setFloat(MediaFormat.KEY_MAX_FPS_TO_ENCODER, config.maxFps.toFloat())
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, config.keyframeIntervalSec)
            setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, config.repeatFrameAfterUs)
            setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
            if (config.lowLatency) setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
            setInteger(MediaFormat.KEY_PRIORITY, 0) // 0 = realtime
            if (highProfile) {
                setInteger(MediaFormat.KEY_PROFILE, MediaCodecInfo.CodecProfileLevel.AVCProfileHigh)
                // Level 4.2 covers 1080p60; larger frames or above 60 fps need level 5.2.
                setInteger(
                    MediaFormat.KEY_LEVEL,
                    if (config.maxFps > 60 || config.width * config.height > 1920 * 1088) MediaCodecInfo.CodecProfileLevel.AVCLevel52 else MediaCodecInfo.CodecProfileLevel.AVCLevel42,
                )
            }
        }

    private fun capabilities(codec: MediaCodec) =
        codec.codecInfo.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC)

    private fun supportsHighProfile(codec: MediaCodec): Boolean =
        capabilities(codec).profileLevels.any {
            it.profile == MediaCodecInfo.CodecProfileLevel.AVCProfileHigh &&
                it.level >= MediaCodecInfo.CodecProfileLevel.AVCLevel42
        }

    private fun supportsCbr(codec: MediaCodec): Boolean =
        capabilities(codec).encoderCapabilities
            ?.isBitrateModeSupported(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR) == true

    companion object {
        private const val TAG = "DeskpalEncoder"
    }
}
