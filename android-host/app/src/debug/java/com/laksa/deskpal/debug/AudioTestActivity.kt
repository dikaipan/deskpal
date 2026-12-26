package com.laksa.deskpal.debug

import android.app.Activity
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.PI
import kotlin.math.sin

/** Produces only an original, quiet one-second media tone. No user media or microphone. */
class AudioTestActivity : Activity() {
    private var track: AudioTrack? = null
    private val handler = Handler(Looper.getMainLooper())
    private fun stopTone() { runCatching { track?.stop() }; track?.release(); track = null }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(48,48,48,48) }
        root.addView(TextView(this).apply { text = "Uji audio laptop\nNada sintetis satu detik. Mikrofon tidak digunakan."; textSize = 24f })
        root.addView(Button(this).apply {
            text = "Putar nada uji"
            setOnClickListener {
                stopTone()
                val samples = ShortArray(48000) { i ->
                    val fade = minOf(1.0, i/480.0, (47999-i)/480.0)
                    (1800 * fade * sin(2*PI*660*i/48000)).toInt().toShort()
                }
                track = AudioTrack.Builder()
                    .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                    .setAudioFormat(AudioFormat.Builder().setSampleRate(48000).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                    .setTransferMode(AudioTrack.MODE_STATIC).setBufferSizeInBytes(samples.size*2).build().also {
                        it.write(samples,0,samples.size);it.play()
                    }
                handler.postDelayed({ stopTone() },1300)
                android.util.Log.i("DeskpalAudioTest", "synthetic tone started")
            }
        })
        setContentView(root)
    }
    override fun onDestroy() { handler.removeCallbacksAndMessages(null);stopTone();super.onDestroy() }
}
