package com.laksa.deskpal.debug

import android.app.Activity
import android.content.ClipboardManager
import android.graphics.Color
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView

/**
 * M4 input check target: a plain EditText plus a pad that logs every mouse event it gets.
 * Opened on the virtual display with `--launch com.laksa.deskpal/.debug.InputTestActivity`.
 * Log tag DeskpalInputTest: key events, mouse actions/buttons/scroll, text changes, clipboard access.
 */
class InputTestActivity : Activity() {

    private lateinit var status: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.WHITE)
            setPadding(48, 48, 48, 48)
        }
        status = TextView(this).apply {
            textSize = 16f
            setTextColor(Color.DKGRAY)
            text = "display ${display?.displayId}"
        }
        val edit = EditText(this).apply {
            textSize = 22f
            setTextColor(Color.BLACK)
            hint = "Ketik di sini"
            minLines = 4
            addTextChangedListener(object : android.text.TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
                override fun afterTextChanged(s: android.text.Editable?) {
                    log("text=\"$s\"")
                }
            })
        }
        val pad = object : View(this) {
            override fun onGenericMotionEvent(event: MotionEvent): Boolean {
                report(event)
                return true
            }

            override fun onTouchEvent(event: MotionEvent): Boolean {
                report(event)
                return true
            }
        }.apply { setBackgroundColor(Color.rgb(220, 230, 245)) }
        root.addView(status)
        root.addView(edit, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        root.addView(pad, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        edit.requestFocus()
    }

    private var moves = 0
    private var moveLagSumMs = 0L
    private var moveLagMaxMs = 0L

    private fun report(event: MotionEvent) {
        // lag = injection (event time, set by LinkInput) -> delivered to this window, same clock.
        val lag = SystemClock.uptimeMillis() - event.eventTime
        if (event.actionMasked == MotionEvent.ACTION_HOVER_MOVE || event.actionMasked == MotionEvent.ACTION_MOVE) {
            moves++
            moveLagSumMs += lag
            moveLagMaxMs = maxOf(moveLagMaxMs, lag)
            if (moves % 100 == 0) {
                log("moves=$moves lag_avg_ms=${"%.1f".format(moveLagSumMs / 100.0)} lag_max_ms=$moveLagMaxMs")
                moveLagSumMs = 0
                moveLagMaxMs = 0
            }
            return
        }
        val line = "motion ${MotionEvent.actionToString(event.actionMasked)} lag_ms=$lag buttons=${event.buttonState} " +
            "actionButton=${event.actionButton} x=${event.x.toInt()} y=${event.y.toInt()} " +
            "vscroll=${event.getAxisValue(MotionEvent.AXIS_VSCROLL)} hscroll=${event.getAxisValue(MotionEvent.AXIS_HSCROLL)} " +
            "meta=0x${event.metaState.toString(16)} tool=${event.getToolType(0)} source=0x${event.source.toString(16)}"
        status.text = line
        log(line)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        log("key ${KeyEvent.keyCodeToString(event.keyCode)} action=${event.action} meta=0x${event.metaState.toString(16)} " +
            "repeat=${event.repeatCount} lag_ms=${SystemClock.uptimeMillis() - event.eventTime}")
        return super.dispatchKeyEvent(event)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            // Reading the clipboard only works for the focused app; logs whether this display counts.
            val clip = runCatching { getSystemService(ClipboardManager::class.java).primaryClip?.itemCount }
            log("focus=true clipboardItems=${clip.getOrElse { it.javaClass.simpleName }}")
        }
    }

    private fun log(message: String) = Log.i(TAG, message)

    companion object {
        private const val TAG = "DeskpalInputTest"
    }
}
