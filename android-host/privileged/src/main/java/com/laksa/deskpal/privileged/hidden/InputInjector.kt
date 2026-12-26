package com.laksa.deskpal.privileged.hidden

import android.util.Log
import android.view.InputEvent
import android.view.MotionEvent
import java.lang.reflect.Method

/**
 * Injects input events into a given display through the hidden IInputManager (M4, ADR-007).
 *
 * The shell uid holds INJECT_EVENTS. Events arrive already built by the app process; this side
 * only sets the hidden fields the app cannot touch (display id, mouse action button) and injects.
 */
internal class InputInjector {

    private val inputManager: Any by lazy {
        HiddenApi.asInterface(requireNotNull(HiddenApi.getService("input")) { "input service not found" }, "android.hardware.input.IInputManager")
    }

    /** IInputManager.injectInputEvent(InputEvent, int mode) — present on API 30–36. */
    private val injectMethod: Method by lazy {
        inputManager.javaClass.getMethod("injectInputEvent", InputEvent::class.java, Int::class.javaPrimitiveType)
    }

    /** InputEvent.setDisplayId(int) (@hide, API 29+). */
    private val setDisplayId: Method by lazy {
        InputEvent::class.java.getMethod("setDisplayId", Int::class.javaPrimitiveType)
    }

    /** MotionEvent.setActionButton(int) (@hide, API 23+); required for ACTION_BUTTON_PRESS/RELEASE. */
    private val setActionButton: Method by lazy {
        MotionEvent::class.java.getMethod("setActionButton", Int::class.javaPrimitiveType)
    }

    private var failures = 0

    fun inject(event: InputEvent, displayId: Int, actionButton: Int = 0): Boolean {
        return try {
            setDisplayId.invoke(event, displayId)
            if (actionButton != 0 && event is MotionEvent) setActionButton.invoke(event, actionButton)
            injectMethod.invoke(inputManager, event, INJECT_MODE_ASYNC) as Boolean
        } catch (e: Throwable) {
            val cause = (e as? java.lang.reflect.InvocationTargetException)?.targetException ?: e
            // Log the first few failures only: a broken API would otherwise flood logcat at mouse rate.
            if (failures++ < 5) Log.w(TAG, "inject failed: $event", cause)
            false
        } finally {
            (event as? MotionEvent)?.recycle()
        }
    }

    companion object {
        private const val TAG = "DeskpalInput"

        // android.os.InputEventInjectionSync.NONE
        private const val INJECT_MODE_ASYNC = 0
    }
}
