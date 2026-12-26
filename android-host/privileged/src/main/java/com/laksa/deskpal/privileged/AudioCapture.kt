package com.laksa.deskpal.privileged

import android.content.Context
import android.media.AudioRecord
import android.media.AudioTimestamp
import android.os.IBinder
import android.os.ParcelFileDescriptor
import com.laksa.deskpal.privileged.hidden.RemoteSubmix
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicBoolean

/** Capture only. Encoding and all network work remain in the application process. */
internal class AudioCapture(private val context: Context) {
    private var current: Capture? = null
    @Synchronized fun start(token: IBinder): ParcelFileDescriptor {
        current?.close()
        val record = RemoteSubmix.open(context)
        val pipe = try { ParcelFileDescriptor.createPipe() } catch (e: Exception) { record.release(); throw e }
        val capture = Capture(record, pipe[1], token)
        try {
            record.startRecording()
            check(record.recordingState == AudioRecord.RECORDSTATE_RECORDING) { "REMOTE_SUBMIX start rejected" }
            token.linkToDeath(capture.death, 0)
            current = capture
            capture.worker.start()
            return pipe[0]
        } catch (e: Exception) {
            capture.close()
            pipe[0].close()
            throw e
        }
    }
    @Synchronized fun stop(token: IBinder) {
        if (current?.token == token) { current?.close(); current = null }
    }

    private class Capture(private val record: AudioRecord, fd: ParcelFileDescriptor, val token: IBinder) {
        private val running = AtomicBoolean(true)
        private val output = ParcelFileDescriptor.AutoCloseOutputStream(fd)
        val death = IBinder.DeathRecipient { close() }
        val worker = Thread(::loop, "deskpal-audio-capture")
        private fun loop() {
            val data = ByteArray(3840) // 20 ms, 960 frames, PCM16 stereo
            val timestamp = AudioTimestamp()
            var framesRead = 0L
            var fallbackAnchor = 0L
            try {
                while (running.get()) {
                    var offset = 0
                    while (offset < data.size && running.get()) {
                        val read = record.read(data, offset, data.size - offset, AudioRecord.READ_BLOCKING)
                        check(read > 0) { "AudioRecord read failed: $read" }
                        offset += read
                    }
                    if (!running.get()) break
                    val now = System.nanoTime() / 1000
                    if (fallbackAnchor == 0L) fallbackAnchor = now - 20000
                    val pts = if (record.getTimestamp(timestamp, AudioTimestamp.TIMEBASE_MONOTONIC) == AudioRecord.SUCCESS)
                        timestamp.nanoTime / 1000 + (framesRead - timestamp.framePosition) * 1_000_000 / 48000
                    else fallbackAnchor + framesRead * 1_000_000 / 48000
                    framesRead += 960
                    output.write(ByteBuffer.allocate(12).order(ByteOrder.LITTLE_ENDIAN).putLong(pts).putInt(data.size).array())
                    output.write(data)
                }
            } catch (e: Exception) {
                if (running.get()) android.util.Log.w("DeskpalAudioCapture", "capture ended: ${e.message}")
            } finally { close() }
        }
        fun close() {
            if (!running.compareAndSet(true, false)) return
            runCatching { token.unlinkToDeath(death, 0) }
            runCatching { record.stop() }
            runCatching { output.close() }
            // No joining while holding the AudioCapture monitor; release after stop unblocks read.
            runCatching { record.release() }
        }
    }
}
