package com.laksa.deskpal.link

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.SystemClock
import android.util.Log
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.MotionEvent
import com.laksa.deskpal.desktop.DesktopShell
import com.laksa.deskpal.ipc.IPrivilegedService
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Turns Deskpal Link input messages (MOUSE, KEY, TEXT; protocol/PROTOCOL.md) into Android input
 * events on the session's virtual display (M4, ADR-007).
 *
 * Events are built here and injected by the privileged process. Everything runs on one thread so
 * the order the client sent is kept, including text that goes through the clipboard.
 */
class LinkInput(
    context: Context,
    private val service: IPrivilegedService,
    private val displayId: () -> Int,
    private var displayWidth: Int,
    private var displayHeight: Int,
    private val displayDpi: Int,
    private val onRotate: () -> Unit,
) {
    private val clipboard = context.getSystemService(ClipboardManager::class.java)
    private val executor = Executors.newSingleThreadExecutor { Thread(it, "deskpal-link-input") }
    private val keyMap: KeyCharacterMap = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD)

    // Input thread only.
    private var mouseDownTime = 0L
    private var buttons = 0
    private var lastX = 0f
    private var lastY = 0f
    private val keyDownTimes = HashMap<Int, Long>()
    private data class WindowDrag(
        val taskId: Int, val left: Int, val top: Int, val width: Int, val height: Int,
        val x: Float, val y: Float, var moves: Int = 0, var resizeNs: Long = 0,
        var sentLeft: Int = left, var sentTop: Int = top, val row: Boolean = false,
    )
    private var windowDrag: WindowDrag? = null
    /** A press on a window's top strip, held back until it turns out to be a drag or a click. */
    private var pendingDrag: WindowDrag? = null

    fun onMouse(p: ByteBuffer) {
        if (p.remaining() < MOUSE_SIZE) return
        val action = p.get().toInt() and 0xFF
        val button = p.get().toInt() and 0xFF
        val held = p.short.toInt() and 0xFFFF
        val x = (p.short.toInt() and 0xFFFF).toFloat()
        val y = (p.short.toInt() and 0xFFFF).toFloat()
        val meta = p.int
        val scrollH = p.float
        val scrollV = p.float
        post { mouse(action, button, held, x, y, meta, scrollH, scrollV) }
    }

    fun onKey(p: ByteBuffer) {
        if (p.remaining() < KEY_SIZE) return
        val action = p.get().toInt() and 0xFF
        p.get()
        val repeat = p.short.toInt() and 0xFFFF
        val keyCode = p.int
        val meta = p.int
        post { key(if (action == 0) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP, keyCode, repeat, meta) }
    }

    fun onText(p: ByteBuffer) {
        val text = p.getLinkString()
        if (text.isNotEmpty()) post { text(text) }
    }

    fun resize(width: Int, height: Int) = post {
        displayWidth = width
        displayHeight = height
        windowDrag = null
        pendingDrag = null
    }

    fun close() {
        executor.shutdownNow()
    }

    fun reset() = post {
        val now = SystemClock.uptimeMillis()
        keyDownTimes.toMap().forEach { (code, down) ->
            injectKey(KeyEvent(down, now, KeyEvent.ACTION_UP, code, 0))
        }
        keyDownTimes.clear()
        if (buttons != 0) mouse(MOUSE_UP, 1, 0, lastX, lastY, 0, 0f, 0f)
        buttons = 0
        windowDrag = null
        pendingDrag = null
        winAlone = false
    }

    private fun post(block: () -> Unit) {
        runCatching {
            executor.execute {
                try {
                    block()
                } catch (e: Exception) {
                    Log.w(TAG, "input failed", e)
                }
            }
        } // rejected after close()
    }

    // --- mouse ---------------------------------------------------------------------------

    private fun mouse(action: Int, button: Int, held: Int, x: Float, y: Float, meta: Int, scrollH: Float, scrollV: Float) {
        lastX = x
        lastY = y
        val now = SystemClock.uptimeMillis()
        windowDrag?.let { drag ->
            when (action) {
                MOUSE_MOVE -> if (drag.row) {
                    // The window is part of the row: dragging it moves the whole row.
                    DesktopShell.current?.dragRow(drag.sentLeft - x)
                    drag.sentLeft = x.toInt()
                } else {
                    val left = (drag.left + (x - drag.x).toInt()).coerceIn(4, (displayWidth - drag.width - 4).coerceAtLeast(4))
                    val taskbarPx = (DesktopShell.TASKBAR_DP * displayDpi / 160f).toInt()
                    val maxTop = (displayHeight - taskbarPx - drag.height - 4).coerceAtLeast(4)
                    val top = (drag.top + (y - drag.y).toInt()).coerceIn(4, maxTop)
                    if (left == drag.sentLeft && top == drag.sentTop) return
                    val t0 = SystemClock.elapsedRealtimeNanos()
                    val moved = runCatching { service.resizeTask(drag.taskId, left, top, left + drag.width, top + drag.height) }.getOrDefault(false)
                    drag.resizeNs += SystemClock.elapsedRealtimeNanos() - t0
                    drag.moves++
                    if (!moved) {
                        windowDrag = null
                    } else {
                        drag.sentLeft = left
                        drag.sentTop = top
                    }
                }
                MOUSE_UP -> if (button == MotionEvent.BUTTON_PRIMARY) {
                    Log.i(TAG, "window drag task=${drag.taskId} moves=${drag.moves} avg_resize_ms=${if (drag.moves == 0) 0.0 else drag.resizeNs / drag.moves / 1e6}")
                    if (drag.row) DesktopShell.current?.endRowDrag()
                    windowDrag = null
                }
                MOUSE_LEAVE -> Unit // Windows keeps mouse capture until the button is released.
            }
            return
        }
        pendingDrag?.let { press ->
            when {
                action == MOUSE_MOVE -> {
                    val slop = dpPx(DRAG_SLOP_DP)
                    if (kotlin.math.abs(x - press.x) > slop || kotlin.math.abs(y - press.y) > slop) {
                        pendingDrag = null
                        windowDrag = press
                    }
                    return
                }
                action == MOUSE_UP && button == MotionEvent.BUTTON_PRIMARY -> {
                    // It was a click: deliver the held press first, then this release.
                    pendingDrag = null
                    lastX = press.x
                    lastY = press.y
                    press(button, held, now, meta)
                    lastX = x
                    lastY = y
                }
            }
        }
        if (action == MOUSE_DOWN && button == MotionEvent.BUTTON_PRIMARY && buttons == 0) {
            val alt = meta and KeyEvent.META_ALT_ON != 0
            val task = if (!alt && DesktopShell.current?.menuOpen == true) null else {
                service.listTasks(displayId()).firstOrNull {
                    it.visible && !it.minimized && x >= it.left && x < it.right && y >= it.top && y < it.bottom
                }?.takeIf { it.windowingMode == WINDOWING_MODE_FREEFORM }
            }
            if (task != null && (alt || y < task.top + dpPx(DRAG_STRIP_DP))) {
                val row = DesktopShell.current?.inRow(task.taskId) == true
                val drag = WindowDrag(task.taskId, task.left, task.top, task.right - task.left, task.bottom - task.top, x, y,
                    sentLeft = if (row) x.toInt() else task.left, row = row)
                if (alt) windowDrag = drag else pendingDrag = drag
                return
            }
        }
        when (action) {
            MOUSE_MOVE -> motion(if (buttons != 0) MotionEvent.ACTION_MOVE else MotionEvent.ACTION_HOVER_MOVE, now, meta)
            MOUSE_DOWN -> {
                // Back/forward side buttons: a real mouse's InputReader turns them into keys.
                navigationKey(button)?.let { return tapKey(it, meta) }
                press(button, held, now, meta)
            }
            MOUSE_UP -> {
                if (navigationKey(button) != null) return
                if (buttons and button == 0) return // press was not seen (e.g. began outside the window)
                buttons = buttons and button.inv()
                motion(MotionEvent.ACTION_BUTTON_RELEASE, now, meta, actionButton = button)
                if (buttons == 0) {
                    motion(MotionEvent.ACTION_UP, now, meta)
                    motion(MotionEvent.ACTION_HOVER_MOVE, now, meta)
                }
            }
            MOUSE_SCROLL -> if (!stripScroll(meta, scrollH, scrollV)) {
                motion(MotionEvent.ACTION_SCROLL, now, meta, scrollH = scrollH, scrollV = scrollV)
            }
            MOUSE_LEAVE -> if (buttons == 0) motion(MotionEvent.ACTION_HOVER_EXIT, now, meta)
        }
    }

    private fun press(button: Int, held: Int, now: Long, meta: Int) {
        val wasIdle = buttons == 0
        buttons = held or button
        if (wasIdle) {
            mouseDownTime = now
            motion(MotionEvent.ACTION_DOWN, now, meta)
        }
        motion(MotionEvent.ACTION_BUTTON_PRESS, now, meta, actionButton = button)
    }

    private fun dpPx(dp: Float) = dp * displayDpi / 160f

    private fun motion(action: Int, now: Long, meta: Int, actionButton: Int = 0, scrollH: Float = 0f, scrollV: Float = 0f) {
        val properties = MotionEvent.PointerProperties().apply {
            id = 0
            toolType = MotionEvent.TOOL_TYPE_MOUSE
        }
        val coords = MotionEvent.PointerCoords().apply {
            x = lastX
            y = lastY
            pressure = if (buttons != 0) 1f else 0f
            size = 1f
            if (action == MotionEvent.ACTION_SCROLL) {
                setAxisValue(MotionEvent.AXIS_HSCROLL, scrollH)
                setAxisValue(MotionEvent.AXIS_VSCROLL, scrollV)
            }
        }
        val downTime = if (buttons != 0 || action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_BUTTON_RELEASE) mouseDownTime else now
        val event = MotionEvent.obtain(
            downTime, now, action, 1, arrayOf(properties), arrayOf(coords), meta, buttons,
            1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0,
        )
        service.injectMotion(event, displayId(), actionButton)
    }

    /**
     * While windows are arranged as a scrolling strip (ADR-008), a sideways scroll anywhere —
     * touchpad two-finger swipe left/right, tilt wheel, or Shift + wheel — scrolls the strip
     * instead of the app under the pointer. Plain vertical scrolling still goes to the app.
     */
    private fun stripScroll(meta: Int, scrollH: Float, scrollV: Float): Boolean {
        val shell = DesktopShell.current ?: return false
        if (!shell.stripActive) return false
        val sideways = when {
            meta and KeyEvent.META_SHIFT_ON != 0 -> -scrollV
            kotlin.math.abs(scrollH) > kotlin.math.abs(scrollV) -> scrollH
            else -> return false
        }
        // Wheel notches (whole steps) move one column; touchpad swipes (fractions) follow the fingers.
        if (kotlin.math.abs(sideways) >= 1f && sideways == kotlin.math.round(sideways)) {
            shell.scrollStrip(if (sideways > 0) 1 else -1)
        } else {
            shell.scrollStripBy(sideways * STRIP_SCROLL_PX)
        }
        return true
    }

    private fun navigationKey(button: Int) = when (button) {
        MotionEvent.BUTTON_BACK -> KeyEvent.KEYCODE_BACK
        MotionEvent.BUTTON_FORWARD -> KeyEvent.KEYCODE_FORWARD
        else -> null
    }

    // --- keyboard ------------------------------------------------------------------------

    private fun key(action: Int, keyCode: Int, repeat: Int, meta: Int) {
        trackWinTap(action, keyCode)
        if (desktopShortcut(action, keyCode, meta)) return
        val now = SystemClock.uptimeMillis()
        val downTime = if (action == KeyEvent.ACTION_DOWN) {
            if (repeat == 0) keyDownTimes[keyCode] = now
            keyDownTimes[keyCode] ?: now
        } else {
            keyDownTimes.remove(keyCode) ?: now
        }
        injectKey(KeyEvent(downTime, now, action, keyCode, repeat, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0, InputDevice.SOURCE_KEYBOARD))
    }

    private var winAlone = false

    /**
     * Win+arrows snap the front window on our desktop (ADR-008) instead of going to the app:
     * the ROM's own split screen would move the app to the phone's screen.
     */
    private fun desktopShortcut(action: Int, keyCode: Int, meta: Int): Boolean {
        if (meta and KeyEvent.META_META_ON == 0) return false
        // Win+Ctrl+←/→ scrolls the window strip.
        if (meta and KeyEvent.META_CTRL_ON != 0 &&
            (keyCode == KeyEvent.KEYCODE_DPAD_LEFT || keyCode == KeyEvent.KEYCODE_DPAD_RIGHT)
        ) {
            val shell = DesktopShell.current ?: return false
            if (action == KeyEvent.ACTION_DOWN) shell.scrollStrip(if (keyCode == KeyEvent.KEYCODE_DPAD_LEFT) -1 else 1)
            return true
        }
        // Win+R, also the rotate button of the laptop's navigation rail: turn the whole desktop.
        if (keyCode == KeyEvent.KEYCODE_R) {
            if (action == KeyEvent.ACTION_DOWN) onRotate()
            return true
        }
        // Win+F: full screen without header for the front window (toggle).
        if (keyCode == KeyEvent.KEYCODE_F) {
            val shell = DesktopShell.current ?: return false
            if (action == KeyEvent.ACTION_DOWN) shell.toggleFocusedFullscreen()
            return true
        }
        val snap = when (keyCode) {
            KeyEvent.KEYCODE_DPAD_LEFT -> DesktopShell.Snap.LEFT
            KeyEvent.KEYCODE_DPAD_RIGHT -> DesktopShell.Snap.RIGHT
            KeyEvent.KEYCODE_DPAD_UP -> DesktopShell.Snap.MAXIMIZE
            KeyEvent.KEYCODE_DPAD_DOWN -> DesktopShell.Snap.RESTORE
            else -> return false
        }
        val shell = DesktopShell.current ?: return false
        if (action == KeyEvent.ACTION_DOWN) shell.snapFocused(snap)
        return true
    }

    /** Win pressed and released with no other key in between opens the Start menu (PLAN §5.8). */
    private fun trackWinTap(action: Int, keyCode: Int) {
        val isWin = keyCode == KeyEvent.KEYCODE_META_LEFT || keyCode == KeyEvent.KEYCODE_META_RIGHT
        when {
            isWin && action == KeyEvent.ACTION_DOWN -> winAlone = true
            isWin && action == KeyEvent.ACTION_UP -> {
                if (winAlone) DesktopShell.current?.toggleStartMenu()
                winAlone = false
            }
            action == KeyEvent.ACTION_DOWN -> winAlone = false
        }
    }

    private fun tapKey(keyCode: Int, meta: Int) {
        key(KeyEvent.ACTION_DOWN, keyCode, 0, meta)
        key(KeyEvent.ACTION_UP, keyCode, 0, meta)
    }

    private fun injectKey(event: KeyEvent) = service.injectKey(event, displayId())

    /**
     * Text typed on the laptop (already through its keyboard layout and IME). Characters the
     * virtual keyboard can produce become key events; anything else (é, 你, emoji) goes through
     * the clipboard and a Ctrl+V.
     *
     * Limits (ADR-007): Android returns no clipboard to any app while the phone is locked
     * (ClipboardService checks the device lock), so this fallback only works on an unlocked phone.
     * KeyEvent ACTION_MULTIPLE (text inside a key event) is not an option: injection rejects it.
     */
    private fun text(text: String) {
        val events = keyMap.getEvents(text.toCharArray())
        if (events != null) {
            events.forEach { injectKey(KeyEvent.changeTimeRepeat(it, SystemClock.uptimeMillis(), 0)) }
            return
        }
        clipboard.setPrimaryClip(ClipData.newPlainText(CLIP_LABEL, text))
        tapKey(KeyEvent.KEYCODE_V, KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
        // The target app reads the clipboard when it handles Ctrl+V; do not replace it before then.
        TimeUnit.MILLISECONDS.sleep(PASTE_SETTLE_MS)
    }

    companion object {
        private const val TAG = "DeskpalLinkInput"
        private const val CLIP_LABEL = "deskpal-text"
        private const val PASTE_SETTLE_MS = 60L
        private const val WINDOWING_MODE_FREEFORM = 5

        /** Dragging a window by this much of its top edge moves it; a click there still clicks. */
        private const val DRAG_STRIP_DP = 40f
        private const val DRAG_SLOP_DP = 8f

        /** Strip pixels per wheel notch of touchpad scrolling. */
        private const val STRIP_SCROLL_PX = 220f

        const val MOUSE_SIZE = 20
        const val KEY_SIZE = 12

        const val MOUSE_MOVE = 0
        const val MOUSE_DOWN = 1
        const val MOUSE_UP = 2
        const val MOUSE_SCROLL = 3
        const val MOUSE_LEAVE = 4
    }
}
