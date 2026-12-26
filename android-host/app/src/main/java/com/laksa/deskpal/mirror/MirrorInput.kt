package com.laksa.deskpal.mirror

import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Path
import android.graphics.Point
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.Display
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.accessibility.AccessibilityNodeInfo
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.link.LinkInput
import java.nio.ByteBuffer
import java.util.concurrent.Executors

/**
 * The laptop's mouse and keyboard on the phone's own screen: the left button is a finger, the right
 * button is Back, the middle button or the Windows key is Home, Win+Tab is Recents.
 *
 * Nothing is done unless [active] returns true. All state lives on one thread.
 */
abstract class MirrorInput(context: Context, private val videoWidth: Int, private val videoHeight: Int,
                           private val active: () -> Boolean) {
    private val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
    private val executor = Executors.newSingleThreadExecutor { Thread(it, "deskpal-mirror-input") }
    private var pressed = false
    private var winAlone = false
    private var lastX = 0f
    private var lastY = 0f

    fun onMouse(p: ByteBuffer) {
        if (p.remaining() < LinkInput.MOUSE_SIZE) return
        val action = p.get().toInt() and 0xFF
        val button = p.get().toInt() and 0xFF
        p.short
        val x = (p.short.toInt() and 0xFFFF).toFloat()
        val y = (p.short.toInt() and 0xFFFF).toFloat()
        p.int
        val scrollH = p.float
        val scrollV = p.float
        post { mouse(action, button, x, y, scrollH, scrollV) }
    }

    fun onKey(p: ByteBuffer) {
        if (p.remaining() < LinkInput.KEY_SIZE) return
        val down = p.get().toInt() == 0
        p.get()
        val repeat = p.short.toInt() and 0xFFFF
        val keyCode = p.int
        val meta = p.int
        post { handleKey(down, keyCode, repeat, meta) }
    }

    fun onText(value: String) {
        if (value.isNotEmpty()) post { text(value) }
    }

    fun home() = post { navigate(AccessibilityService.GLOBAL_ACTION_HOME) }

    /** Releases a finger or key still held (connection lost, capture paused, session end). */
    fun reset() = post(always = true) {
        if (pressed) up(lastX, lastY, cancelled = true)
        pressed = false
        winAlone = false
        releaseKeys()
    }

    fun close() {
        reset()
        executor.shutdown()
    }

    private fun post(always: Boolean = false, block: () -> Unit) {
        runCatching {
            executor.execute {
                if (always || active()) runCatching(block).onFailure { Log.w(TAG, "mirror input failed", it) }
            }
        } // rejected after close()
    }

    private fun screenSize(): Point = Point().also { @Suppress("DEPRECATION") display.getRealSize(it) }

    private fun mouse(action: Int, button: Int, videoX: Float, videoY: Float, scrollH: Float, scrollV: Float) {
        val screen = screenSize()
        val at = MirrorMapping.toScreen(videoX, videoY, videoWidth, videoHeight, screen.x, screen.y)
        lastX = at.x
        lastY = at.y
        when (action) {
            LinkInput.MOUSE_DOWN -> when (button) {
                MotionEvent.BUTTON_PRIMARY -> if (at.inside && !pressed) {
                    pressed = true
                    down(at.x, at.y)
                }
                MotionEvent.BUTTON_SECONDARY, MotionEvent.BUTTON_BACK -> navigate(AccessibilityService.GLOBAL_ACTION_BACK)
                MotionEvent.BUTTON_TERTIARY -> navigate(AccessibilityService.GLOBAL_ACTION_HOME)
            }
            LinkInput.MOUSE_MOVE -> if (pressed) move(at.x, at.y)
            LinkInput.MOUSE_UP -> if (button == MotionEvent.BUTTON_PRIMARY && pressed) {
                pressed = false
                up(at.x, at.y, cancelled = false)
            }
            LinkInput.MOUSE_SCROLL -> if (at.inside && !pressed) scroll(at.x, at.y, scrollH, scrollV, screen)
        }
    }

    private fun handleKey(down: Boolean, keyCode: Int, repeat: Int, meta: Int) {
        if (keyCode == KeyEvent.KEYCODE_META_LEFT || keyCode == KeyEvent.KEYCODE_META_RIGHT) {
            if (down) winAlone = true else {
                if (winAlone) navigate(AccessibilityService.GLOBAL_ACTION_HOME)
                winAlone = false
            }
            return
        }
        if (down) winAlone = false
        if (meta and KeyEvent.META_META_ON != 0) {
            if (down && keyCode == KeyEvent.KEYCODE_TAB) navigate(AccessibilityService.GLOBAL_ACTION_RECENTS)
            return
        }
        key(down, keyCode, repeat, meta)
    }

    protected abstract fun down(x: Float, y: Float)
    protected abstract fun move(x: Float, y: Float)
    protected abstract fun up(x: Float, y: Float, cancelled: Boolean)
    protected abstract fun scroll(x: Float, y: Float, horizontal: Float, vertical: Float, screen: Point)
    /** [action] is an AccessibilityService.GLOBAL_ACTION_*. */
    protected abstract fun navigate(action: Int)
    protected abstract fun key(down: Boolean, keyCode: Int, repeat: Int, meta: Int)
    protected abstract fun text(value: String)
    protected open fun releaseKeys() = Unit

    private companion object {
        const val TAG = "DeskpalMirrorInput"
    }
}

