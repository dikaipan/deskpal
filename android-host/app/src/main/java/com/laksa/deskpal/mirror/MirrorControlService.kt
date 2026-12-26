package com.laksa.deskpal.mirror

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import android.os.Bundle
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Control without Deskpal Starter. It reads nothing on its own; it only performs what
 * [MirrorAccessibilityInput] asks while a mirror session is capturing. Call on the main thread.
 */
class MirrorControlService : AccessibilityService() {

    override fun onServiceConnected() {
        instance = this
        _enabled.value = true
    }

    override fun onDestroy() {
        instance = null
        _enabled.value = false
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit
    override fun onInterrupt() = Unit

    fun gesture(path: Path, durationMs: Long, done: () -> Unit = {}) {
        val gesture = GestureDescription.Builder()
            .addStroke(GestureDescription.StrokeDescription(path, 0, durationMs))
            .build()
        val callback = object : GestureResultCallback() {
            override fun onCompleted(description: GestureDescription?) = done()
            override fun onCancelled(description: GestureDescription?) = done()
        }
        if (!dispatchGesture(gesture, callback, null)) done()
    }

    /** The text field with input focus, or null. */
    fun focusedField(): AccessibilityNodeInfo? =
        // refresh(): the service does not listen to text events, so the cached node still holds the
        // text from before our last edit, and editing that would overwrite what was just typed.
        rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.refresh() && it.isEditable }

    /**
     * Types into the focused field by replacing its content. Password fields are left alone:
     * Android hides their content, so rewriting it would destroy what is already there.
     */
    fun edit(insert: String, delete: Int = 0) {
        val field = focusedField() ?: return
        if (field.isPassword) return
        val old = if (field.isShowingHintText) "" else field.text?.toString().orEmpty()
        val (text, cursor) = MirrorMapping.editText(old, field.textSelectionStart, field.textSelectionEnd, insert, delete)
        val set = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text) }
        if (field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, set)) select(field, cursor, cursor)
    }

    fun select(field: AccessibilityNodeInfo, start: Int, end: Int) {
        field.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, start)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, end)
        })
    }

    companion object {
        @Volatile var instance: MirrorControlService? = null
            private set
        private val _enabled = MutableStateFlow(false)
        val enabled: StateFlow<Boolean> = _enabled.asStateFlow()
    }
}
