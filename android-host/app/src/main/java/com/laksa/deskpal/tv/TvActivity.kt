package com.laksa.deskpal.tv

import com.laksa.deskpal.tr
import android.app.Activity
import android.app.KeyguardManager
import android.app.Presentation
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.os.Bundle
import android.util.Log
import android.view.Display
import android.view.Gravity
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.link.LinkServer
import com.laksa.deskpal.link.LinkState
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus
import com.laksa.deskpal.video.DesktopProfile

/**
 * Phone side of "Tampilkan di TV": puts a [Presentation] on the second display and hands its
 * surface to [TvDesktop]. Leaving this screen ends the desktop on the TV.
 *
 * Debug builds accept the extra "simulate": a private 1920x1080 display shown on the phone,
 * standing in for a TV.
 */
class TvActivity : Activity(), DisplayManager.DisplayListener {
    private lateinit var displays: DisplayManager
    private lateinit var status: TextView
    private var presentation: Presentation? = null
    private var simulated: VirtualDisplay? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        displays = getSystemService(DisplayManager::class.java)
        status = TextView(this).apply { textSize = 18f; gravity = Gravity.CENTER }
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(48, 48, 48, 48)
            addView(status)
            addView(Button(context).apply { text = tr("Akhiri", "End"); setOnClickListener { finish() } },
                ViewGroup.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        if (BuildConfig.DEBUG && intent.getBooleanExtra(EXTRA_SIMULATE, false)) addSimulatedTv(layout)
        setContentView(layout)
        displays.registerDisplayListener(this, null)
        refresh()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // The desktop waits for the unlock (see refresh()); focus arrives once the keyguard is gone,
        // later than onResume.
        if (hasFocus) refresh()
    }

    override fun onDestroy() {
        displays.unregisterDisplayListener(this)
        dismiss()
        if (isFinishing) TvDesktop.close() else TvDesktop.park()
        simulated?.release()
        simulated = null
        super.onDestroy()
    }

    override fun onDisplayAdded(displayId: Int) = refresh()
    override fun onDisplayRemoved(displayId: Int) = refresh()
    override fun onDisplayChanged(displayId: Int) = Unit

    private fun dismiss() {
        presentation?.dismiss()
        presentation = null
    }

    private fun refresh() {
        val target = secondDisplay(this)
        if (target != null && presentation?.display?.displayId == target.displayId) return
        dismiss()
        if (target == null) {
            status.text = tr("TV belum tersambung. Buka layar nirkabel di HP, lalu pilih TV.", "No TV connected. Open wireless display on the phone, then choose the TV.")
            return
        }
        val link = LinkServer.state.value as? LinkState.Listening
        if (link?.client != null) {
            status.text = tr("Desktop sedang dipakai laptop. Akhiri sesi itu dulu.", "A laptop is using the desktop. End that session first.")
            return
        }
        if (PrivilegedConnection.status.value !is PrivilegedStatus.Connected) {
            status.text = tr("Desktop belum diaktifkan. Buka Beranda dan ikuti panduannya.", "The desktop is not activated. Open Home and follow the guide.")
            return
        }
        // A desktop created while the phone is locked stays powered off after the unlock (I2405,
        // docs/measurements/tv-t0.md). An existing one recovers by itself.
        if (!TvDesktop.active && getSystemService(KeyguardManager::class.java).isKeyguardLocked) {
            status.text = tr("Buka kunci HP untuk menampilkan desktop di TV.", "Unlock the phone to show the desktop on the TV.")
            return
        }
        status.text = tr("Desktop tampil di ${target.name}. Biarkan layar ini terbuka.", "The desktop is showing on ${target.name}. Keep this screen open.")
        presentation = TvPresentation(this, target).also { it.show() }
    }

    private inner class TvPresentation(outer: Context, display: Display) : Presentation(outer, display) {
        override fun onCreate(savedInstanceState: Bundle?) {
            super.onCreate(savedInstanceState)
            val mode = display.mode
            val screen = SurfaceView(context)
            screen.holder.setFixedSize(mode.physicalWidth, mode.physicalHeight)
            screen.holder.addCallback(object : SurfaceHolder.Callback {
                override fun surfaceCreated(holder: SurfaceHolder) = Unit

                override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                    if (width != mode.physicalWidth || height != mode.physicalHeight) return
                    attach(holder, width, height)
                }

                override fun surfaceDestroyed(holder: SurfaceHolder) = TvDesktop.park()
            })
            setContentView(screen)
        }
    }

    private fun attach(holder: SurfaceHolder, width: Int, height: Int) {
        val service = (PrivilegedConnection.status.value as? PrivilegedStatus.Connected)?.service ?: return
        // The phone's own density (see DesktopProfile: apps measure text with it).
        val dpi = DesktopProfile.choose(resources.configuration.densityDpi) { _, _ -> true }.dpi
        runCatching { TvDesktop.show(this, service, holder.surface, width, height, dpi) }
            .onFailure {
                Log.w(TAG, "desktop not shown on the TV", it)
                status.text = tr("Desktop tidak bisa ditampilkan: ${it.message}", "The desktop could not be shown: ${it.message}")
            }
    }

    private fun addSimulatedTv(layout: LinearLayout) {
        val screen = SurfaceView(this)
        screen.holder.setFixedSize(SIM_WIDTH, SIM_HEIGHT)
        screen.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) = Unit

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                if (simulated != null || width != SIM_WIDTH) return
                simulated = displays.createVirtualDisplay("tv-tiruan", width, height, 240, holder.surface,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_PRESENTATION or
                        DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY)
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                simulated?.release()
                simulated = null
            }
        })
        val width = resources.displayMetrics.widthPixels - 96
        layout.addView(screen, LinearLayout.LayoutParams(width, width * SIM_HEIGHT / SIM_WIDTH))
    }

    companion object {
        private const val TAG = "DeskpalTv"
        private const val EXTRA_SIMULATE = "simulate"
        private const val SIM_WIDTH = 1920
        private const val SIM_HEIGHT = 1080

        /** The TV (or any second screen Android offers for presentations), if one is connected. */
        fun secondDisplay(context: Context): Display? = context.getSystemService(DisplayManager::class.java)
            .getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION).firstOrNull()

        fun intent(context: Context) = Intent(context, TvActivity::class.java)
    }
}
