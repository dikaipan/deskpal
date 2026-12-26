package com.laksa.deskpal.debug

import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.View
import com.laksa.deskpal.link.LinkProtocol

/**
 * Moving test pattern shown on the virtual display during M2 recordings and M3 streaming.
 *
 * Runs in the app process, so it also logs, once per second, how many frames it drew and its
 * lifecycle state: that tells whether apps keep running while the phone is locked, which the
 * encoder output alone cannot (the encoder repeats the last frame when nothing changes).
 *
 * The top-left square (PROBE_SIZE px) is the latency-probe target: black by default, flipped
 * black/white on each ProbeBus click. It is drawn last so the moving bar never covers it.
 */
class TestPatternActivity : Activity() {

    private lateinit var view: PatternView
    private val probeTarget: (Int) -> Unit = { view.flipProbe(it) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        view = PatternView(this)
        setContentView(view)
        log("created on display ${display?.displayId}")
    }

    override fun onResume() {
        super.onResume()
        view.lifecycle = "resumed"
        ProbeBus.target = probeTarget
        log("resumed")
    }

    override fun onPause() {
        view.lifecycle = "paused"
        log("paused")
        super.onPause()
    }

    override fun onStop() { view.lifecycle = "stopped"; log("stopped"); super.onStop() }

    override fun onDestroy() {
        if (ProbeBus.target === probeTarget) ProbeBus.target = null
        log("destroyed")
        super.onDestroy()
    }

    private fun log(message: String) = Log.i(TAG, message)

    private class PatternView(context: Context) : View(context) {
        @Volatile var lifecycle = "created"
        private val start = SystemClock.uptimeMillis()
        private var frames = 0L
        private var framesThisSecond = 0
        private var secondStart = start

        private var probeWhite = false
        private var pendingProbe = -1

        private val bar = Paint().apply { color = Color.rgb(255, 196, 0) }
        private val probeBlack = Paint().apply { color = Color.BLACK }
        private val probeWhitePaint = Paint().apply { color = Color.WHITE }
        private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = 64f }
        private val small = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.LTGRAY; textSize = 32f }

        /** Main thread. */
        fun flipProbe(probeId: Int) {
            probeWhite = !probeWhite
            pendingProbe = probeId
            invalidate()
        }

        override fun onDraw(canvas: Canvas) {
            val now = SystemClock.uptimeMillis()
            val t = now - start
            frames++
            framesThisSecond++
            if (now - secondStart >= 1000) {
                Log.i(TAG, "fps=$framesThisSecond state=$lifecycle display=${display?.displayId}")
                framesThisSecond = 0
                secondStart = now
            }

            // Background hue cycles every 6 s; a bar sweeps across every 2 s.
            val hue = (t % 6000) / 6000f * 360f
            canvas.drawColor(Color.HSVToColor(floatArrayOf(hue, 0.5f, 0.35f)))
            val barWidth = width / 12f
            val x = (t % 2000) / 2000f * (width + barWidth) - barWidth
            canvas.drawRect(x, 0f, x + barWidth, height.toFloat(), bar)

            val left = PROBE_SIZE + 48f
            canvas.drawText("Deskpal — frame $frames", left, 120f, text)
            canvas.drawText("t = %.3f s".format(t / 1000.0), left, 200f, text)
            canvas.drawText("${width}x$height  display ${display?.displayId}  $lifecycle", left, 260f, small)

            canvas.drawRect(0f, 0f, PROBE_SIZE, PROBE_SIZE, if (probeWhite) probeWhitePaint else probeBlack)

            if (pendingProbe >= 0) {
                ProbeBus.drawn(pendingProbe, LinkProtocol.hostTimeUs())
                pendingProbe = -1
            }
            postInvalidateOnAnimation()
        }
    }

    companion object {
        private const val TAG = "DeskpalTestPattern"
        const val PROBE_SIZE = 160f
    }
}
