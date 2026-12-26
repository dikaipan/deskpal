package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.SystemBarStyle
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.laksa.deskpal.host.HostService
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.starter.DeskpalStarter
import com.laksa.deskpal.starter.PairReceiver
import com.laksa.deskpal.video.CaptureTarget
import com.laksa.deskpal.video.DebugCapture
import com.laksa.deskpal.video.VideoConfig
import com.laksa.deskpal.link.LinkServer
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.privileged.PrivilegedStatus
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )

        // Attach to (or start, once paired) the privileged daemon.
        PrivilegedConnection.connect(this)
        // The host service carries Deskpal Link (TLS server + discovery, M6): keep it running while
        // the app is installed and set up, not only after a reboot.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        ) {
            HostService.start(this)
        }
        // Liveness ping once per second while visible.
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    withContext(Dispatchers.IO) { PrivilegedConnection.ping() }
                    delay(1000)
                }
            }
        }

        handleDebugIntent(intent)

        setContent {
            DeskpalTheme {
                val notificationPermission = rememberLauncherForActivityResult(
                    ActivityResultContracts.RequestPermission()
                ) { HostService.start(this) }

                val pairNotificationPermission = rememberLauncherForActivityResult(
                    ActivityResultContracts.RequestPermission()
                ) { granted ->
                    if (granted) {
                        PairReceiver.show(this)
                        HostService.start(this)
                    } else {
                        Toast.makeText(this, tr("Izinkan notifikasi di Info aplikasi agar kode bisa dimasukkan.", "Allow notifications in App info so the code can be entered."), Toast.LENGTH_LONG).show()
                    }
                }

                WorkspaceScreen(
                    onPairViaNotification = {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                        ) {
                            pairNotificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        } else {
                            PairReceiver.show(this)
                        }
                    },
                    onRefresh = {
                        lifecycleScope.launch(Dispatchers.IO) { PrivilegedConnection.refreshReport() }
                    },
                    onStartHost = {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                        ) {
                            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        } else {
                            HostService.start(this)
                        }
                    },
                    onStopHost = { HostService.stop(this) },
                    onStopDaemon = PrivilegedConnection::stopDaemon,
                    onReconnect = { PrivilegedConnection.connect(this) },
                    onStartCapture = { target, freeform -> DebugCapture.start(this, target, freeform) },
                    onStartLink = { insecureDev -> LinkServer.start(this, insecureDev) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleDebugIntent(intent)
    }

    /**
     * Debug builds only: lets the M2 recording be started from adb for automated checks, e.g.
     * `adb shell am start -n com.laksa.deskpal/.ui.MainActivity --es m2_record TEST_PATTERN`,
     * or the M3 dev server with `--ez link_insecure_dev true`.
     */
    private fun handleDebugIntent(intent: Intent?) {
        if (!BuildConfig.DEBUG) return
        intent?.getStringExtra(EXTRA_STARTER_PAIR)?.let { code ->
            intent.removeExtra(EXTRA_STARTER_PAIR)
            pair(code)
        }
        if (intent?.getBooleanExtra(EXTRA_LINK_INSECURE_DEV, false) == true) {
            intent.removeExtra(EXTRA_LINK_INSECURE_DEV)
            lifecycleScope.launch {
                PrivilegedConnection.status.first { it is PrivilegedStatus.Connected }
                LinkServer.start(this@MainActivity, insecureDev = true)
            }
        }
        val target = intent?.getStringExtra(EXTRA_M2_RECORD)?.let { name ->
            CaptureTarget.entries.firstOrNull { it.name == name }
        } ?: return
        val freeform = intent.getBooleanExtra(EXTRA_M2_FREEFORM, false)
        val seconds = intent.getIntExtra(EXTRA_M2_SECONDS, 30).coerceIn(5, 600)
        val config = VideoConfig(
            lowLatency = intent.getBooleanExtra("m2_low_latency", true),
            limitFpsInEncoder = intent.getBooleanExtra("m2_fps_cap", true),
            repeatFrameAfterUs = intent.getLongExtra("m2_repeat_us", 100_000),
        )
        intent.removeExtra(EXTRA_M2_RECORD)
        lifecycleScope.launch {
            PrivilegedConnection.status.first { it is PrivilegedStatus.Connected }
            DebugCapture.start(this@MainActivity, target, freeform, seconds, config)
        }
    }

    override fun onResume() {
        super.onResume()
        // The daemon may have been lost while we were in the background.
        PrivilegedConnection.connect(this)
    }

    private fun pair(code: String) {
        lifecycleScope.launch {
            if (DeskpalStarter.pair(this@MainActivity, code)) PrivilegedConnection.connect(this@MainActivity)
        }
    }

    companion object {
        /** `--ez link_insecure_dev true`: start the Deskpal Link dev server without TLS (debug builds only). */
        private const val EXTRA_LINK_INSECURE_DEV = "link_insecure_dev"
        /** `--es starter_pair 123456`: pair with the code shown on the phone (debug builds only). */
        private const val EXTRA_STARTER_PAIR = "starter_pair"
        private const val EXTRA_M2_RECORD = "m2_record"
        private const val EXTRA_M2_FREEFORM = "m2_freeform"
        private const val EXTRA_M2_SECONDS = "m2_seconds"
    }
}
