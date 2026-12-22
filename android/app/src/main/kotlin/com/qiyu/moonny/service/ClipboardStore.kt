package com.qiyu.moonny.service

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context

/** In-memory clipboard history. Never written to disk; cleared when the IME service dies. */
class ClipboardStore(ctx: Context) {
    private val cm = ctx.getSystemService(ClipboardManager::class.java)
    val items = ArrayList<String>()
    var enabled = true
    private var started = false

    private val listener = ClipboardManager.OnPrimaryClipChangedListener {
        if (!enabled) return@OnPrimaryClipChangedListener
        val clip: ClipData = cm?.primaryClip ?: return@OnPrimaryClipChangedListener
        if (clip.description?.extras?.getBoolean("android.content.extra.IS_SENSITIVE") == true) return@OnPrimaryClipChangedListener
        if (clip.itemCount == 0) return@OnPrimaryClipChangedListener
        val t = clip.getItemAt(0).text?.toString()?.trim() ?: return@OnPrimaryClipChangedListener
        if (t.isEmpty() || t.length > 2000) return@OnPrimaryClipChangedListener
        items.remove(t)
        items.add(0, t)
        while (items.size > 20) items.removeAt(items.size - 1)
    }

    fun start() { if (!started) { cm?.addPrimaryClipChangedListener(listener); started = true } }
    fun stop() { if (started) { cm?.removePrimaryClipChangedListener(listener); started = false }; items.clear() }
}
