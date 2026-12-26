package com.laksa.deskpal.privileged

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.Process
import android.util.Log
import com.laksa.deskpal.privileged.hidden.BinderDelivery

/**
 * Receives the privileged process' Binder. Only the shell (or root) uid may deliver it; the call
 * is made by our own privileged process straight through IContentProvider (see [BinderDelivery]).
 */
class BinderProvider : ContentProvider() {

    override fun onCreate(): Boolean = true

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle? {
        if (method != BinderDelivery.METHOD) return null
        val uid = Binder.getCallingUid()
        if (uid != SHELL_UID && uid != Process.ROOT_UID) {
            Log.w(TAG, "rejected binder from uid $uid")
            return null
        }
        extras?.classLoader = javaClass.classLoader
        val binder = extras?.getBinder(BinderDelivery.KEY_BINDER) ?: return null
        PrivilegedConnection.onBinderReceived(binder)
        return Bundle()
    }

    override fun query(uri: Uri, projection: Array<String>?, selection: String?, selectionArgs: Array<String>?, sortOrder: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<String>?): Int = 0

    companion object {
        private const val TAG = "DeskpalBinderProvider"
        private const val SHELL_UID = 2000

        fun authority(packageName: String) = "$packageName.binder"
    }
}
