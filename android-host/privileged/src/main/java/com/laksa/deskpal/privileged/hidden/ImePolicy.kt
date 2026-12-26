package com.laksa.deskpal.privileged.hidden

import android.os.Build

/**
 * Keeps the on-screen keyboard off the virtual desktop display (M4): the laptop keyboard is the
 * input there, and a soft keyboard would cover the desktop.
 */
internal object ImePolicy {

    // android.view.WindowManager.DISPLAY_IME_POLICY_HIDE (@hide, API 31+)
    private const val DISPLAY_IME_POLICY_HIDE = 2

    /** Returns a short description of what was applied, for logs. Throws when no API works. */
    fun hideSoftKeyboard(displayId: Int): String {
        val windowManager = HiddenApi.asInterface(
            requireNotNull(HiddenApi.getService("window")) { "window service not found" },
            "android.view.IWindowManager",
        )
        val cls = windowManager.javaClass
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            // IWindowManager.setDisplayImePolicy(int displayId, int imePolicy)
            cls.getMethod("setDisplayImePolicy", Int::class.javaPrimitiveType, Int::class.javaPrimitiveType)
                .invoke(windowManager, displayId, DISPLAY_IME_POLICY_HIDE)
            "setDisplayImePolicy(HIDE)"
        } else {
            // API 30: IWindowManager.setShouldShowIme(int displayId, boolean shouldShow)
            cls.getMethod("setShouldShowIme", Int::class.javaPrimitiveType, Boolean::class.javaPrimitiveType)
                .invoke(windowManager, displayId, false)
            "setShouldShowIme(false)"
        }
    }
}
