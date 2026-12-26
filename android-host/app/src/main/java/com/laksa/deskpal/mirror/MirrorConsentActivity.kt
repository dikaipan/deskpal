package com.laksa.deskpal.mirror

import android.content.Intent
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts

/**
 * Asks Android for screen capture. The dialog is the system's and is answered by the person holding
 * the phone: there is no input from the laptop while no capture is running.
 */
class MirrorConsentActivity : ComponentActivity() {

    private val consent = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val data = result.data
        if (result.resultCode == RESULT_OK && data != null && MirrorCapture.target != null) {
            startForegroundService(
                Intent(this, MirrorProjectionService::class.java).putExtra(MirrorProjectionService.EXTRA_DATA, data)
            )
        }
        // Refused: the request notification stays, so the person can change their mind.
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (MirrorCapture.target == null || MirrorCapture.state.value == CaptureState.ACTIVE) return finish()
        if (savedInstanceState != null) return // the dialog is already open
        val manager = getSystemService(MediaProjectionManager::class.java)
        consent.launch(
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                // The whole screen: input coordinates would not match a single shared app.
                manager.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
            } else {
                manager.createScreenCaptureIntent()
            }
        )
    }
}
