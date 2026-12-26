package com.laksa.deskpal.ui

import com.laksa.deskpal.tr
import com.laksa.deskpal.indonesian
import android.app.LocaleManager
import android.os.LocaleList
import java.util.Locale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.text.format.DateUtils
import android.widget.Toast
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import com.laksa.deskpal.R
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laksa.deskpal.Brand
import com.laksa.deskpal.audio.AudioState
import com.laksa.deskpal.host.HostService
import com.laksa.deskpal.link.ExchangeState
import com.laksa.deskpal.link.LinkServer
import com.laksa.deskpal.link.LinkState
import com.laksa.deskpal.link.security.TrustStore
import com.laksa.deskpal.mirror.CaptureState as MirrorCaptureState
import com.laksa.deskpal.mirror.HostMode
import com.laksa.deskpal.mirror.MirrorCapture
import com.laksa.deskpal.mirror.MirrorSection
import com.laksa.deskpal.mirror.ModeSelector
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus
import com.laksa.deskpal.starter.DeskpalStarter
import com.laksa.deskpal.video.CaptureTarget
import com.laksa.deskpal.video.DebugCapture
import kotlinx.coroutines.delay

private const val UI_PREFS = "deskpal-ui"
private const val SETUP_DONE = "setupDone"

/** Phone control surface. Connection/permissions are read from existing owners, never inferred. */
@Composable
fun WorkspaceScreen(
    onPairViaNotification: () -> Unit,
    onRefresh: () -> Unit,
    onStartHost: () -> Unit,
    onStopHost: () -> Unit,
    onStopDaemon: () -> Unit,
    onReconnect: () -> Unit,
    onStartCapture: (CaptureTarget, Boolean) -> Unit,
    onStartLink: (Boolean) -> Unit,
) {
    val context = LocalContext.current
    val starter by DeskpalStarter.state.collectAsState()
    val privileged by PrivilegedConnection.status.collectAsState()
    val host by HostService.state.collectAsState()
    val link by LinkServer.state.collectAsState()
    val capture by DebugCapture.state.collectAsState()
    val audioStatus by AudioState.status.collectAsState()
    val mode by HostMode.mode.collectAsState()
    val mirrorCapture by MirrorCapture.state.collectAsState()
    val prefs = remember { context.getSharedPreferences(UI_PREFS, Context.MODE_PRIVATE) }
    var page by rememberSaveable("deskpal-page") { mutableIntStateOf(0) }
    var developer by rememberSaveable { mutableStateOf(false) }
    var setupDone by remember { mutableStateOf(prefs.getBoolean(SETUP_DONE, false)) }
    var guide by rememberSaveable { mutableStateOf(false) }
    var pendingMode by remember { mutableStateOf<String?>(null) }

    // Permissions change in the system settings, outside any flow: look again while visible.
    var overlay by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    var developerOptions by remember { mutableStateOf(developerOptionsOn(context)) }
    LaunchedEffect(Unit) {
        while (true) {
            overlay = Settings.canDrawOverlays(context)
            developerOptions = developerOptionsOn(context)
            delay(1000)
        }
    }

    val connected = privileged is PrivilegedStatus.Connected
    val mirror = mode == HostMode.MIRROR
    val listening = link as? LinkState.Listening
    val online = host.running && listening?.secure == true
    val recovery = listening?.recovering == true
    val session = listening?.client != null && !recovery
    val addresses = listening?.addresses.orEmpty().map { it.substringAfterLast(' ') }

    fun setSetup(done: Boolean) {
        prefs.edit().putBoolean(SETUP_DONE, done).apply()
        setupDone = done
    }
    // A phone that is already working does not need the first-run guide.
    LaunchedEffect(session, connected, overlay, online) {
        if (!setupDone && !guide && (session || (connected && overlay && online))) setSetup(true)
    }

    Surface(Modifier.fillMaxSize(), color = WorkspacePalette.Paper) {
        if (guide || (!setupDone && !mirror && !(connected && overlay && online))) {
            SetupGuide(
                SetupProgress(developerOptions, connected, overlay, online),
                starter, onPairViaNotification, onReconnect, onStartHost,
                onHelp = { guide = false; setSetup(true); page = 2 },
                onDone = { guide = false; setSetup(true); page = 0 },
            )
            return@Surface
        }
        Column(Modifier.safeDrawingPadding()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = Space.XL - Space.XS, vertical = Space.M),
                verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.ic_launcher), null, Modifier.size(36.dp).clip(RoundedCornerShape(Radius.Small)))
                Text(Brand.productName(context), style = MaterialTheme.typography.headlineSmall,
                    modifier = Modifier.weight(1f).padding(start = Space.M))
                Surface(shape = CircleShape, color = WorkspacePalette.Panel, border = BorderStroke(1.dp, WorkspacePalette.Line)) {
                    Text(Build.MODEL, Modifier.padding(horizontal = Space.M, vertical = Space.XS + 2.dp),
                        style = MaterialTheme.typography.labelMedium, color = WorkspacePalette.Muted)
                }
                LanguageButton()
            }
            val scroll = listOf(rememberScrollState(), rememberScrollState(), rememberScrollState())
            Column(Modifier.weight(1f).verticalScroll(scroll[page]).padding(horizontal = Space.XL - Space.XS, vertical = Space.S),
                verticalArrangement = Arrangement.spacedBy(Space.L)) {
                when (page) {
                    0 -> {
                        // Never locked: during a session the change first ends it, after asking.
                        ModeSelector(mode, enabled = true) {
                            if (it == mode) return@ModeSelector
                            if (session || recovery) pendingMode = it else HostMode.set(context, it)
                        }
                        RateDialog(busy = session || recovery || pendingMode != null)
                        if (!overlay) AppCard(color = WorkspacePalette.AmberSoft) {
                            Text(tr("Izinkan Tampil di atas aplikasi lain, supaya layar persetujuan laptop muncul sendiri. Tanpa itu hanya ada notifikasi.",
                                "Allow Display over other apps so the laptop approval screen appears by itself. Without it there is only a notification."),
                                style = MaterialTheme.typography.bodySmall)
                            LinkAction(tr("Buka pengaturan izin", "Open permission settings")) {
                                context.openSettings(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, android.net.Uri.parse("package:${context.packageName}")))
                            }
                        }
                        pendingMode?.let { next ->
                            AlertDialog(
                                onDismissRequest = { pendingMode = null },
                                title = { Text(tr("Ganti mode?", "Switch mode?")) },
                                text = { Text(tr("Sambungan dengan laptop diakhiri dulu. Setelah itu sambungkan lagi dari laptop.", "The laptop connection ends first. Then connect again from the laptop.")) },
                                confirmButton = {
                                    TextButton(onClick = {
                                        LinkServer.endSession()
                                        HostMode.set(context, next)
                                        pendingMode = null
                                    }) { Text(tr("Akhiri dan ganti", "End and switch")) }
                                },
                                dismissButton = { TextButton(onClick = { pendingMode = null }) { Text(tr("Batal", "Cancel")) } },
                            )
                        }
                        when {
                            session -> {
                                // Mirror without Starter: the laptop is connected but sees nothing until consent.
                                when (mirrorCapture.takeIf { mirror }) {
                                    MirrorCaptureState.WAITING_CONSENT -> StatusHero("!", tr("Menunggu persetujuan Anda", "Waiting for your approval"),
                                        tr("Laptop belum melihat layar HP. Tekan Setujui berbagi layar di bawah.", "The laptop cannot see the phone yet. Tap Allow screen sharing below."), attention = true)
                                    MirrorCaptureState.PAUSED -> StatusHero("!", tr("Berbagi layar berhenti", "Screen sharing stopped"),
                                        tr("Laptop masih tersambung. Tekan Lanjutkan di bawah.", "The laptop is still connected. Tap Resume below."), attention = true)
                                    else -> StatusHero("✓", tr("Tersambung", "Connected"), tr("Sedang dipakai dari ${listening?.client.orEmpty()}.", "In use from ${listening?.client.orEmpty()}."))
                                }
                                SecondaryAction(tr("Akhiri sesi", "End session"), onClick = LinkServer::endSession)
                            }
                            recovery -> {
                                StatusHero("…", tr("Menyambungkan lagi", "Reconnecting"), tr("Laptop sedang mengembalikan desktop yang sama.", "The laptop is bringing back the same desktop."), attention = true)
                                SecondaryAction(tr("Akhiri sesi", "End session"), onClick = LinkServer::endSession)
                            }
                            !online -> {
                                StatusHero("!", tr("Koneksi mati", "Connection is off"),
                                    if (link is LinkState.Failed) tr("Koneksi tidak bisa dibuka. Tutup aplikasi lain yang serupa, lalu coba lagi.", "The connection could not open. Close similar apps, then try again.")
                                    else tr("Laptop belum bisa menemukan HP ini.", "The laptop cannot find this phone yet."), attention = true)
                                PrimaryAction(tr("Nyalakan koneksi", "Turn on connection")) {
                                    if (host.running) { LinkServer.stop(); LinkServer.startSecure(context) } else onStartHost()
                                }
                            }
                            addresses.isEmpty() -> {
                                StatusHero("!", tr("Tidak ada Wi-Fi", "No Wi-Fi"), tr("Sambungkan HP ke Wi-Fi yang sama dengan laptop.", "Connect the phone to the same Wi-Fi as the laptop."), attention = true)
                                PrimaryAction(tr("Buka pengaturan Wi-Fi", "Open Wi-Fi settings")) { context.openSettings(Intent(Settings.ACTION_WIFI_SETTINGS)) }
                            }
                            !mirror && !connected -> {
                                StatusHero("!", if (starter.paired) tr("Perlu diaktifkan lagi", "Needs activating again") else tr("Belum diaktifkan", "Not activated yet"),
                                    if (starter.paired) tr("Biasanya terjadi setelah HP dinyalakan ulang.", "This usually happens after the phone restarts.") else tr("Ikuti panduan singkat untuk mengaktifkan desktop.", "Follow the short guide to activate the desktop."),
                                    attention = true)
                                starter.busy?.let { LinearProgressIndicator(Modifier.fillMaxWidth()); Text(it, style = MaterialTheme.typography.bodySmall) }
                                starter.error?.let { AppCard(color = WorkspacePalette.AmberSoft) { Text(it, color = WorkspacePalette.Amber) } }
                                if (starter.paired) {
                                    PrimaryAction(tr("Aktifkan lagi", "Activate again"), starter.busy == null, onReconnect)
                                    LinkAction(tr("Buka panduan", "Open guide")) { guide = true }
                                } else PrimaryAction(tr("Mulai panduan", "Start guide")) { guide = true }
                            }
                            !mirror && !overlay -> {
                                StatusHero("!", tr("Izin menu belum aktif", "Menu permission is off"), tr("Tanpa izin ini tombol Start tidak muncul di laptop.", "Without it the Start button does not appear on the laptop."), attention = true)
                                PrimaryAction(tr("Buka pengaturan izin", "Open permission settings")) {
                                    context.openSettings(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}")))
                                }
                            }
                            else -> StatusHero("✓", tr("Siap disambungkan", "Ready to connect"),
                                tr("Buka ${Brand.productName(context)} di laptop, pilih ${Build.MODEL}, lalu tekan Sambungkan.", "Open ${Brand.productName(context)} on the laptop, choose ${Build.MODEL}, then press Sambungkan / Connect."))
                        }
                        if (mirror) MirrorSection(connected, session)
                        if (!mirror) Topic(tr("Tampilkan di TV", "Show on TV")) { TvGuide(connected, session || recovery) }
                        HomeShortcuts(onSettings = { page = 1 })
                        if (!session && addresses.isNotEmpty()) {
                            Topic(tr("Laptop tidak menemukan HP ini?", "Laptop cannot find this phone?")) {
                                Text(tr("Di laptop, pilih Ketik alamat HP lalu masukkan:", "On the laptop, choose Enter phone address and type:"), style = MaterialTheme.typography.bodyMedium)
                                AddressList(addresses)
                                LinkAction(tr("Lihat bantuan lain", "More help")) { page = 2 }
                            }
                        }
                    }
                    1 -> SettingsPage(host.running, onStartHost, onStopHost, addresses, connected, session || recovery,
                        onPairViaNotification, onReconnect, developer, onUnlockDeveloper = { developer = true }) {
                        Section("Alat pengembang") {
                            Text("Audio: $audioStatus", style = MaterialTheme.typography.bodySmall)
                            Text("Proses privileged: ${if (connected) "terhubung" else "tidak terhubung"}")
                            SecondaryAction("Perbarui laporan", onClick = onRefresh)
                            SecondaryAction("Hentikan Starter", onClick = onStopDaemon)
                        }
                        LinkSection(Brand.linkName(context), link, connected, { LinkServer.stop(); LinkServer.startSecure(context) }, onStartLink, LinkServer::stop)
                        (privileged as? PrivilegedStatus.Connected)?.report?.let { CapabilitySection(it) }
                        CaptureSection(connected, onStartCapture, DebugCapture::stop, capture)
                    }
                    else -> HelpPage(addresses, starter.paired, onReconnect, onPairViaNotification) { guide = true }
                }
                Spacer(Modifier.height(8.dp))
            }
            NavigationBar(containerColor = Color.Transparent, windowInsets = WindowInsets(0, 0, 0, 0)) {
                listOf(tr("Beranda", "Home"), tr("Pengaturan", "Settings"), tr("Bantuan", "Help")).forEachIndexed { index, name ->
                    val selected = page == index
                    NavigationBarItem(
                        selected = selected,
                        onClick = { page = index },
                        icon = { NavigationIcon(index, if (selected) WorkspacePalette.Teal else WorkspacePalette.Muted) },
                        label = { Text(name, fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal) },
                        colors = NavigationBarItemDefaults.colors(
                            indicatorColor = Color.Transparent,
                            selectedTextColor = WorkspacePalette.Teal,
                            unselectedTextColor = WorkspacePalette.Muted,
                        ),
                    )
                }
            }
        }
    }
}