/** With Deskpal Starter: real touch and key events injected into display 0. */
class MirrorShellInput(context: Context, private val service: IPrivilegedService, videoWidth: Int, videoHeight: Int,
                       active: () -> Boolean) : MirrorInput(context, videoWidth, videoHeight, active) {
    private val clipboard = context.getSystemService(ClipboardManager::class.java)
    private val keyMap = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD)
    private var downTime = 0L
    private val held = HashMap<Int, Long>()

    override fun down(x: Float, y: Float) {
        downTime = SystemClock.uptimeMillis()
        touch(MotionEvent.ACTION_DOWN, x, y)
    }

    override fun move(x: Float, y: Float) = touch(MotionEvent.ACTION_MOVE, x, y)

    override fun up(x: Float, y: Float, cancelled: Boolean) =
        touch(if (cancelled) MotionEvent.ACTION_CANCEL else MotionEvent.ACTION_UP, x, y)

    private fun touch(action: Int, x: Float, y: Float) =
        motion(action, x, y, downTime, InputDevice.SOURCE_TOUCHSCREEN, MotionEvent.TOOL_TYPE_FINGER)

    override fun scroll(x: Float, y: Float, horizontal: Float, vertical: Float, screen: Point) =
        motion(MotionEvent.ACTION_SCROLL, x, y, SystemClock.uptimeMillis(), InputDevice.SOURCE_MOUSE,
            MotionEvent.TOOL_TYPE_MOUSE, horizontal, vertical)

    private fun motion(action: Int, x: Float, y: Float, down: Long, source: Int, tool: Int,
                       horizontal: Float = 0f, vertical: Float = 0f) {
        val properties = MotionEvent.PointerProperties().apply { id = 0; toolType = tool }
        val coords = MotionEvent.PointerCoords().apply {
            this.x = x
            this.y = y
            pressure = if (action == MotionEvent.ACTION_UP) 0f else 1f
            size = 1f
            if (action == MotionEvent.ACTION_SCROLL) {
                setAxisValue(MotionEvent.AXIS_HSCROLL, horizontal)
                setAxisValue(MotionEvent.AXIS_VSCROLL, vertical)
            }
        }
        val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, 1, arrayOf(properties),
            arrayOf(coords), 0, 0, 1f, 1f, 0, 0, source, 0)
        service.injectMotion(event, Display.DEFAULT_DISPLAY, 0)
    }

    override fun navigate(action: Int) {
        val code = when (action) {
            AccessibilityService.GLOBAL_ACTION_BACK -> KeyEvent.KEYCODE_BACK
            AccessibilityService.GLOBAL_ACTION_HOME -> KeyEvent.KEYCODE_HOME
            else -> KeyEvent.KEYCODE_APP_SWITCH
        }
        key(true, code, 0, 0)
        key(false, code, 0, 0)
    }

    override fun key(down: Boolean, keyCode: Int, repeat: Int, meta: Int) {
        val now = SystemClock.uptimeMillis()
        val since = if (down) held.getOrPut(keyCode) { now } else held.remove(keyCode) ?: now
        inject(KeyEvent(since, now, if (down) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP, keyCode, repeat, meta,
            KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0, InputDevice.SOURCE_KEYBOARD))
    }

    override fun releaseKeys() = held.keys.toList().forEach { key(false, it, 0, 0) }

    /** Same rule as the desktop (ADR-007): key events when possible, otherwise paste. */
    override fun text(value: String) {
        val events = keyMap.getEvents(value.toCharArray())
        if (events != null) {
            events.forEach { inject(KeyEvent.changeTimeRepeat(it, SystemClock.uptimeMillis(), 0)) }
            return
        }
        clipboard.setPrimaryClip(ClipData.newPlainText("deskpal-text", value))
        key(true, KeyEvent.KEYCODE_V, 0, KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
        key(false, KeyEvent.KEYCODE_V, 0, KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
        Thread.sleep(60)
    }

    private fun inject(event: KeyEvent) = service.injectKey(event, Display.DEFAULT_DISPLAY)
}

/**
 * Without Starter: gestures and node actions through MirrorControlService. A press is replayed as
 * one gesture when the button is released, so a drag shows on the phone after the mouse lets go.
 */
class MirrorAccessibilityInput(context: Context, videoWidth: Int, videoHeight: Int, active: () -> Boolean) :
    MirrorInput(context, videoWidth, videoHeight, active) {

    private val main = Handler(Looper.getMainLooper())
    private var path = Path()
    private var pressedAt = 0L
    private var startX = 0f
    private var startY = 0f
    private var moved = false
    // Main thread only: scrolling adds up while the previous swipe is still running.
    private var scrolling = false
    private var pendingH = 0f
    private var pendingV = 0f

    private fun service(block: MirrorControlService.() -> Unit) {
        main.post { MirrorControlService.instance?.let { runCatching { it.block() } } }
    }

    override fun down(x: Float, y: Float) {
        path = Path().apply { moveTo(x, y) }
        pressedAt = SystemClock.uptimeMillis()
        startX = x
        startY = y
        moved = false
    }

    override fun move(x: Float, y: Float) {
        // A little hand tremor during a click must stay a tap (or a long press).
        if (!moved && kotlin.math.hypot(x - startX, y - startY) < TAP_SLOP_PX) return
        moved = true
        path.lineTo(x, y)
    }

    override fun up(x: Float, y: Float, cancelled: Boolean) {
        if (cancelled) return
        move(x, y)
        val gesture = path
        val duration = (SystemClock.uptimeMillis() - pressedAt).coerceIn(40, 5000)
        service { gesture(gesture, duration) }
    }

    override fun scroll(x: Float, y: Float, horizontal: Float, vertical: Float, screen: Point) {
        main.post {
            pendingH += horizontal
            pendingV += vertical
            if (!scrolling) swipe(x, y, screen)
        }
    }

    private fun swipe(x: Float, y: Float, screen: Point) {
        val service = MirrorControlService.instance ?: return
        val step = minOf(screen.x, screen.y) * SCROLL_STEP
        val limit = minOf(screen.x, screen.y) * 0.6f
        // Wheel up (positive) shows earlier content: the finger moves down. Wheel right: finger left.
        val dx = (-pendingH * step).coerceIn(-limit, limit)
        val dy = (pendingV * step).coerceIn(-limit, limit)
        pendingH = 0f
        pendingV = 0f
        if (kotlin.math.abs(dx) < 1f && kotlin.math.abs(dy) < 1f) return
        val fromX = (x - dx / 2).coerceIn(1f, screen.x - 2f)
        val fromY = (y - dy / 2).coerceIn(1f, screen.y - 2f)
        val gesture = Path().apply {
            moveTo(fromX, fromY)
            lineTo((fromX + dx).coerceIn(1f, screen.x - 2f), (fromY + dy).coerceIn(1f, screen.y - 2f))
        }
        scrolling = true
        service.gesture(gesture, SCROLL_MS) {
            scrolling = false
            if (pendingH != 0f || pendingV != 0f) swipe(x, y, screen)
        }
    }

    override fun navigate(action: Int) = service { performGlobalAction(action) }

    override fun text(value: String) = service { edit(value) }

    override fun key(down: Boolean, keyCode: Int, repeat: Int, meta: Int) {
        if (!down) return
        if (meta and KeyEvent.META_CTRL_ON != 0) {
            val action = when (keyCode) {
                KeyEvent.KEYCODE_C -> AccessibilityNodeInfo.ACTION_COPY
                KeyEvent.KEYCODE_V -> AccessibilityNodeInfo.ACTION_PASTE
                KeyEvent.KEYCODE_X -> AccessibilityNodeInfo.ACTION_CUT
                KeyEvent.KEYCODE_A -> null
                else -> return
            }
            service {
                val field = focusedField() ?: return@service
                if (action == null) select(field, 0, field.text?.length ?: 0) else field.performAction(action)
            }
            return
        }
        when (keyCode) {
            KeyEvent.KEYCODE_ESCAPE, KeyEvent.KEYCODE_BACK -> navigate(AccessibilityService.GLOBAL_ACTION_BACK)
            KeyEvent.KEYCODE_DEL -> service { edit("", delete = -1) }
            KeyEvent.KEYCODE_FORWARD_DEL -> service { edit("", delete = 1) }
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> service {
                val field = focusedField() ?: return@service
                if (field.isMultiLine) edit("\n")
                else field.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
            }
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT -> service {
                val field = focusedField() ?: return@service
                val step = if (keyCode == KeyEvent.KEYCODE_DPAD_LEFT) -1 else 1
                val to = (field.textSelectionEnd + step).coerceIn(0, field.text?.length ?: 0)
                select(field, to, to)
            }
        }
    }

    private companion object {
        const val TAP_SLOP_PX = 16f
        const val SCROLL_STEP = 0.15f
        const val SCROLL_MS = 120L
    }
}
