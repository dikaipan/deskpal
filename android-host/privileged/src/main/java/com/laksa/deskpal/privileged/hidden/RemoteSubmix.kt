package com.laksa.deskpal.privileged.hidden

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import com.laksa.deskpal.privileged.ShellContext

/** Runtime API detection; context attribution must belong to shell, never the host application. */
internal object RemoteSubmix {
    fun open(context: Context): AudioRecord {
        // A ContextImpl made from ActivityThread's system context can keep opPackageName
        // "android" even after createPackageContext(shell). AudioRecord consumes attribution,
        // not just packageName; uid 2000 must be attributed to its actual shell package.
        val shell = ShellContext(context.createPackageContext("com.android.shell", 0))
        val format = AudioFormat.Builder().setSampleRate(48000).setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT).build()
        val minimum = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_STEREO, AudioFormat.ENCODING_PCM_16BIT)
        check(minimum > 0) { "PCM stereo 48 kHz capture unsupported" }
        val bufferBytes = maxOf(minimum * 2, 3840 * 4)
        val builder = AudioRecord.Builder().setAudioSource(8).setAudioFormat(format).setBufferSizeInBytes(bufferBytes)
        val contextMethod = builder.javaClass.methods.firstOrNull {
            it.name == "setContext" && it.parameterTypes.contentEquals(arrayOf(Context::class.java))
        }
        val record = if (contextMethod != null) {
            contextMethod.invoke(builder, shell)
            builder.build()
        } else {
            val attributesBuilder = AudioAttributes.Builder()
            attributesBuilder.javaClass.getMethod("setInternalCapturePreset", Int::class.javaPrimitiveType)
                .invoke(attributesBuilder, 8) // REMOTE_SUBMIX, hidden source
            val attributes = attributesBuilder.build()
            val prefix = arrayOf(AudioAttributes::class.java, AudioFormat::class.java,
                Int::class.javaPrimitiveType, Int::class.javaPrimitiveType, Context::class.java)
            var result: AudioRecord? = null
            for (extra in 0..2) {
                val types = prefix.toList() + List(extra) { Int::class.javaPrimitiveType }
                val constructor = runCatching { AudioRecord::class.java.getDeclaredConstructor(*types.toTypedArray()) }.getOrNull() ?: continue
                constructor.isAccessible = true
                val args = mutableListOf<Any?>(attributes, format, bufferBytes, 0, shell)
                repeat(extra) { args.add(0) }
                result = constructor.newInstance(*args.toTypedArray())
                break
            }
            result ?: throw IllegalStateException("AudioRecord shell context API unsupported on API ${android.os.Build.VERSION.SDK_INT}")
        }
        if (record.state != AudioRecord.STATE_INITIALIZED) {
            record.release()
            error("REMOTE_SUBMIX AudioRecord not initialized")
        }
        return record
    }
}