/** Language choice behind one icon in the top bar. Per-app languages need Android 13. */
@Composable
private fun LanguageButton() {
    if (Build.VERSION.SDK_INT < 33) return
    val context = LocalContext.current
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }, Modifier.semantics { contentDescription = "Bahasa / Language" }) {
            LineIcon(Icons.Language)
        }
        DropdownMenu(open, onDismissRequest = { open = false }) {
            listOf("id" to "Indonesia", "en" to "English").forEach { (tag, name) ->
                val on = (tag == "id") == indonesian()
                DropdownMenuItem(
                    text = { Text(name, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal) },
                    trailingIcon = if (on) { { Text("✓", color = WorkspacePalette.Teal) } } else null,
                    onClick = {
                        open = false
                        context.getSystemService(LocaleManager::class.java).applicationLocales = LocaleList.forLanguageTags(tag)
                        Locale.setDefault(Locale.forLanguageTag(tag))
                        ExchangeState.relabel()
                    },
                )
            }
        }
    }
}

/** The switches people reach for, and the laptop they last used. */
@Composable
private fun HomeShortcuts(onSettings: () -> Unit) {
    val context = LocalContext.current
    val audio by AudioState.allowed.collectAsState()
    val clipboard by ExchangeState.clipboardAllowed.collectAsState()
    val trusted by TrustStore.laptops.collectAsState()
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        QuickToggle(Modifier.weight(1f), tr("Suara ke laptop", "Sound to laptop"), audio) { AudioState.allow(context, it) }
        QuickToggle(Modifier.weight(1f), tr("Salin-tempel", "Copy-paste"), clipboard) { ExchangeState.setClipboardAllowed(context, it) }
    }
    AppCard {
        val last = trusted.maxByOrNull { it.lastSeenMs }
        Eyebrow(tr("Laptop terakhir", "Last laptop"))
        Text(last?.name ?: tr("Belum ada", "None yet"), style = MaterialTheme.typography.titleLarge)
        Text(
            last?.let { tr("Tersambung ${DateUtils.getRelativeTimeSpanString(it.lastSeenMs, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)}", "Connected ${DateUtils.getRelativeTimeSpanString(it.lastSeenMs, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)}") }
                ?: tr("Laptop muncul di sini setelah Anda memilih Percayai.", "Laptops appear here after you choose Trust."),
            style = MaterialTheme.typography.bodySmall, color = WorkspacePalette.Muted,
        )
        SecondaryAction(tr("Kelola laptop dan berbagi", "Manage laptops and sharing"), onClick = onSettings)
    }
}

