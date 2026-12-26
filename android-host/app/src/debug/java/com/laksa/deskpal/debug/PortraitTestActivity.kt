package com.laksa.deskpal.debug

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

/** Safe portrait-only target. Never launches or reads third-party applications. */
class PortraitTestActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        var clicks = savedInstanceState?.getInt("clicks") ?: 0
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(32, 32, 32, 32)
            setBackgroundColor(Color.WHITE)
        }
        root.addView(TextView(this).apply {
            text = "↑ ATAS\nUji aplikasi portrait\nKiri ← → Kanan"
            textSize = 24f
            setTextColor(Color.BLACK)
        })
        root.addView(Button(this).apply {
            text = "Klik: $clicks"
            setOnClickListener {
                text = "Klik: ${++clicks}"
                Log.i("DeskpalPortraitTest", "click=$clicks display=${display?.displayId}")
            }
        })
        root.addView(TextView(this).apply {
            text = "↓ BAWAH"
            textSize = 24f
            setTextColor(Color.BLACK)
            gravity = android.view.Gravity.BOTTOM
        }, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)
        root.post {
            Log.i("DeskpalPortraitTest", "display=${display?.displayId} rotation=${display?.rotation} view=${root.width}x${root.height}")
        }
    }
}
