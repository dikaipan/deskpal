package com.laksa.deskpal

import android.app.Application
import com.laksa.deskpal.link.security.TrustStore
import com.laksa.deskpal.mirror.HostMode
import com.laksa.deskpal.starter.DeskpalStarter

class DeskpalApp : Application() {
    override fun onCreate() {
        super.onCreate()
        DeskpalStarter.init(this)
        HostMode.init(this)
        TrustStore.init(this)
    }
}
