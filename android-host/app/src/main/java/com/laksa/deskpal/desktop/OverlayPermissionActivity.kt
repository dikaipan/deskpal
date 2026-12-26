package com.laksa.deskpal.desktop

import android.app.Activity
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.util.TypedValue
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R

/**
 * Shown on the desktop when a menu cannot open because "display over other apps" is not allowed.
 * An ordinary activity, so it needs no permission itself. Closes once the permission is there.
 */
class OverlayPermissionActivity : Activity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val name = Brand.productName(this)
        val pad = dp(24f)
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(pad, pad, pad, pad)
        }
        content.setBackgroundColor(Color.rgb(243, 246, 245))
        fun text(value: String, size: Float) = TextView(this).apply {
            text = value
            textSize = size
            setTextColor(Color.rgb(16, 35, 31))
            gravity = Gravity.CENTER
            DeskTokens.applyFont(this@OverlayPermissionActivity, this, if (size > 16f) 700 else 450)
            setPadding(0, 0, 0, dp(16f))
        }
        // Same shape as the buttons on the phone screens (ui/Components.kt).
        fun button(label: Int, primary: Boolean, onClick: () -> Unit) = Button(this).apply {
            setText(label)
            isAllCaps = false
            textSize = 15f
            DeskTokens.applyFont(this@OverlayPermissionActivity, this, 600)
            stateListAnimator = null
            setTextColor(if (primary) Color.WHITE else TEAL)
            val shape = GradientDrawable().apply {
                cornerRadius = dp(14f).toFloat()
                setColor(if (primary) TEAL else Color.WHITE)
                setStroke(dp(1f), TEAL)
            }
            background = RippleDrawable(ColorStateList.valueOf(Color.argb(60, 128, 128, 128)), shape, null)
            minHeight = dp(52f)
            setPadding(dp(24f), 0, dp(24f), 0)
            setOnClickListener { onClick() }
        }
        val wrap = ViewGroup.LayoutParams.WRAP_CONTENT
        content.addView(text(getString(R.string.overlay_needed_title), 20f))
        content.addView(text(getString(R.string.overlay_needed_text, name), 14f))
        content.addView(button(R.string.overlay_needed_action, true, ::openPermissionPage), LinearLayout.LayoutParams(wrap, wrap))
        content.addView(button(R.string.overlay_needed_later, false) { finish() },
            LinearLayout.LayoutParams(wrap, wrap).apply { topMargin = dp(12f) })
        setContentView(ScrollView(this).apply { isFillViewport = true; addView(content) })
    }

    override fun onResume() {
        super.onResume()
        if (Settings.canDrawOverlays(this)) finish()
    }

    private fun openPermissionPage() {
        // Started from this activity, so the page opens on the same display.
        val intent = Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName"))
        runCatching { startActivity(intent) }
            .onFailure { Toast.makeText(this, R.string.overlay_needed_failed, Toast.LENGTH_LONG).show() }
    }

    private fun dp(value: Float) = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, resources.displayMetrics).toInt()

    companion object {
        private val TEAL = Color.rgb(11, 122, 106)
        const val COMPONENT = "com.laksa.deskpal/com.laksa.deskpal.desktop.OverlayPermissionActivity"
    }
}
