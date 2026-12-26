package com.laksa.deskpal.privileged

import android.content.AttributionSource
import android.content.Context
import android.content.ContextWrapper
import android.os.Build
import android.os.Process

/**
 * Context that identifies itself as the shell package.
 *
 * The Context Shizuku gives us belongs to our app package, but our calls run with the shell uid.
 * System services that check "package name belongs to calling uid" (DisplayManagerService,
 * ContentProviders on some ROMs) reject that mix. Reporting the package that actually owns the
 * uid fixes it without any hidden API.
 */
internal class ShellContext(base: Context) : ContextWrapper(base) {

    private val packageName = if (Process.myUid() == Process.ROOT_UID) "root" else SHELL_PACKAGE

    override fun getPackageName(): String = packageName

    override fun getOpPackageName(): String = packageName

    override fun getAttributionSource(): AttributionSource =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            AttributionSource.Builder(Process.myUid()).setPackageName(packageName).build()
        } else {
            super.getAttributionSource()
        }

    companion object {
        const val SHELL_PACKAGE = "com.android.shell"
    }
}
