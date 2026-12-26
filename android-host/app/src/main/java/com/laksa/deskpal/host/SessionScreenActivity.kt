package com.laksa.deskpal.host

import android.app.Activity
import android.app.KeyguardManager
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R
import java.lang.ref.WeakReference

/**
 * Black, minimum-brightness screen shown on the phone during a desktop session (ADR-005 option a,
 * changed by Han 2026-09-27 in M4: the phone must not stay locked, it only dims).
 *
 * Why the screen stays on: on One UI the virtual display shares the phone's power group, so when
 * the phone screen turns off, apps on the desktop stop.
 * Why unlocked: Android gives no clipboard to any app while the device is locked, which breaks
 * Ctrl+C/V and non-ASCII typing on the desktop (ADR-007). If the phone is locked when the session
 * starts, the lock screen's PIN prompt is requested once; after that FLAG_KEEP_SCREEN_ON keeps the
 * screen from timing out, so the phone does not lock again while this screen is shown. A secure
 * lock cannot be removed without the user: pressing power still locks the phone, and the keeper
 * brings this screen (and the PIN prompt) back.
 *
 * Started by the privileged process (`am start --display 0`) so it works from the background.
 */
class SessionScreenActivity : Activity() {

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var hint: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setShowWhenLocked(true)
        setTurnScreenOn(true)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        // Per-window brightness: does not touch the user's brightness setting.
        window.attributes = window.attributes.apply { screenBrightness = MIN_BRIGHTNESS }

        hint = TextView(this).apply {
            text = getString(R.string.session_screen_hint, Brand.productName(this@SessionScreenActivity))
            setTextColor(Color.rgb(60, 60, 60))
            textSize = 14f
        }
        setContentView(FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(hint, FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        })
        active = WeakReference(this)
        Log.i(TAG, "shown")
    }

    // Asked once the window has focus: a request made while the screen is still turning on is
    // cancelled right away by the system.
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) requestUnlock()
    }

    private var unlockPending = false

    private fun requestUnlock() {
        val keyguard = getSystemService(KeyguardManager::class.java)
        if (!keyguard.isKeyguardLocked || unlockPending) return
        unlockPending = true
        hint.text = getString(R.string.session_screen_unlock, Brand.productName(this))
        hint.setTextColor(Color.rgb(140, 140, 140))
        keyguard.requestDismissKeyguard(this, object : KeyguardManager.KeyguardDismissCallback() {
            override fun onDismissSucceeded() {
                unlockPending = false
                Log.i(TAG, "phone unlocked for the session")
                hint.text = getString(R.string.session_screen_hint, Brand.productName(this@SessionScreenActivity))
                hint.setTextColor(Color.rgb(60, 60, 60))
            }

            override fun onDismissCancelled() {
                unlockPending = false
                Log.i(TAG, "unlock cancelled; clipboard stays unavailable")
            }
            override fun onDismissError() {
                unlockPending = false
                Log.w(TAG, "unlock request failed")
            }
        })
    }

    override fun onResume() {
        super.onResume()
        handler.post(moveHint)
    }

    override fun onPause() {
        handler.removeCallbacks(moveHint)
        super.onPause()
    }

    override fun onDestroy() {
        if (active?.get() === this) active = null
        Log.i(TAG, "closed")
        super.onDestroy()
    }

    /** Moves the hint around slowly so no pixel stays lit (OLED burn-in). */
    private val moveHint = object : Runnable {
        override fun run() {
            val root = hint.parent as? FrameLayout ?: return
            val maxX = (root.width - hint.width).coerceAtLeast(1)
            val maxY = (root.height - hint.height).coerceAtLeast(1)
            hint.translationX = (Math.random() * maxX - maxX / 2).toFloat()
            hint.translationY = (Math.random() * maxY - maxY / 2).toFloat()
            handler.postDelayed(this, 30_000)
        }
    }

    companion object {
        private const val TAG = "DeskpalSessionScreen"
        private const val MIN_BRIGHTNESS = 0.01f
        const val COMPONENT = "com.laksa.deskpal/com.laksa.deskpal.host.SessionScreenActivity"

        @Volatile private var active: WeakReference<SessionScreenActivity>? = null

        /** Closes the screen when the session ends. Any thread. */
        fun finishActive() {
            val activity = active?.get() ?: return
            activity.runOnUiThread { activity.finish() }
        }
    }
}
