package com.laksa.deskpal.video

import android.media.MediaCodec
import android.media.MediaFormat
import android.media.MediaMuxer
import android.util.Log
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.util.Locale

/** Counters for one recording, also written next to the video as `<name>.txt`. */
data class StreamStats(
    val frames: Int = 0,
    val keyframes: Int = 0,
    val bytes: Long = 0,
    val durationUs: Long = 0,
    /** Largest gap between two consecutive frames (stalls show up here). */
    val maxFrameGapUs: Long = 0,
    /** Frames per wall-clock second of the recording, in order. */
    val framesPerSecond: List<Int> = emptyList(),
) {
    val averageFps: Double get() = if (durationUs > 0) (frames - 1) * 1_000_000.0 / durationUs else 0.0
    val averageKbps: Double get() = if (durationUs > 0) bytes * 8_000.0 / durationUs else 0.0
}

/**
 * Debug sink (M2): writes the encoder output as a raw Annex-B `.h264` stream (for ffplay) and,
 * at the same time, as an `.mp4` (MediaMuxer, playable by the Windows Photos / Media Player app).
 */
class StreamRecorder(private val baseFile: File) : EncodedSink {

    val h264File = File(baseFile.path + ".h264")
    val mp4File = File(baseFile.path + ".mp4")
    val statsFile = File(baseFile.path + ".txt")

    private val raw = FileOutputStream(h264File)
    private var muxer: MediaMuxer? = null
    private var track = -1
    private val sample = MediaCodec.BufferInfo()

    private var firstPtsUs = -1L
    private var lastPtsUs = -1L
    private val perSecond = mutableListOf<Int>()

    @Volatile var stats = StreamStats()
        private set

    override fun onFormat(format: MediaFormat) {
        if (muxer != null) return
        muxer = MediaMuxer(mp4File.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4).also {
            track = it.addTrack(format)
            it.start()
        }
    }

    override fun onFrame(buffer: ByteBuffer, info: MediaCodec.BufferInfo) {
        val bytes = ByteArray(info.size)
        buffer.duplicate().get(bytes)
        raw.write(bytes) // codec config (SPS/PPS) included: the raw stream must be self-describing

        if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) return

        if (firstPtsUs < 0) firstPtsUs = info.presentationTimeUs
        val ptsUs = info.presentationTimeUs - firstPtsUs
        muxer?.let {
            sample.set(info.offset, info.size, ptsUs, info.flags)
            it.writeSampleData(track, buffer, sample)
        }

        val second = (ptsUs / 1_000_000).toInt()
        while (perSecond.size <= second) perSecond += 0
        perSecond[second]++

        val gap = if (lastPtsUs >= 0) ptsUs - lastPtsUs else 0
        lastPtsUs = ptsUs
        val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
        stats = stats.copy(
            frames = stats.frames + 1,
            keyframes = stats.keyframes + if (key) 1 else 0,
            bytes = stats.bytes + info.size,
            durationUs = ptsUs,
            maxFrameGapUs = maxOf(stats.maxFrameGapUs, gap),
            framesPerSecond = perSecond.toList(),
        )
    }

    /** Finalizes both files and writes the stats file. [header] lines go at the top of the stats. */
    fun close(header: List<String>) {
        runCatching { raw.close() }
        muxer?.let {
            runCatching { it.stop() }.onFailure { e -> Log.w(TAG, "muxer stop failed (no frames?)", e) }
            it.release()
        }
        muxer = null
        val s = stats
        val lines = header + listOf(
            "frames=${s.frames} keyframes=${s.keyframes}",
            "duration_s=%.2f".format(Locale.US, s.durationUs / 1e6),
            "avg_fps=%.1f".format(Locale.US, s.averageFps),
            "avg_kbps=%.0f".format(Locale.US, s.averageKbps),
            "max_frame_gap_ms=%.1f".format(Locale.US, s.maxFrameGapUs / 1e3),
            "frames_per_second=${s.framesPerSecond.joinToString(",")}",
        )
        statsFile.writeText(lines.joinToString("\n", postfix = "\n"))
        Log.i(TAG, "recording done: ${baseFile.name} " + lines.drop(header.size).joinToString(" "))
    }

    companion object {
        private const val TAG = "DeskpalRecorder"
    }
}
