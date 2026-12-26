package com.laksa.deskpal.desktop

import com.laksa.deskpal.tr
import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.hardware.display.DisplayManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.provider.Settings
import android.text.Editable
import android.text.TextUtils
import android.text.TextWatcher
import android.util.Log
import android.util.TypedValue
import android.view.ContextThemeWrapper
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.ipc.TaskInfoData
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors

/**
 * The desktop around the app windows on the virtual display (PLAN §5.8, M5, ADR-008):
 * - taskbar at the bottom: Start button and one button per app window in the middle,
 *   Wi-Fi / battery / clock on the right;
 * - Start menu: searchable grid of launcher apps;
 * - window menu (right click on a taskbar button) and Win+arrow snapping. Snapping is ours
 *   because the ROM's own split screen moves apps to the phone's screen.
 * The menus are overlay windows (TYPE_APPLICATION_OVERLAY) on the virtual display, above the
 * freeform app windows; they need the "display over other apps" permission ([addOverlay]). The wallpaper is [DesktopActivity], below everything.
 *
 * Taskbar sync is polling (every [POLL_MS]), see ADR-008.
 */
class DesktopShell(
    context: Context,
    private val service: IPrivilegedService,
    private val displayId: Int,
    private var width: Int,
    private var height: Int,
) {
    /** Window positions. Win+arrows use the first four; the rest come from the window menu. */
    enum class Snap {
        LEFT, RIGHT, MAXIMIZE, RESTORE,
        TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT,
        LEFT_THIRD, CENTER_THIRD, RIGHT_THIRD,
    }

    private val appContext = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val worker = HandlerThread("deskpal-desktop").apply { start() }
    private val bg = Handler(worker.looper)
    private val launcher = Executors.newSingleThreadExecutor { Thread(it, "deskpal-desktop-launch") }

    private lateinit var ui: Context
    private lateinit var wm: WindowManager
    private var taskbar: View? = null
    private lateinit var taskButtons: LinearLayout
    private lateinit var wifiIcon: WifiIcon
    private lateinit var batteryIcon: BatteryIcon
    private lateinit var batteryText: TextView
    private lateinit var timeText: TextView
    private lateinit var dateText: TextView
    private var startMenu: View? = null
    private var windowMenu: View? = null
    private var quickPanel: View? = null
    private var quickClosedByOutsideAt = 0L
    private var apps: List<LauncherApp> = emptyList()
    private var tasks: List<TaskInfoData> = emptyList()
    /** Bounds before snapping, to restore (task id -> bounds). Main thread. */
    private val restoreBounds = HashMap<Int, Rect>()
    /** Where each window was snapped, so Win+arrows can walk between halves and quarters. Main thread. */
    private val snapState = HashMap<Int, Snap>()

    /**
     * The row: every open app side by side in phone-wide columns (one column when the desktop is
     * turned tall). Those outside the view are hidden and come back when the row scrolls. A window
     * the user snapped, maximized or minimized is not in it. Replaced on the main thread only.
     */
    @Volatile private var row: List<Int> = emptyList() // also read by the input and worker threads
    /** Windows the user minimized (the row also minimizes, to hide what is scrolled away). */
    private val userMinimized = HashSet<Int>()
    private lateinit var stripControls: LinearLayout
    private lateinit var stripLabel: TextView
    /** Windows the user put in "full screen without header" mode; keepTaskbarFree leaves them alone. */
    private val appFullscreen: MutableSet<Int> = java.util.concurrent.ConcurrentHashMap.newKeySet()

    /** Worker thread: bounds seen at the previous poll, to leave windows alone while being dragged. */
    private val lastBounds = HashMap<Int, Rect>()
    @Volatile private var closed = false

    private val batteryReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
            val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
            if (level < 0 || !::batteryIcon.isInitialized) return
            val percent = level * 100 / scale
            batteryIcon.percent = percent
            batteryIcon.charging = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
            batteryText.text = "$percent%"
        }
    }

    /** Main thread. Throws if the desktop display cannot be used. */
    fun start() {
        // Some ROMs ignore this (iQOO). The taskbar is not an overlay, so carry on without it;
        // the menus explain the missing permission when they are opened.
        runCatching { service.allowOverlay() }.onFailure { Log.w(TAG, "allowOverlay: ${it.message}") }
        val display = appContext.getSystemService(DisplayManager::class.java).getDisplay(displayId)
            ?: throw IllegalStateException("display $displayId not visible to the app")
        val windowContext = appContext.createDisplayContext(display)
            .createWindowContext(WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null)
        ui = ContextThemeWrapper(windowContext, android.R.style.Theme_DeviceDefault)
        wm = ui.getSystemService(WindowManager::class.java)
        pendingSlot?.get()?.let { attachTaskbar(it) }
        appContext.registerReceiver(batteryReceiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        main.post(clockTick)
        bg.post(poll)
        bg.post { val loaded = AppCatalog.load(appContext); main.post { apps = loaded } }
        current = this
        Log.i(TAG, "desktop shell on display $displayId (${width}x$height)")
    }

    fun close() {
        if (closed) return
        closed = true
        if (current === this) current = null
        main.removeCallbacksAndMessages(null)
        runCatching { appContext.unregisterReceiver(batteryReceiver) }
        worker.quitSafely()
        launcher.shutdownNow()
        main.post {
            listOfNotNull(quickPanel, windowMenu, startMenu, fullscreenBar).forEach { runCatching { wm.removeView(it) } }
            (taskbar?.parent as? ViewGroup)?.removeView(taskbar)
            windowMenu = null
            startMenu = null
            quickPanel = null
            taskbar = null
        }
    }

    // --- look ----------------------------------------------------------------------------

    private fun dp(value: Float) = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, ui.resources.displayMetrics).toInt()

    private fun panel(radius: Float, alpha: Int = 215) = GradientDrawable().apply {
        cornerRadius = radius
        setColor(Color.argb(alpha, 12, 36, 31))
        setStroke(1, Color.argb(40, 255, 255, 255))
    }

    private fun overlayParams(w: Int, h: Int, focusable: Boolean, blur: Boolean) = WindowManager.LayoutParams(
        w, h,
        WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
        (if (focusable) 0 else WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE) or
            // Without NOT_TOUCH_MODAL a focusable overlay (Start menu) swallows every click on the
            // display, including the Start button that should close it.
            WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
            WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH or
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
            (if (blur && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) WindowManager.LayoutParams.FLAG_BLUR_BEHIND else 0),
        PixelFormat.TRANSLUCENT,
    ).apply {
        // Frosted glass where the device supports cross-window blur; otherwise the panel color alone.
        if (blur && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) blurBehindRadius = dp(28f)
    }

    private fun label(text: String, size: Float, alpha: Int = 255) = TextView(ui).apply {
        this.text = text
        textSize = size
        setTextColor(Color.argb(alpha, 255, 255, 255))
        isSingleLine = true
        ellipsize = TextUtils.TruncateAt.END
        DeskTokens.applyFont(appContext, this, 450)
    }

    /** One look for every text button on the desktop: rounded, outlined, medium weight. */
    private fun deskButton(text: String, size: Float, fill: Int = Color.argb(30, 255, 255, 255)) = label(text, size).apply {
        gravity = Gravity.CENTER
        DeskTokens.applyFont(appContext, this, 600)
        setPadding(dp(14f), dp(10f), dp(14f), dp(10f))
        background = GradientDrawable().apply {
            cornerRadius = dp(DeskTokens.RADIUS_SMALL).toFloat()
            setColor(fill)
            setStroke(1, Color.argb(48, 255, 255, 255))
        }
        foreground = hoverBackground(dp(DeskTokens.RADIUS_SMALL).toFloat())
    }

    // --- overlay windows -----------------------------------------------------------------

    /**
     * The only place that adds an overlay window. Without the permission addView throws
     * BadTokenException, which would end the app process and the laptop session with it.
     * Returns false if the window is not shown. Main thread.
     */
    private fun addOverlay(view: View, params: WindowManager.LayoutParams): Boolean {
        try {
            wm.addView(view, params)
            return true
        } catch (e: WindowManager.BadTokenException) {
            Log.w(TAG, "overlay refused: ${e.message}")
        } catch (e: SecurityException) {
            Log.w(TAG, "overlay refused: ${e.message}")
        }
        explainOverlayPermission()
        return false
    }

    /** Opens [OverlayPermissionActivity], an ordinary window, on the desktop. Any thread. */
    private fun explainOverlayPermission() {
        runCatching {
            launcher.execute {
                runCatching { service.launchApp(OverlayPermissionActivity.COMPONENT, displayId, true) }
                    .onFailure { Log.w(TAG, "overlay explanation: ${it.message}") }
                bg.post { pollOnce() }
            }
        }
    }

    // --- taskbar -------------------------------------------------------------------------

    /**
     * Puts the taskbar into [slot], the bottom strip of [DesktopActivity]. The taskbar is part of
     * the desktop activity, not an overlay: apps such as Settings or banking apps hide every
     * other app's overlay while they are shown (Han got stuck without a taskbar, 2026-09-28).
     * Windows are kept off this strip (keepTaskbarFree). Main thread.
     */
    private fun attachTaskbar(slot: FrameLayout) {
        (taskbar?.parent as? ViewGroup)?.removeView(taskbar)
        buildTaskbar(slot)
        updateStatus()
        renderTasks()
    }

    private var centerGroup: View? = null
    private var tileButton: View? = null
    private var trayDetails: List<View> = emptyList()

    /**
     * A tall desktop is only as wide as the phone: the buttons start at the left, the tray keeps
     * just the time, and "arrange windows" and the row arrows (nothing to arrange) are left out.
     */
    private fun shapeTaskbar() {
        val center = centerGroup ?: return
        center.layoutParams = (center.layoutParams as FrameLayout.LayoutParams).apply {
            gravity = if (portrait) Gravity.START or Gravity.CENTER_VERTICAL else Gravity.CENTER
        }
        val shown = if (portrait) View.GONE else View.VISIBLE
        tileButton?.visibility = shown
        trayDetails.forEach { it.visibility = shown }
        stripControls.visibility = if (!portrait && row.size > columns) View.VISIBLE else View.GONE
    }

    private fun buildTaskbar(slot: FrameLayout) {
        val bar = FrameLayout(ui).apply { background = panel(0f, alpha = 225) }

        val center = LinearLayout(ui).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val start = ImageView(ui).apply {
            setImageDrawable(StartIcon())
            background = hoverBackground(dp(22f).toFloat())
            contentDescription = "Start"
            setOnClickListener { toggleStartMenu() }
        }
        center.addView(start, LinearLayout.LayoutParams(dp(44f), dp(44f)).apply { marginEnd = dp(4f) })
        val tile = ImageView(ui).apply {
            setImageDrawable(TileIcon())
            background = hoverBackground(dp(22f).toFloat())
            contentDescription = tr("Susun semua jendela", "Arrange all windows")
            setOnClickListener { hideStartMenu(); tileAll() }
        }
        center.addView(tile, LinearLayout.LayoutParams(dp(44f), dp(44f)).apply { marginEnd = dp(4f) })
        stripControls = LinearLayout(ui).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            visibility = View.GONE
        }
        fun arrow(text: String, delta: Int) = label(text, 18f).apply {
            gravity = Gravity.CENTER
            background = hoverBackground(dp(15f).toFloat())
            setOnClickListener { scrollStrip(delta) }
        }
        stripControls.addView(arrow("‹", -1), LinearLayout.LayoutParams(dp(30f), dp(44f)))
        stripLabel = label("", 11f, 200).apply { gravity = Gravity.CENTER }
        stripControls.addView(stripLabel, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44f)))
        stripControls.addView(arrow("›", 1), LinearLayout.LayoutParams(dp(30f), dp(44f)))
        center.addView(stripControls, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44f)).apply { marginEnd = dp(10f) })
        taskButtons = LinearLayout(ui).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        center.addView(taskButtons)
        centerGroup = center
        tileButton = tile
        bar.addView(center, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48f), Gravity.CENTER))

        val tray = LinearLayout(ui).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16f), 0, dp(16f), 0)
            background = hoverBackground(dp(22f).toFloat())
            setOnClickListener { toggleQuickPanel(this) }
        }
        wifiIcon = WifiIcon()
        tray.addView(ImageView(ui).apply { setImageDrawable(wifiIcon) }, LinearLayout.LayoutParams(dp(20f), dp(20f)).apply { marginEnd = dp(10f) })
        batteryIcon = BatteryIcon()
        tray.addView(ImageView(ui).apply { setImageDrawable(batteryIcon) }, LinearLayout.LayoutParams(dp(26f), dp(20f)).apply { marginEnd = dp(4f) })
        batteryText = label("", 12f, 230)
        tray.addView(batteryText, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(14f) })
        val clock = LinearLayout(ui).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.END }
        timeText = label("", 13f).apply { gravity = Gravity.END }
        dateText = label("", 11f, 190).apply { gravity = Gravity.END }
        clock.addView(timeText)
        clock.addView(dateText)
        tray.addView(clock)
        bar.addView(tray, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(44f), Gravity.END or Gravity.CENTER_VERTICAL).apply { marginEnd = dp(10f) })

        // Mouse wheel over the taskbar scrolls the window strip.
        bar.setOnGenericMotionListener { _, e ->
            if (e.actionMasked == MotionEvent.ACTION_SCROLL && row.size > columns) {
                val v = e.getAxisValue(MotionEvent.AXIS_VSCROLL) + e.getAxisValue(MotionEvent.AXIS_HSCROLL)
                if (v != 0f) scrollStrip(if (v < 0) 1 else -1)
                true
            } else {
                false
            }
        }
        trayDetails = listOf(batteryText, dateText, tray.getChildAt(0), tray.getChildAt(1))
        shapeTaskbar()
        slot.removeAllViews()
        slot.addView(bar, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        taskbar = bar
    }

    /** Front-most app window that is shown, or null. */
    private fun topTask(): TaskInfoData? = tasks.firstOrNull { it.visible && !it.minimized && !isDesktop(it) }

    private fun isDesktop(t: TaskInfoData) = t.packageName == appContext.packageName && t.activity == DESKTOP_CLASS

    private fun renderTasks() {
        if (!::taskButtons.isInitialized) return
        taskButtons.removeAllViews()
        val top = topTask()
        tasks.filter { !isDesktop(it) }.sortedBy { it.taskId }.forEach { task ->
            val focused = task.taskId == top?.taskId
            val button = FrameLayout(ui).apply {
                background = hoverBackground(dp(22f).toFloat(), selected = focused)
                contentDescription = task.packageName
                setOnClickListener { onTaskClicked(task) }
                // Right click (mouse secondary button) opens the window menu.
                setOnContextClickListener { showWindowMenu(task, it); true }
            }
            val icon = runCatching { appContext.packageManager.getApplicationIcon(task.packageName) }.getOrNull()
            button.addView(ImageView(ui).apply {
                setImageDrawable(icon)
                alpha = if (task.taskId in userMinimized) 0.5f else 1f
            }, FrameLayout.LayoutParams(dp(28f), dp(28f), Gravity.CENTER))
            // Running indicator: a wide accent pill for the focused window, a dot for the others.
            button.addView(View(ui).apply {
                background = GradientDrawable().apply {
                    cornerRadius = dp(2f).toFloat()
                    setColor(if (focused) DeskTokens.GLOW else Color.argb(150, 255, 255, 255))
                }
            }, FrameLayout.LayoutParams(dp(if (focused) 16f else 6f), dp(3f), Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(2f) })
            taskButtons.addView(button, LinearLayout.LayoutParams(dp(44f), dp(44f)).apply { marginEnd = dp(4f) })
        }
    }

    private fun onTaskClicked(task: TaskInfoData) {
        hideStartMenu()
        hideWindowMenu()
        val id = task.taskId
        val isTop = topTask()?.taskId == id
        if (userMinimized.remove(id)) {
            sync(focus = id)
            if (id !in row) bg.post { runCatching { service.focusTask(displayId, id) }; pollOnce() }
            return
        }
        val index = row.indexOf(id)
        if (index >= 0 && !isTop) return scrollRowTo(index, id)
        if (isTop) {
            userMinimized += id
            sync()
        }
        bg.post {
            runCatching {
                if (isTop) service.minimizeTask(displayId, id) else service.focusTask(displayId, id)
            }.onFailure { Log.w(TAG, "task ${task.taskId} click", it) }
            pollOnce()
        }
    }

    private fun closeTask(task: TaskInfoData) {
        bg.post {
            runCatching { service.closeTask(task.taskId) }.onFailure { Log.w(TAG, "close ${task.taskId}", it) }
            pollOnce()
        }
    }

    private val poll = object : Runnable {
        override fun run() {
            if (closed) return
            pollOnce()
            bg.postDelayed(this, POLL_MS)
        }
    }

    /** Worker thread. */
    private fun pollOnce() {
        val fresh = runCatching { service.listTasks(displayId) }.getOrElse {
            Log.w(TAG, "listTasks: ${it.message}")
            return
        }
        keepTaskbarFree(fresh)
        keepRowPlaced(fresh)
        main.post {
            if (closed || fresh == tasks) return@post
            tasks = fresh
            val top = topTask()
            if (top != null && top.taskId in appFullscreen) {
                if (fullscreenBar == null) showFullscreenBar(top.taskId)
            } else {
                hideFullscreenBar()
            }
            val ids = fresh.map { it.taskId }.toSet()
            appFullscreen.retainAll(ids)
            userMinimized.retainAll(ids)
            sync()
            renderTasks()
        }
    }

    /**
     * Worker thread. The taskbar must stay usable (Han, 2026-09-27): a window that went fullscreen
     * becomes a maximized freeform window above the taskbar, and a window left overlapping the
     * taskbar (same bounds on two polls, so not while it is being dragged) is moved up.
     */
    private fun keepTaskbarFree(fresh: List<TaskInfoData>) {
        val usableBottom = height - dp(TASKBAR_DP)
        val seen = HashMap<Int, Rect>()
        for (t in fresh) {
            // makeFreeform may turn the whole display freeform (iQOO), which shrinks the desktop
            // itself, and the taskbar with it, into a small window. Keep it fullscreen.
            if (isDesktop(t) && t.windowingMode != WINDOWING_MODE_FULLSCREEN) {
                runCatching { service.setTaskWindowing(displayId, t.taskId, WINDOWING_MODE_FULLSCREEN, 0, 0, width, height) }
                    .onFailure { Log.w(TAG, "desktop fullscreen: ${it.message}") }
            }
            if (isDesktop(t) || t.minimized || !t.visible || t.activity == TEST_PATTERN_CLASS || t.taskId in appFullscreen) continue
            val r = Rect(t.left, t.top, t.right, t.bottom)
            seen[t.taskId] = r
            when {
                t.windowingMode == WINDOWING_MODE_FULLSCREEN -> {
                    val m = bounds(Snap.MAXIMIZE)!!
                    runCatching { service.makeFreeform(displayId, t.taskId, m.left, m.top, m.right, m.bottom) }
                        .onFailure { Log.w(TAG, "makeFreeform ${t.taskId}: ${it.message}") }
                }
                t.windowingMode == WINDOWING_MODE_FREEFORM && r.bottom > usableBottom && lastBounds[t.taskId] == r -> {
                    val h = minOf(r.height(), usableBottom - SNAP_GAP_PX * 2)
                    val top = (usableBottom - SNAP_GAP_PX - h).coerceAtLeast(SNAP_GAP_PX)
                    runCatching { service.resizeTask(t.taskId, r.left, top, r.right, top + h) }
                }
            }
        }
        lastBounds.clear()
        lastBounds.putAll(seen)
    }

    /** Corrections sent per window since the row last moved it. Worker thread. */
    private val rowRetries = HashMap<Int, Int>()

    /**
     * Worker thread. A newly opened app may apply its own window bounds after the row placed it
     * (Notes on I2405 jumped back to the middle, over its neighbour): place it again. A few tries
     * only, so an app that refuses the column size is not resized forever.
     */
    private fun keepRowPlaced(fresh: List<TaskInfoData>) {
        if (animating) return
        var moved = false
        for (t in fresh) {
            val left = stripPlaced[t.taskId] ?: continue
            if (!t.visible || t.minimized) continue
            if (t.left == left && t.right - t.left == columnWidth - 2 * SNAP_GAP_PX) {
                rowRetries.remove(t.taskId)
            } else if ((rowRetries[t.taskId] ?: 0) < ROW_RETRIES) {
                rowRetries.merge(t.taskId, 1, Int::plus)
                stripPlaced.remove(t.taskId)
                moved = true
            }
        }
        if (moved) renderStrip()
    }

    private val clockTick = object : Runnable {
        override fun run() {
            updateStatus()
            main.postDelayed(this, 15_000)
        }
    }

    @Suppress("DEPRECATION") // WifiManager.connectionInfo: signal level only, no location needed.
    private fun updateStatus() {
        if (!::timeText.isInitialized) return
        val cm = appContext.getSystemService(ConnectivityManager::class.java)
        val caps = runCatching { cm.getNetworkCapabilities(cm.activeNetwork) }.getOrNull()
        wifiIcon.bars = when {
            caps == null || !caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> -1
            else -> runCatching {
                WifiManager.calculateSignalLevel(appContext.getSystemService(WifiManager::class.java).connectionInfo.rssi, 4).coerceIn(1, 3)
            }.getOrDefault(3)
        }
        val now = Date()
        timeText.text = SimpleDateFormat("HH:mm", Locale.getDefault()).format(now)
        dateText.text = SimpleDateFormat("d MMM yyyy", Locale.getDefault()).format(now)
    }

    // --- menus vs. apps that hide overlays ------------------------------------------------

    /** Tasks minimized so a menu could be seen; shown again when the menu closes. Main thread. */
    private val suspended = mutableListOf<Int>()

    /**
     * Menus are overlays. Settings, banking apps and similar hide other apps' overlays while they
     * are on screen, so after a menu opens those windows are minimized (ADR-008). Main thread.
     */
    private fun revealMenu() {
        bg.post {
            val blockers = runCatching { service.overlayBlockers(displayId) }.getOrElse {
                Log.w(TAG, "overlayBlockers: ${it.message}")
                IntArray(0)
            }
            if (blockers.isEmpty()) return@post
            blockers.forEach { id -> runCatching { service.minimizeTask(displayId, id) } }
            main.post { suspended += blockers.toList() }
            pollOnce()
        }
    }

    /** A menu closed without opening something else: bring back what [revealMenu] hid. Main thread. */
    private fun restoreSuspended() {
        if (suspended.isEmpty() || startMenu != null || quickPanel != null || windowMenu != null) return
        val ids = suspended.toList()
        suspended.clear()
        bg.post {
            ids.forEach { id -> runCatching { service.focusTask(displayId, id) } }
            pollOnce()
        }
    }

    // --- quick panel (click on Wi-Fi / battery / clock) -----------------------------------

    private fun hideQuickPanel() {
        quickPanel?.let { runCatching { wm.removeView(it) } }
        quickPanel = null
        restoreSuspended()
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun toggleQuickPanel(anchor: View) {
        if (quickPanel != null) return hideQuickPanel()
        if (android.os.SystemClock.uptimeMillis() - quickClosedByOutsideAt < REOPEN_GUARD_MS) return
        hideStartMenu()
        hideWindowMenu()
        val panel = LinearLayout(ui).apply {
            orientation = LinearLayout.VERTICAL
            background = panel(dp(DeskTokens.RADIUS_CARD).toFloat(), alpha = 236)
            setPadding(dp(18f), dp(16f), dp(18f), dp(14f))
        }
        val now = Date()
        panel.addView(label(SimpleDateFormat("HH:mm", Locale.getDefault()).format(now), 30f))
        panel.addView(label(SimpleDateFormat("EEEE, d MMMM yyyy", Locale.getDefault()).format(now), 13f, 190))

        fun row(title: String, value: String) = LinearLayout(ui).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, dp(12f), 0, 0)
            addView(label(title, 13f, 170), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(label(value, 13f))
        }
        val cm = appContext.getSystemService(ConnectivityManager::class.java)
        val caps = runCatching { cm.getNetworkCapabilities(cm.activeNetwork) }.getOrNull()
        val network = when {
            caps == null -> tr("Tidak tersambung", "Not connected")
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> tr("Wi-Fi, sinyal ${wifiIcon.bars}/3", "Wi-Fi, signal ${wifiIcon.bars}/3")
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> tr("Data seluler", "Mobile data")
            else -> tr("Tersambung", "Connected")
        }
        panel.addView(row(tr("Jaringan", "Network"), network))
        panel.addView(row(tr("Baterai HP", "Phone battery"), "${batteryIcon.percent}%" + if (batteryIcon.charging) tr(" · mengisi", " · charging") else ""))

        // Media volume of the phone (sound still plays on the phone until audio streaming, M8).
        val audio = appContext.getSystemService(android.media.AudioManager::class.java)
        val stream = android.media.AudioManager.STREAM_MUSIC
        panel.addView(label(tr("Volume media", "Media volume"), 13f, 170).apply { setPadding(0, dp(14f), 0, dp(4f)) })
        panel.addView(android.widget.SeekBar(ui).apply {
            max = audio.getStreamMaxVolume(stream)
            progress = audio.getStreamVolume(stream)
            setOnSeekBarChangeListener(object : android.widget.SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(bar: android.widget.SeekBar?, value: Int, fromUser: Boolean) {
                    if (fromUser) runCatching { audio.setStreamVolume(stream, value, 0) }
                }
                override fun onStartTrackingTouch(bar: android.widget.SeekBar?) = Unit
                override fun onStopTrackingTouch(bar: android.widget.SeekBar?) = Unit
            })
            progressTintList = android.content.res.ColorStateList.valueOf(DeskTokens.GLOW)
            thumbTintList = android.content.res.ColorStateList.valueOf(DeskTokens.GLOW)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        val buttons = LinearLayout(ui).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(14f), 0, 0) }
        fun button(text: String, component: String) {
            buttons.addView(deskButton(text, 12f).apply {
                setOnClickListener { suspended.clear(); hideQuickPanel(); openSettings(component) }
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(6f) })
        }
        button("Wi-Fi", SETTINGS_WIFI)
        button(tr("Baterai", "Battery"), SETTINGS_BATTERY)
        button(tr("Pengaturan", "Settings"), SETTINGS_MAIN)
        panel.addView(buttons)

        panel.setOnTouchListener { _, e ->
            if (e.actionMasked == MotionEvent.ACTION_OUTSIDE) {
                quickClosedByOutsideAt = android.os.SystemClock.uptimeMillis()
                hideQuickPanel()
                true
            } else {
                false
            }
        }
        val shown = addOverlay(panel, overlayParams(dp(340f), ViewGroup.LayoutParams.WRAP_CONTENT, focusable = false, blur = true).apply {
            gravity = Gravity.BOTTOM or Gravity.END
            x = dp(8f)
            y = dp(TASKBAR_DP + 8f)
        })
        if (!shown) return
        quickPanel = panel
        revealMenu()
    }

    /** Opens a phone settings page as a window on the desktop; falls back to the main page. */
    private fun openSettings(component: String) {
        runCatching {
            launcher.execute {
                runCatching { service.launchApp(component, displayId, true) }
                    .recoverCatching { service.launchApp(SETTINGS_MAIN, displayId, true) }
                    .onFailure { Log.w(TAG, "settings $component: ${it.message}") }
                bg.post { pollOnce() }
            }
        }
    }

    // --- window menu & snapping ----------------------------------------------------------

    private var windowMenuTask = -1
    private var windowMenuClosedByOutsideAt = 0L

    private fun showWindowMenu(task: TaskInfoData, anchor: View) {
        // Right click on the same button again closes the menu instead of reopening it.
        val justClosed = android.os.SystemClock.uptimeMillis() - windowMenuClosedByOutsideAt < REOPEN_GUARD_MS
        if (justClosed && windowMenuTask == task.taskId) return
        hideWindowMenu()
        windowMenuTask = task.taskId
        hideStartMenu()
        val menu = LinearLayout(ui).apply {
            orientation = LinearLayout.VERTICAL
            background = panel(dp(DeskTokens.RADIUS_CONTROL).toFloat(), alpha = 236)
            setPadding(dp(6f), dp(6f), dp(6f), dp(6f))
        }
        val appName = runCatching {
            appContext.packageManager.getApplicationLabel(appContext.packageManager.getApplicationInfo(task.packageName, 0)).toString()
        }.getOrDefault(task.packageName)
        menu.addView(label(appName, 12f, 150).apply { setPadding(dp(10f), dp(4f), dp(10f), dp(6f)) })
        fun item(text: String, action: () -> Unit) {
            menu.addView(label(text, 14f).apply {
                setPadding(dp(14f), dp(9f), dp(24f), dp(9f))
                if (text == tr("Tutup", "Close")) setTextColor(DeskTokens.DANGER)
                background = hoverBackground(dp(10f).toFloat())
                setOnClickListener { hideWindowMenu(); action() }
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        item(tr("Kiri                      Win+←", "Left                        Win+←")) { snap(task.taskId, Snap.LEFT) }
        item(tr("Kanan                   Win+→", "Right                     Win+→")) { snap(task.taskId, Snap.RIGHT) }
        item(tr("Kiri atas / Kanan atas", "Top left / Top right")) { snap(task.taskId, if (snapState[task.taskId] == Snap.TOP_LEFT) Snap.TOP_RIGHT else Snap.TOP_LEFT) }
        item(tr("Kiri bawah / Kanan bawah", "Bottom left / Bottom right")) { snap(task.taskId, if (snapState[task.taskId] == Snap.BOTTOM_LEFT) Snap.BOTTOM_RIGHT else Snap.BOTTOM_LEFT) }
        item(tr("Sepertiga (kiri → tengah → kanan)", "Third (left → middle → right)")) {
            val next = when (snapState[task.taskId]) {
                Snap.LEFT_THIRD -> Snap.CENTER_THIRD
                Snap.CENTER_THIRD -> Snap.RIGHT_THIRD
                else -> Snap.LEFT_THIRD
            }
            snap(task.taskId, next)
        }
        item(tr("Maksimalkan          Win+↑", "Maximize                 Win+↑")) { snap(task.taskId, Snap.MAXIMIZE) }
        item(if (task.taskId in appFullscreen) tr("Keluar layar penuh", "Exit full screen") else tr("Layar penuh tanpa header", "Full screen without header")) { toggleAppFullscreen(task.taskId) }
        item(tr("Susun semua jendela", "Arrange all windows")) { tileAll() }
        item(if (task.minimized) tr("Tampilkan", "Show") else "Minimize") { onTaskClicked(task.copy(minimized = !task.minimized)) }
        item(tr("Tutup", "Close")) { closeTask(task) }
        menu.setOnTouchListener { _, e ->
            if (e.actionMasked == MotionEvent.ACTION_OUTSIDE) {
                windowMenuClosedByOutsideAt = android.os.SystemClock.uptimeMillis()
                hideWindowMenu()
                true
            } else {
                false
            }
        }

        val location = IntArray(2).also { anchor.getLocationOnScreen(it) }
        val shown = addOverlay(menu, overlayParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, focusable = false, blur = true).apply {
            gravity = Gravity.BOTTOM or Gravity.START
            x = (location[0] - dp(8f)).coerceAtLeast(dp(6f))
            y = dp(TASKBAR_DP + 6f)
        })
        if (!shown) return
        windowMenu = menu
        revealMenu()
    }

    fun hideWindowMenu() {
        main.post {
            windowMenu?.let { runCatching { wm.removeView(it) } }
            windowMenu = null
            restoreSuspended()
        }
    }

    /**
     * Win+arrows on the front-most window, like Windows: ← / → halves, then ↑ / ↓ from a half
     * make a quarter; ↑ maximizes, ↓ restores (or minimizes a window that was not snapped).
     * Any thread.
     */
    fun snapFocused(key: Snap) {
        main.post {
            val top = topTask() ?: return@post
            val current = snapState[top.taskId]
            val next = when (key) {
                Snap.LEFT -> when (current) {
                    Snap.TOP_RIGHT -> Snap.TOP_LEFT
                    Snap.BOTTOM_RIGHT -> Snap.BOTTOM_LEFT
                    else -> Snap.LEFT
                }
                Snap.RIGHT -> when (current) {
                    Snap.TOP_LEFT -> Snap.TOP_RIGHT
                    Snap.BOTTOM_LEFT -> Snap.BOTTOM_RIGHT
                    else -> Snap.RIGHT
                }
                Snap.MAXIMIZE -> when (current) {
                    Snap.LEFT -> Snap.TOP_LEFT
                    Snap.RIGHT -> Snap.TOP_RIGHT
                    Snap.BOTTOM_LEFT -> Snap.LEFT
                    Snap.BOTTOM_RIGHT -> Snap.RIGHT
                    else -> Snap.MAXIMIZE
                }
                else -> when (current) { // Win+↓
                    Snap.LEFT -> Snap.BOTTOM_LEFT
                    Snap.RIGHT -> Snap.BOTTOM_RIGHT
                    Snap.TOP_LEFT -> Snap.LEFT
                    Snap.TOP_RIGHT -> Snap.RIGHT
                    null -> return@post onTaskClicked(top) // not snapped: minimize
                    else -> Snap.RESTORE
                }
            }
            snap(top.taskId, next)
        }
    }

    /**
     * "Full screen without header": the app gets the whole desktop above the taskbar in the
     * fullscreen windowing mode, which has no window header (caption). The taskbar stays usable.
     * Main thread.
     */
    fun toggleAppFullscreen(taskId: Int) {
        val task = tasks.firstOrNull { it.taskId == taskId } ?: return
        // Full screen covers the taskbar; without the overlay bar there would be no way back.
        if (taskId !in appFullscreen && !Settings.canDrawOverlays(appContext)) return explainOverlayPermission()
        val usable = height - dp(TASKBAR_DP)
        bg.post {
            runCatching {
                if (taskId in appFullscreen) {
                    main.post { hideFullscreenBar() }
                    appFullscreen -= taskId
                    val r = restoreBounds.remove(taskId) ?: bounds(Snap.MAXIMIZE)!!
                    service.setTaskWindowing(displayId, taskId, WINDOWING_MODE_FREEFORM, r.left, r.top, r.right, r.bottom)
                } else {
                    restoreBounds.putIfAbsent(taskId, Rect(task.left, task.top, task.right, task.bottom))
                    appFullscreen += taskId
                    // Fullscreen mode ignores bounds (tested: it always covers the taskbar), so the
                    // fullscreen bar (overlay) gives the way back.
                    service.setTaskWindowing(displayId, taskId, WINDOWING_MODE_FULLSCREEN, 0, 0, width, usable)
                }
                service.focusTask(displayId, taskId)
                if (taskId in appFullscreen) main.post { showFullscreenBar(taskId) }
            }.onFailure { Log.w(TAG, "fullscreen $taskId: ${it.message}") }
            pollOnce()
        }
    }

    private var fullscreenBar: View? = null

    /**
     * Small bar at the bottom centre while an app is full screen (it covers the taskbar): Start,
     * leave full screen, minimize. Faint until the mouse is over it. Main thread.
     */
    @SuppressLint("ClickableViewAccessibility")
    private fun showFullscreenBar(taskId: Int) {
        hideFullscreenBar()
        val bar = LinearLayout(ui).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = panel(dp(20f).toFloat(), alpha = 230)
            setPadding(dp(6f), dp(4f), dp(6f), dp(4f))
            alpha = 0.35f
            setOnHoverListener { v, e ->
                when (e.actionMasked) {
                    MotionEvent.ACTION_HOVER_ENTER -> v.animate().alpha(1f).setDuration(120).start()
                    MotionEvent.ACTION_HOVER_EXIT -> v.animate().alpha(0.35f).setDuration(300).start()
                }
                false
            }
        }
        bar.addView(ImageView(ui).apply {
            setImageDrawable(StartIcon())
            background = hoverBackground(dp(8f).toFloat())
            setOnClickListener { toggleStartMenu() }
        }, LinearLayout.LayoutParams(dp(36f), dp(36f)))
        fun action(text: String, block: () -> Unit) = bar.addView(deskButton(text, 13f).apply {
            setPadding(dp(14f), 0, dp(14f), 0)
            setOnClickListener { block() }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(36f)).apply { marginStart = dp(6f) })
        action(tr("Keluar layar penuh", "Exit full screen")) { toggleAppFullscreen(taskId) }
        action("Minimize") {
            val task = tasks.firstOrNull { it.taskId == taskId }
            if (task != null) onTaskClicked(task.copy(minimized = false)) // top window -> minimize
        }
        val shown = addOverlay(bar, overlayParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, focusable = false, blur = true).apply {
            gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
            y = dp(6f)
        })
        if (shown) fullscreenBar = bar
    }

    private fun hideFullscreenBar() {
        fullscreenBar?.let { runCatching { wm.removeView(it) } }
        fullscreenBar = null
    }

    /** Win+F: full screen without header for the front window. Any thread. */
    fun toggleFocusedFullscreen() {
        main.post { topTask()?.let { toggleAppFullscreen(it.taskId) } }
    }

    /**
     * Area of a grid cell in display pixels. One UI turns a freeform window that touches the
     * screen edges into its own split screen and moves it to the phone's display, so every cell
     * keeps a small gap (ADR-008).
     */
    private fun cell(col: Int, cols: Int, row: Int, rows: Int, colSpan: Int = 1): Rect {
        val g = SNAP_GAP_PX
        val usable = height - dp(TASKBAR_DP)
        val cw = width / cols
        val rh = usable / rows
        return Rect(col * cw + g, row * rh + g, (col + colSpan) * cw - g, (row + 1) * rh - g)
    }

    private fun bounds(snap: Snap): Rect? = when (snap) {
        Snap.LEFT -> cell(0, 2, 0, 1)
        Snap.RIGHT -> cell(1, 2, 0, 1)
        Snap.MAXIMIZE -> cell(0, 1, 0, 1)
        Snap.TOP_LEFT -> cell(0, 2, 0, 2)
        Snap.TOP_RIGHT -> cell(1, 2, 0, 2)
        Snap.BOTTOM_LEFT -> cell(0, 2, 1, 2)
        Snap.BOTTOM_RIGHT -> cell(1, 2, 1, 2)
        Snap.LEFT_THIRD -> cell(0, 3, 0, 1)
        Snap.CENTER_THIRD -> cell(1, 3, 0, 1)
        Snap.RIGHT_THIRD -> cell(2, 3, 0, 1)
        Snap.RESTORE -> null
    }

    /** Main thread. */
    private fun snap(taskId: Int, snap: Snap) {
        val task = tasks.firstOrNull { it.taskId == taskId } ?: return
        if (portrait) return // one app fills a tall desktop
        userMinimized.remove(taskId)
        val target = if (snap == Snap.RESTORE) {
            // Back into the row.
            snapState.remove(taskId)
            restoreBounds.remove(taskId)
            return sync(focus = taskId)
        } else {
            restoreBounds.putIfAbsent(taskId, Rect(task.left, task.top, task.right, task.bottom))
            snapState[taskId] = snap
            bounds(snap)!!
        }
        sync() // a snapped window leaves the row
        move(listOf(task to target))
    }

    /** tr("Susun semua jendela", "Arrange all windows"): every window, also snapped and minimized ones, back into the row. */
    fun tileAll() {
        main.post {
            snapState.clear()
            restoreBounds.clear()
            userMinimized.clear()
            sync(focus = topTask()?.taskId, force = true)
        }
    }

    /** The desktop display was turned: lay the same windows out for the new shape. Main thread. */
    fun resize(newWidth: Int, newHeight: Int) {
        val focus = topTask()?.taskId
        hideStartMenu()
        hideWindowMenu()
        hideQuickPanel()
        hideFullscreenBar()
        width = newWidth
        height = newHeight
        shapeTaskbar()
        appFullscreen.clear()
        snapState.clear()
        restoreBounds.clear()
        // Give the system a moment to apply the new display size before placing windows in it.
        main.postDelayed({ sync(focus, force = true) }, RESIZE_SETTLE_MS)
    }

    /**
     * Main thread: brings [row] in line with the open windows and lays it out if it changed.
     * [focus] is scrolled into view and brought to the front.
     */
    private fun sync(focus: Int? = null, force: Boolean = false) {
        val open = tasks.filter {
            !isDesktop(it) && it.activity != TEST_PATTERN_CLASS && it.taskId !in userMinimized &&
                it.taskId !in snapState && it.taskId !in appFullscreen
        }.map { it.taskId }.toSet()
        val kept = row.filter { it in open }
        val added = (open - kept.toSet()).sorted()
        val next = kept + added
        if (!force && next == row) return
        row = next
        val target = focus ?: added.lastOrNull()
        if (::stripControls.isInitialized) stripControls.visibility = if (!portrait && next.size > columns) View.VISIBLE else View.GONE
        val visible = tasks.filter { it.visible && !it.minimized }.map { it.taskId }.toSet()
        bg.post {
            stripShown.clear()
            stripShown.addAll(next.filter { it in visible })
            stripPlaced.clear()
            rowRetries.clear()
            lastFirstColumn = -1
            animating = false
            stripX = stripX.coerceIn(0f, maxStripX(next.size))
            target?.let { id ->
                val index = next.indexOf(id)
                if (index >= 0) stripX = columnFor(index, next.size)
            }
            renderStrip()
            target?.let { runCatching { service.focusTask(displayId, it) } }
            pollOnce()
        }
    }

    private fun move(moves: List<Pair<TaskInfoData, Rect>>) {
        bg.post {
            moves.forEach { (task, r) ->
                runCatching {
                    if (task.minimized) service.focusTask(displayId, task.taskId)
                    service.resizeTask(task.taskId, r.left, r.top, r.right, r.bottom)
                }.onFailure { Log.w(TAG, "move ${task.taskId}: ${it.message}") }
            }
            moves.lastOrNull()?.let { (task, _) -> runCatching { service.focusTask(displayId, task.taskId) } }
            pollOnce()
        }
    }

    /** A menu overlay is open: presses belong to it, not to the window under it. */
    val menuOpen: Boolean get() = startMenu != null || windowMenu != null

    private val portrait get() = height > width

    /** Phone-wide columns that fit a wide desktop (about three); a tall one shows one app. */
    private val columns: Int
        get() {
            if (portrait) return 1
            // Resources.getSystem() describes the phone's own screen.
            val phone = android.content.res.Resources.getSystem().displayMetrics
            val phoneWidth = dp(minOf(phone.widthPixels, phone.heightPixels) / phone.density)
            return Math.round(width / phoneWidth.toFloat()).coerceIn(2, 4)
        }

    /** True while the row is wider than the desktop, so sideways scrolling moves it. */
    val stripActive: Boolean get() = !portrait && row.size > columns

    /** A tall desktop keeps horizontal gestures for the app; only the taskbar switches apps there. */
    fun inRow(taskId: Int) = !portrait && taskId in row

    /** Mouse drag on a window of the row: follow the pointer; [endRowDrag] settles. Any thread. */
    fun dragRow(px: Float) {
        bg.post {
            animating = false
            bg.removeCallbacks(settle)
            stripX = (stripX + px).coerceIn(0f, maxStripX(row.size))
            renderStrip()
        }
    }

    fun endRowDrag() {
        bg.post(settle)
    }

    // Strip geometry and motion. Owned by the worker thread (bg), like every service call.
    private var stripX = 0f                  // scroll position in pixels (0 = first column at the left)
    private val stripShown = HashSet<Int>()  // windows currently shown by the strip
    private val stripPlaced = HashMap<Int, Int>() // task -> last left edge sent
    private var animFrom = 0f
    private var animTo = 0f
    private var animStart = 0L
    private var animating = false
    private var lastFirstColumn = -1

    private val columnWidth get() = width / columns
    private fun maxStripX(n: Int) = ((n - columns).coerceAtLeast(0) * columnWidth).toFloat()

    /** The scroll position that brings column [index] into view, moving as little as possible. */
    private fun columnFor(index: Int, n: Int): Float {
        val first = Math.round(stripX / columnWidth)
        val column = when {
            index < first -> index
            index >= first + columns -> index - columns + 1
            else -> first
        }
        return (column * columnWidth).toFloat().coerceIn(0f, maxStripX(n))
    }

    /** Scrolls the strip by [delta] columns with an animation (arrows, wheel notches, Win+Ctrl+←/→). Any thread. */
    fun scrollStrip(delta: Int) {
        bg.post {
            val order = row
            val base = if (animating) animTo else stripX
            val column = Math.round(base / columnWidth) + delta
            animateStrip((column * columnWidth).toFloat().coerceIn(0f, maxStripX(order.size)))
        }
    }

    /**
     * Continuous scroll by [px] pixels (touchpad swipe): the strip follows the fingers, and a
     * short pause afterwards settles it on the nearest column, like the Galaxy desktop. Any thread.
     */
    fun scrollStripBy(px: Float) {
        bg.post {
            val order = row
            animating = false
            bg.removeCallbacks(settle)
            stripX = (stripX + px).coerceIn(0f, maxStripX(order.size))
            Log.d(TAG, "strip by $px -> $stripX")
            renderStrip()
            bg.postDelayed(settle, SETTLE_DELAY_MS)
        }
    }

    private val settle = Runnable {
        val order = row
        animateStrip((Math.round(stripX / columnWidth) * columnWidth).toFloat().coerceIn(0f, maxStripX(order.size)))
    }

    /** Worker thread. */
    private fun animateStrip(target: Float) {
        Log.d(TAG, "strip animate $stripX -> $target")
        bg.removeCallbacks(settle)
        animFrom = stripX
        animTo = target
        animStart = android.os.SystemClock.uptimeMillis()
        if (!animating) {
            animating = true
            bg.post(animFrame)
        }
    }

    private val animFrame = object : Runnable {
        override fun run() {
            if (!animating) return
            val t = ((android.os.SystemClock.uptimeMillis() - animStart) / ANIM_MS.toFloat()).coerceIn(0f, 1f)
            val eased = 1f - (1f - t) * (1f - t) * (1f - t) // ease-out cubic
            stripX = animFrom + (animTo - animFrom) * eased
            renderStrip()
            if (t < 1f) bg.postDelayed(this, FRAME_MS) else { animating = false; pollOnce() }
        }
    }

    /**
     * Worker thread: places every strip window for the current [stripX]. Windows only move (same
     * size), so apps do not re-layout while scrolling. A window mostly outside the screen is
     * hidden (One UI would pull it back on screen), and shown again when it scrolls in.
     */
    private fun renderStrip() {
        val order = row
        val g = SNAP_GAP_PX
        val cw = columnWidth
        val top = g
        val bottom = height - dp(TASKBAR_DP) - g
        // Fewer windows than columns: keep them in the middle.
        val margin = (columns - order.size).coerceAtLeast(0) * cw / 2
        order.forEachIndexed { i, id ->
            val left = margin + (i * cw - stripX).toInt() + g
            val right = left + cw - 2 * g
            val onScreen = right > EDGE_MIN_VISIBLE && left < width - EDGE_MIN_VISIBLE
            if (onScreen) {
                if (id !in stripShown) {
                    runCatching { service.focusTask(displayId, id) }
                    stripShown += id
                }
                if (stripPlaced[id] != left) {
                    runCatching { service.resizeTask(id, left, top, right, bottom) }
                    stripPlaced[id] = left
                }
            } else if (id in stripShown) {
                runCatching { service.minimizeTask(displayId, id) }
                stripShown -= id
                stripPlaced.remove(id)
            }
        }
        val first = (stripX / cw).toInt()
        if (first != lastFirstColumn) {
            lastFirstColumn = first
            val label = "${first + 1}–${minOf(order.size, first + columns)} / ${order.size}"
            main.post { if (::stripLabel.isInitialized) stripLabel.text = label }
        }
    }

    /** Scrolls so the window at [index] is in view (click on its taskbar button). Main thread. */
    private fun scrollRowTo(index: Int, taskId: Int) {
        bg.post {
            // The desktop may be covering the row (Beranda): show everything in view again.
            stripShown.clear()
            stripPlaced.clear()
            val target = columnFor(index, row.size)
            if (target == stripX) renderStrip() else animateStrip(target)
            runCatching { service.focusTask(displayId, taskId) }
            pollOnce()
        }
    }

    // --- Start menu ----------------------------------------------------------------------

    /** When the Start menu was last closed by a click outside it (uptime ms). Main thread. */
    private var startClosedByOutsideAt = 0L

    fun toggleStartMenu() {
        main.post {
            // A click on the Start button while the menu is open first closes it as an "outside"
            // touch; the same click must not reopen it.
            val justClosed = android.os.SystemClock.uptimeMillis() - startClosedByOutsideAt < REOPEN_GUARD_MS
            when {
                startMenu != null -> hideStartMenu()
                !justClosed -> showStartMenu()
            }
        }
    }

    fun hideStartMenu() {
        main.post {
            startMenu?.let { runCatching { wm.removeView(it) } }
            startMenu = null
            restoreSuspended()
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun showStartMenu() {
        if (closed || startMenu != null) return
        hideWindowMenu()
        val menu = LinearLayout(ui).apply {
            orientation = LinearLayout.VERTICAL
            background = panel(dp(DeskTokens.RADIUS_CARD).toFloat(), alpha = 236)
            setPadding(dp(20f), dp(20f), dp(20f), dp(16f))
        }
        val search = EditText(ui).apply {
            hint = tr("Ketik untuk mencari aplikasi", "Type to search apps")
            setTextColor(Color.WHITE)
            setHintTextColor(Color.argb(140, 255, 255, 255))
            textSize = 14f
            isSingleLine = true
            DeskTokens.applyFont(appContext, this, 450)
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(dp(16f), dp(10f), dp(16f), dp(10f))
            background = GradientDrawable().apply {
                cornerRadius = dp(DeskTokens.RADIUS_CONTROL).toFloat()
                setColor(Color.argb(30, 255, 255, 255))
                setStroke(1, Color.argb(50, 255, 255, 255))
            }
        }
        val title = label(tr("Semua aplikasi", "All apps"), 13f, 200).apply { setPadding(dp(6f), dp(16f), 0, dp(8f)) }
        val adapter = AppAdapter()
        val grid = GridView(ui).apply {
            numColumns = 6
            verticalSpacing = dp(4f)
            horizontalSpacing = dp(4f)
            this.adapter = adapter
            selector = GradientDrawable() // cells draw their own hover
            isVerticalScrollBarEnabled = false
        }
        search.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                adapter.filter(s?.toString().orEmpty())
                title.text = if (s.isNullOrBlank()) tr("Semua aplikasi", "All apps") else tr("Hasil pencarian", "Search results")
            }
        })
        search.setOnEditorActionListener { _, _, _ -> adapter.firstOrNull()?.let { launch(it) }; true }
        val escape = View.OnKeyListener { _, keyCode, event ->
            if (keyCode == KeyEvent.KEYCODE_ESCAPE && event.action == KeyEvent.ACTION_UP) { hideStartMenu(); true } else false
        }
        search.setOnKeyListener(escape)
        menu.setOnKeyListener(escape)
        menu.setOnTouchListener { _, e ->
            if (e.actionMasked == MotionEvent.ACTION_OUTSIDE) {
                startClosedByOutsideAt = android.os.SystemClock.uptimeMillis()
                hideStartMenu()
                true
            } else {
                false
            }
        }
        menu.addView(search, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        menu.addView(title)
        menu.addView(grid, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        val shown = addOverlay(menu, overlayParams(dp(680f).coerceAtMost(width - dp(24f)), dp(600f).coerceAtMost(height - dp(TASKBAR_DP + 24f)), focusable = true, blur = true).apply {
            gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
            y = dp(TASKBAR_DP + 10f)
        })
        if (!shown) return
        startMenu = menu
        search.requestFocus()
        revealMenu()
    }

    private inner class AppAdapter : BaseAdapter() {
        private var shown: List<LauncherApp> = apps

        fun filter(query: String) {
            shown = apps.filter { AppCatalog.matches(it, query) }
            notifyDataSetChanged()
        }

        fun firstOrNull() = shown.firstOrNull()
        override fun getCount() = shown.size
        override fun getItem(position: Int) = shown[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            val app = shown[position]
            val cell = (convertView as? LinearLayout) ?: LinearLayout(ui).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(4f), dp(10f), dp(4f), dp(8f))
                background = hoverBackground(dp(10f).toFloat())
                addView(ImageView(ui), LinearLayout.LayoutParams(dp(44f), dp(44f)).apply { bottomMargin = dp(6f) })
                addView(label("", 11f, 235).apply { gravity = Gravity.CENTER })
            }
            (cell.getChildAt(0) as ImageView).setImageDrawable(app.icon)
            (cell.getChildAt(1) as TextView).text = app.label
            cell.setOnClickListener { launch(app) }
            return cell
        }
    }

    // --- launching -----------------------------------------------------------------------

    private fun launch(app: LauncherApp) {
        suspended.clear()
        hideStartMenu()
        val at = nextPlace()
        runCatching {
            launcher.execute {
                val before = runCatching { service.listTasks(displayId) }.getOrDefault(emptyList()).map { it.taskId }.toSet()
                runCatching { service.launchAppAt(app.component, displayId, at.left, at.top, at.right, at.bottom) }
                    .onFailure { Log.w(TAG, "launch ${app.component}: ${it.message}"); return@execute }
                // The next poll puts a new window into the row.
                repeat(20) {
                    Thread.sleep(100)
                    val opened = runCatching { service.listTasks(displayId) }.getOrDefault(emptyList())
                        .firstOrNull { it.packageName == app.packageName && (it.taskId !in before || it.visible) }
                    if (opened != null) {
                        bg.post { pollOnce() }
                        main.post {
                            userMinimized.remove(opened.taskId)
                            if (opened.taskId in row) scrollRowTo(row.indexOf(opened.taskId), opened.taskId)
                        }
                        return@execute
                    }
                }
                bg.post { pollOnce() }
            }
        }
    }

    /** Main thread: where a window joining the end of the row will be, so it can open right there. */
    private fun nextPlace(): Rect {
        val count = row.size + 1
        val cw = columnWidth
        val margin = (columns - count).coerceAtLeast(0) * cw / 2
        val left = margin + (count - 1) * cw - maxStripX(count).toInt() + SNAP_GAP_PX
        return Rect(left, SNAP_GAP_PX, left + cw - 2 * SNAP_GAP_PX, height - dp(TASKBAR_DP) - SNAP_GAP_PX)
    }

    companion object {
        private const val TAG = "DeskpalDesktopShell"
        private const val POLL_MS = 700L
        private const val REOPEN_GUARD_MS = 400L
        private const val SNAP_GAP_PX = 4
        private const val RESIZE_SETTLE_MS = 350L
        private const val ROW_RETRIES = 4
        private const val ANIM_MS = 220L
        private const val FRAME_MS = 16L
        private const val SETTLE_DELAY_MS = 160L
        /** A strip window with less than this on screen is hidden (One UI keeps ~48 px visible). */
        private const val EDGE_MIN_VISIBLE = 64
        private const val WINDOWING_MODE_FULLSCREEN = 1
        private const val TEST_PATTERN_CLASS = "com.laksa.deskpal.debug.TestPatternActivity"
        private const val SETTINGS_MAIN = "com.android.settings/.Settings"
        private const val SETTINGS_WIFI = "com.android.settings/.Settings\$WifiSettingsActivity"
        private const val SETTINGS_BATTERY = "com.android.settings/.Settings\$PowerUsageSummaryActivity"
        const val TASKBAR_DP = 52f
        private const val WINDOWING_MODE_FREEFORM = 5
        private const val DESKTOP_CLASS = "com.laksa.deskpal.desktop.DesktopActivity"

        /** The shell of the running session (one session at a time), for the Win key. */
        @Volatile var current: DesktopShell? = null

        /** Taskbar slot of the current DesktopActivity (it may start before or after the shell). */
        private var pendingSlot: java.lang.ref.WeakReference<FrameLayout>? = null

        /** Called by DesktopActivity on the main thread when its taskbar slot exists. */
        fun onDesktopSlot(slot: FrameLayout) {
            pendingSlot = java.lang.ref.WeakReference(slot)
            current?.attachTaskbar(slot)
        }
    }
}
