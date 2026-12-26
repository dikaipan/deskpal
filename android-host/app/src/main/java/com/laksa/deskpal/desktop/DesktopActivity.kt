package com.laksa.deskpal.desktop

import android.app.Activity
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher

/**
 * Desktop (PLAN §5.8): a fullscreen activity at the bottom of the virtual display with the
 * wallpaper and the taskbar strip. App windows open as freeform windows above it and are kept
 * off the taskbar strip; the menus are overlay windows owned by [DesktopShell].
 *
 * Started by the privileged process with `am start --display N`, hence exported.
 */
class DesktopActivity : Activity() {

    private var keepDesktopOpen: OnBackInvokedCallback? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Android 13+ dispatches Back through OnBackInvokedDispatcher. The legacy override below
        // does not stop the system from finishing this activity on newer Android versions.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val callback = OnBackInvokedCallback { /* Back at the desktop has nowhere to go. */ }
            keepDesktopOpen = callback
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback,
            )
        }
        val root = FrameLayout(this)
        root.addView(View(this).apply {
            background = GradientDrawable(
                GradientDrawable.Orientation.TL_BR,
                intArrayOf(DeskTokens.NIGHT, DeskTokens.NIGHT_SOFT, DeskTokens.NIGHT_DEEP),
            )
            // A click on the empty desktop closes the Start menu, like on Windows.
            setOnClickListener { DesktopShell.current?.hideStartMenu() }
            // The mouse wheel over the empty desktop scrolls the window strip.
            setOnGenericMotionListener { _, e ->
                if (e.actionMasked != android.view.MotionEvent.ACTION_SCROLL) return@setOnGenericMotionListener false
                val shell = DesktopShell.current ?: return@setOnGenericMotionListener false
                val v = e.getAxisValue(android.view.MotionEvent.AXIS_VSCROLL) + e.getAxisValue(android.view.MotionEvent.AXIS_HSCROLL)
                if (shell.stripActive && v != 0f) shell.scrollStrip(if (v < 0) 1 else -1)
                shell.stripActive
            }
        }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        // The taskbar lives here, at the bottom of the desktop, so no app can hide it (ADR-008).
        val slot = FrameLayout(this)
        val taskbarHeight = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, DesktopShell.TASKBAR_DP, resources.displayMetrics).toInt()
        root.addView(slot, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, taskbarHeight, Gravity.BOTTOM))
        setContentView(root)
        DesktopShell.onDesktopSlot(slot)
        Log.i(TAG, "desktop on display ${display?.displayId}")
    }

    @Deprecated("Back on the desktop does nothing: there is nothing behind it.")
    override fun onBackPressed() = Unit

    override fun onDestroy() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            keepDesktopOpen?.let { onBackInvokedDispatcher.unregisterOnBackInvokedCallback(it) }
        }
        super.onDestroy()
    }

    companion object {
        private const val TAG = "DeskpalDesktop"
        const val COMPONENT = "com.laksa.deskpal/com.laksa.deskpal.desktop.DesktopActivity"
    }
}
