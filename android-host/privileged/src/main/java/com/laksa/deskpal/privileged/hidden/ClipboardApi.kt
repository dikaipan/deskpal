package com.laksa.deskpal.privileged.hidden

import android.content.ClipData
import java.lang.reflect.Method

/** Shell-only clipboard access. Unknown signatures fail explicitly; see docs/compat.md. */
internal class ClipboardApi {
    private val clipboard = HiddenApi.asInterface(
        requireNotNull(HiddenApi.getService("clipboard")) { "clipboard service unavailable" },
        "android.content.IClipboard",
    )

    /**
     * Android 17 di vivo/iQOO (docs/compat.md): argumen tambahan nama aplikasi, privacy stack, dan
     * "dipicu pengguna". Selalu false untuk yang terakhir: yang membaca/menulis adalah program.
     */
    private fun vivoArguments(types: List<Class<*>>, clip: ClipData?): Array<Any?>? {
        val string = String::class.java
        val int = Int::class.javaPrimitiveType
        val boolean = Boolean::class.javaPrimitiveType
        val user = android.os.Process.myUid() / 100000
        return when {
            clip == null && types == listOf(string, string, string, string, int, int, boolean) ->
                arrayOf("com.android.shell", "Shell", null, null, user, 0, false)
            clip != null && types == listOf(ClipData::class.java, string, string, int, int, boolean) ->
                arrayOf(clip, "com.android.shell", null, user, 0, false)
            else -> null
        }
    }

    private fun arguments(method: Method, clip: ClipData?): Array<Any?>? {
        vivoArguments(method.parameterTypes.toList(), clip)?.let { return it }
        val types = method.parameterTypes
        val expectedPrefix = if (clip == null) 0 else 1
        if (clip != null && types.firstOrNull() != ClipData::class.java) return null
        val tail = types.drop(expectedPrefix)
        // API 30: package,user; later versions add attribution then deviceId.
        val supported = listOf(
            listOf(String::class.java, Int::class.javaPrimitiveType),
            listOf(String::class.java, String::class.java, Int::class.javaPrimitiveType),
            listOf(String::class.java, String::class.java, Int::class.javaPrimitiveType, Int::class.javaPrimitiveType),
        )
        if (tail !in supported) return null
        val result = mutableListOf<Any?>()
        if (clip != null) result.add(clip)
        result.add("com.android.shell")
        if (tail.getOrNull(1) == String::class.java) result.add(null)
        result.add(android.os.Process.myUid() / 100000)
        if (tail.size == 4) result.add(0) // default device clipboard
        return result.toTypedArray()
    }

    private fun invoke(name: String, clip: ClipData? = null): Any? {
        val candidates = clipboard.javaClass.methods.filter { it.name == name }
        for (method in candidates) {
            val args = arguments(method, clip) ?: continue
            return method.invoke(clipboard, *args)
        }
        throw IllegalStateException("IClipboard.$name unsupported on API ${android.os.Build.VERSION.SDK_INT}")
    }

    fun read(): String? {
        val clip = invoke("getPrimaryClip") as? ClipData ?: return null
        // LinkInput uses this label for its temporary non-ASCII paste fallback, not a user copy.
        if (clip.description.label?.toString() == "deskpal-text") return null
        return if (clip.itemCount == 0) null else clip.getItemAt(0).text?.toString()
    }

    fun write(text: String) {
        require(text.toByteArray(Charsets.UTF_8).size <= 60000) { "clipboard text too large" }
        invoke("setPrimaryClip", ClipData.newPlainText("", text))
    }
}
