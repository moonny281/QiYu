package com.qiyu.moonny.service

import android.content.Context
import com.qiyu.moonny.core.QiyuPrefs
import org.json.JSONArray

/** User-defined quick phrases (常用语), kept as a small JSON array in preferences. */
class PhraseStore(ctx: Context) {
    private val sp = QiyuPrefs.get(ctx).sp

    fun list(): List<String> {
        val raw = sp.getString("phrases", null) ?: return DEFAULTS
        return try {
            val a = JSONArray(raw)
            (0 until a.length()).map { a.getString(it) }
        } catch (_: Exception) { DEFAULTS }
    }

    fun save(items: List<String>) {
        sp.edit().putString("phrases", JSONArray(items.filter { it.isNotBlank() }).toString()).apply()
    }

    companion object {
        val DEFAULTS = listOf("我马上到", "稍等一下", "谢谢！", "收到，好的", "在路上了", "晚点回复你")
    }
}
