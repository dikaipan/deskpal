package com.laksa.deskpal.link

import android.media.MediaCodec
import android.media.MediaFormat
import android.util.Log
import com.laksa.deskpal.video.EncodedSink
import java.io.BufferedOutputStream
import java.io.IOException
import java.net.Socket
import java.nio.ByteBuffer
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** One encoded unit, already framed for the video socket. */
class VideoPacket(val kind: Int, val keyframe: Boolean, val ptsUs: Long, val data: ByteArray) {
    fun header(): ByteArray = LinkProtocol.buffer(LinkProtocol.VIDEO_HEADER_SIZE)
        .put(kind.toByte())
        .put(if (keyframe) LinkProtocol.FLAG_KEYFRAME.toByte() else 0)
        .putShort(0)
        .putInt(data.size)
        .putLong(ptsUs)
        .array()
}

/**
 * Encoder sink for a Deskpal Link session.
 *
 * Keeps a GOP cache (codec config + last keyframe + frames since) because the encoder goes
 * silent on a static screen after ~10 repeated frames (docs/measurements/m2.md, finding 2):
 * a client attaching then would otherwise wait until something on screen moves.
 */
class VideoStream(private val requestKeyframe: () -> Unit) : EncodedSink {

    private val lock = Any()
    private var config: VideoPacket? = null
    private val gop = ArrayList<VideoPacket>()
    private var gopBytes = 0L
    private var sender: Sender? = null

    val framesEncoded = AtomicInteger()
    val bytesSent = AtomicInteger()
    val framesDropped = AtomicInteger()

    override fun onFormat(format: MediaFormat) = Unit

    override fun onFrame(buffer: ByteBuffer, info: MediaCodec.BufferInfo) {
        val bytes = ByteArray(info.size)
        buffer.duplicate().get(bytes)
        val isConfig = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
        val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
        val packet = if (isConfig) {
            VideoPacket(LinkProtocol.KIND_CONFIG, false, 0, bytes)
        } else {
            framesEncoded.incrementAndGet()
            VideoPacket(LinkProtocol.KIND_FRAME, key, info.presentationTimeUs, bytes)
        }
        synchronized(lock) {
            when {
                // A new config (the desktop was turned) makes the cached frames undecodable.
                isConfig -> { config = packet; gop.clear(); gopBytes = 0 }
                key -> { gop.clear(); gopBytes = 0; gop += packet; gopBytes += bytes.size }
                gopBytes < MAX_GOP_BYTES -> { gop += packet; gopBytes += bytes.size }
                // Cache too big to be useful as a start point: force a fresh keyframe.
                else -> requestKeyframe()
            }
            sender?.offer(packet)
        }
    }

    /** Attaches the (single) video client: it first receives the cached config + GOP, then live frames. */
    fun attach(socket: Socket) {
        synchronized(lock) {
            sender?.close()
            val initial = listOfNotNull(config) + gop
            sender = Sender(socket, initial).also { it.start() }
        }
        Log.i(TAG, "video client attached ${socket.remoteSocketAddress}, replaying ${gop.size} cached frames")
    }

    fun close() {
        synchronized(lock) {
            sender?.close()
            sender = null
        }
    }

    private inner class Sender(private val socket: Socket, initial: List<VideoPacket>) {
        private val queue = ArrayBlockingQueue<VideoPacket>(QUEUE_CAPACITY + initial.size)
        @Volatile private var running = true
        /** After an overflow, skip everything until the next keyframe so the decoder never sees a broken reference chain. */
        private var waitingForKeyframe = false
        private val thread = Thread(::run, "deskpal-video-send")

        init {
            initial.forEach { queue.offer(it) }
        }

        fun start() = thread.start()

        /** Called with [lock] held, from the encoder thread: must never block. */
        fun offer(packet: VideoPacket) {
            if (packet.kind == LinkProtocol.KIND_CONFIG) {
                queue.offer(packet)
                return
            }
            if (waitingForKeyframe) {
                if (!packet.keyframe) { framesDropped.incrementAndGet(); return }
                waitingForKeyframe = false
            }
            if (!queue.offer(packet)) {
                framesDropped.incrementAndGet()
                waitingForKeyframe = true
                requestKeyframe()
            }
        }

        private fun run() {
            try {
                val out = BufferedOutputStream(socket.getOutputStream(), 256 * 1024)
                while (running) {
                    val packet = queue.poll(200, TimeUnit.MILLISECONDS) ?: continue
                    out.write(packet.header())
                    out.write(packet.data)
                    // Flush per packet unless more are already waiting: keeps latency low without tiny writes.
                    if (queue.isEmpty()) out.flush()
                    bytesSent.addAndGet(LinkProtocol.VIDEO_HEADER_SIZE + packet.data.size)
                }
            } catch (e: IOException) {
                if (running) Log.i(TAG, "video client gone: ${e.message}")
            } finally {
                runCatching { socket.close() }
            }
        }

        fun close() {
            running = false
            runCatching { socket.close() }
        }
    }

    companion object {
        private const val TAG = "DeskpalVideoStream"
        /** ~1/3 s at 60 fps: beyond that, dropping to the next keyframe beats growing latency. */
        private const val QUEUE_CAPACITY = 20
        private const val MAX_GOP_BYTES = 16L * 1024 * 1024
    }
}