private fun developerOptionsOn(context: Context) =
    Settings.Global.getInt(context.contentResolver, Settings.Global.DEVELOPMENT_SETTINGS_ENABLED, 0) == 1

/** The phone's addresses, for typing into the laptop when discovery fails. */
@Composable
internal fun AddressList(addresses: List<String>) {
    val context = LocalContext.current
    if (addresses.isEmpty()) Text(tr("Belum ada alamat: nyalakan koneksi dan Wi-Fi.", "No address yet: turn on the connection and Wi-Fi."), style = MaterialTheme.typography.bodySmall)
    addresses.forEach { address ->
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(address, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            TextButton(onClick = {
                context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(tr("Alamat HP", "Phone address"), address))
                Toast.makeText(context, tr("Alamat disalin.", "Address copied."), Toast.LENGTH_SHORT).show()
            }) { Text(tr("Salin", "Copy")) }
        }
    }
}

@Composable
private fun NavigationIcon(index: Int, color: Color) {
    Canvas(Modifier.size(24.dp)) {
        val u = size.width / 24f
        val stroke = Stroke(1.8f*u)
        if (index == 0) {
            drawRoundRect(color, Offset(2*u,3*u),Size(20*u,14*u),CornerRadius(2*u),style=stroke)
            drawLine(color,Offset(12*u,17*u),Offset(12*u,21*u),1.8f*u)
            drawLine(color,Offset(7*u,21*u),Offset(17*u,21*u),1.8f*u)
        } else if (index == 1) {
            for (i in 0..2) {
                val y = (5+i*7)*u
                drawLine(color,Offset(3*u,y),Offset(21*u,y),1.8f*u)
                drawCircle(WorkspacePalette.Paper,3*u,Offset((if(i==1)16 else 8)*u,y))
                drawCircle(color,2.5f*u,Offset((if(i==1)16 else 8)*u,y),style=stroke)
            }
        } else {
            drawCircle(color,9*u,Offset(12*u,12*u),style=stroke)
            drawCircle(color,1*u,Offset(12*u,7*u))
            drawLine(color,Offset(12*u,11*u),Offset(12*u,17*u),1.8f*u)
        }
    }
}
