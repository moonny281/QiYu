package com.qiyu.moonny.settings

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.view.View
import com.qiyu.moonny.theme.CompiledTheme

/** Mini keyboard thumbnail used in the theme gallery. */
class ThemePreviewView(context: Context, private val theme: CompiledTheme) : View(context) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val r = RectF()
    private val src = Rect()
    private val dst = Rect()

    override fun onDraw(c: Canvas) {
        val w = width.toFloat(); val h = height.toFloat()
        val d = resources.displayMetrics.density
        val bmp = theme.background
        if (bmp != null) {
            val vr = w / h; val br = bmp.width.toFloat() / bmp.height
            if (br > vr) { val bw = (bmp.height * vr).toInt(); src.set((bmp.width - bw) / 2, 0, (bmp.width + bw) / 2, bmp.height) }
            else { val bh = (bmp.width / vr).toInt(); src.set(0, (bmp.height - bh) / 2, bmp.width, (bmp.height + bh) / 2) }
            dst.set(0, 0, width, height); c.drawBitmap(bmp, src, dst, null)
        } else c.drawColor(theme.keyboardBg)
        // candidate strip
        p.color = if (bmp != null) 0x22FFFFFF else theme.candidateBg
        c.drawRect(0f, 0f, w, 14f * d, p)
        p.color = theme.accent; c.drawRoundRect(8f * d, 5f * d, 26f * d, 9f * d, 2f * d, 2f * d, p)
        p.color = theme.keyHintText; c.drawRoundRect(32f * d, 5f * d, 46f * d, 9f * d, 2f * d, 2f * d, p)
        val rows = intArrayOf(10, 9, 9)
        val top = 18f * d
        val rh = (h - top - 6f * d) / 4
        val gap = 2.2f * d
        val rad = (theme.cornerRadiusDp * 0.5f).coerceAtLeast(1.5f) * d
        for ((ri, n) in rows.withIndex()) {
            val pad = if (ri == 1) 8f * d else 4f * d
            val kw = (w - pad * 2) / n
            for (i in 0 until n) {
                r.set(pad + i * kw + gap / 2, top + ri * rh + gap / 2, pad + (i + 1) * kw - gap / 2, top + (ri + 1) * rh - gap / 2)
                p.color = theme.keyBg; c.drawRoundRect(r, rad, rad, p)
            }
        }
        val by = top + 3 * rh
        val pad = 4f * d
        val unit = (w - pad * 2) / 10
        r.set(pad + gap / 2, by + gap / 2, pad + unit * 1.5f - gap / 2, by + rh - gap / 2); p.color = theme.actionKeyBg; c.drawRoundRect(r, rad, rad, p)
        r.set(pad + unit * 1.5f + gap / 2, by + gap / 2, pad + unit * 7.5f - gap / 2, by + rh - gap / 2); p.color = theme.keyBg; c.drawRoundRect(r, rad, rad, p)
        r.set(pad + unit * 7.5f + gap / 2, by + gap / 2, w - pad - gap / 2, by + rh - gap / 2); p.color = theme.enterKeyBg; c.drawRoundRect(r, rad, rad, p)
    }
}
