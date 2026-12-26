package com.laksa.deskpal

import android.content.Context

/**
 * Product naming. The name is a codename pending trademark clearance, so it lives in exactly
 * one place (res/values/strings.xml) and code must read it from here, never hardcode it.
 */
object Brand {
    fun productName(context: Context): String = context.getString(R.string.product_name)
    fun linkName(context: Context): String = context.getString(R.string.link_name)
}
