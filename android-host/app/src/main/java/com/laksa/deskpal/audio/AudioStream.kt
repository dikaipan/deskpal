package com.laksa.deskpal.audio

import com.laksa.deskpal.tr
import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Binder
import android.os.IBinder
import android.os.ParcelFileDescriptor
import com.laksa.deskpal.ipc.IPrivilegedService
import java.io.DataInputStream
import java.io.OutputStream
import java.net.Socket
import java.net.SocketTimeoutException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicBoolean

/** App-process encoder and network sender. Capture exists only while this socket is attached. */
class AudioStream(private val service: IPrivilegedService) {
    private val busy = AtomicBoolean(false)
    private val lock = Any()
    @Volatile private var closed = false
    private var socket: Socket? = null
    private var pipe: ParcelFileDescriptor? = null
    private var token: IBinder? = null

    fun attach(connection: Socket) {
        if (!busy.compareAndSet(false, true)) { connection.close(); return }
        val lifetime = Binder()
        var codec: MediaCodec? = null
        var watcher: Thread? = null
        try {
            synchronized(lock) {
                check(!closed) { "Sesi telah berakhir" }
                check(AudioState.allowed.value) { "Audio dinonaktifkan di HP" }
                socket = connection
                token = lifetime
            }
            AudioState.status(tr("Menyiapkan audio ke laptop", "Preparing audio to the laptop"))
            val output = connection.getOutputStream()
            codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
            val format = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_OPUS, 48000, 2).apply {
                setInteger(MediaFormat.KEY_BIT_RATE, 128000)
                setInteger(MediaFormat.KEY_PCM_ENCODING, android.media.AudioFormat.ENCODING_PCM_16BIT)
                setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, AudioWire.PCM_FRAME_BYTES)
            }
            codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec.start()
            check(!closed && AudioState.allowed.value) { "Audio dinonaktifkan" }
            val descriptor = service.startAudioCapture(lifetime)
            synchronized(lock) {
                pipe = descriptor
                if (closed) descriptor.close()
            }
            watcher = Thread({
                try {
                    // The audio socket is otherwise host→client only. Reading detects peer FIN even
                    // if AudioRecord or a network write has stalled; timeout also checks the HP switch.
                    connection.soTimeout = 200
                    val peer = connection.getInputStream()
                    while (!closed && AudioState.allowed.value && !connection.isClosed) {
                        try {
                            check(peer.read() == -1) { "Unexpected audio client payload" }
                            break
                        } catch (_: SocketTimeoutException) { }
                    }
                } catch (_: Exception) { }
                finally {
                    runCatching { service.stopAudioCapture(lifetime) }
                    runCatching { descriptor.close() }
                    runCatching { connection.close() }
                }
            }, "deskpal-audio-policy").apply { start() }
            val encoder = codec
            val info = MediaCodec.BufferInfo()
            var configured = false
            fun configure(csd: ByteArray) {
                if (!configured) {
                    packet(output, 1, 0, AudioWire.config(AudioWire.opusHead(csd)))
                    configured = true
                }
            }
            fun drain() {
                while (true) {
                    when (val index = encoder.dequeueOutputBuffer(info, 0)) {
                        MediaCodec.INFO_TRY_AGAIN_LATER -> return
                        MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                            encoder.outputFormat.getByteBuffer("csd-0")?.duplicate()?.let {
                                require(it.remaining() <= AudioWire.MAX_PACKET)
                                configure(ByteArray(it.remaining()).also(it::get))
                            }
                        }
                        else -> if (index >= 0) {
                            try {
                                if (info.size > 0) {
                                    require(info.size <= AudioWire.MAX_PACKET)
                                    val buffer = requireNotNull(encoder.getOutputBuffer(index)).duplicate()
                                    buffer.position(info.offset); buffer.limit(info.offset + info.size)
                                    val bytes = ByteArray(info.size).also(buffer::get)
                                    if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) configure(bytes)
                                    else {
                                        check(configured) { "Encoder Opus tidak mengirim identification header" }
                                        packet(output, 2, info.presentationTimeUs.coerceAtLeast(0), bytes)
                                        AudioState.status(tr("Audio ke laptop aktif (Opus 48 kHz stereo)", "Audio to laptop on (Opus 48 kHz stereo)"))
                                    }
                                }
                            } finally { encoder.releaseOutputBuffer(index, false) }
                        }
                    }
                }
            }
            ParcelFileDescriptor.AutoCloseInputStream(descriptor).use { raw ->
                val input = DataInputStream(raw)
                val header = ByteArray(12)
                val data = ByteArray(AudioWire.PCM_FRAME_BYTES)
                while (!closed && AudioState.allowed.value && !connection.isClosed) {
                    input.readFully(header)
                    val h = ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN)
                    val pts = h.long
                    check(h.int == data.size && pts >= 0) { "Frame PCM tidak valid" }
                    input.readFully(data)
                    drain()
                    // Encoder bisa sibuk lebih dari 10 ms (mis. HP terbebani); baru menyerah setelah +-2 detik.
                    var index = encoder.dequeueInputBuffer(10000)
                    var retries = 0
                    while (index < 0 && retries++ < 200 && !closed) {
                        drain()
                        index = encoder.dequeueInputBuffer(10000)
                    }
                    if (closed) break
                    check(index >= 0) { "Encoder Opus tidak menerima PCM" }
                    val buffer = requireNotNull(encoder.getInputBuffer(index))
                    buffer.clear(); buffer.put(data)
                    encoder.queueInputBuffer(index, 0, data.size, pts, 0)
                    drain()
                }
            }
        } catch (e: Exception) {
            val reason = tr("Audio tidak tersedia: ${e.message.orEmpty().take(180)}", "Audio unavailable: ${e.message.orEmpty().take(180)}")
            if (!closed) {
                AudioState.status(reason)
                runCatching { packet(connection.getOutputStream(), 3, 0, reason.toByteArray(Charsets.UTF_8)) }
            }
        } finally {
            watcher?.interrupt()
            runCatching { service.stopAudioCapture(lifetime) }
            synchronized(lock) {
                runCatching { pipe?.close() }
                pipe = null; token = null; socket = null
            }
            runCatching { codec?.stop() }
            runCatching { codec?.release() }
            runCatching { connection.close() }
            busy.set(false)
        }
    }

    fun close() {
        closed = true
        synchronized(lock) {
            token?.let { runCatching { service.stopAudioCapture(it) } }
            runCatching { pipe?.close() }
            runCatching { socket?.close() }
        }
        AudioState.status(tr("Audio: sesi berakhir", "Audio: session ended"))
    }

    private fun packet(output: OutputStream, kind: Int, ptsUs: Long, data: ByteArray) {
        output.write(AudioWire.header(kind, data.size, ptsUs))
        output.write(data)
        output.flush()
    }
}
