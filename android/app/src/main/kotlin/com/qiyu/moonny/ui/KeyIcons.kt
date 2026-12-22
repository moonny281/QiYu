package com.qiyu.moonny.ui

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path

/** Vector glyphs drawn straight onto the keyboard canvas (crisp at any density, themable). */
object KeyIcons {
    private val path = Path()

    fun shift(c: Canvas, cx: Float, cy: Float, s: Float, p: Paint, filled: Boolean, locked: Boolean) {
        val h = s / 2
        path.reset()
        path.moveTo(cx, cy - h)
        path.lineTo(cx + h, cy)
        path.lineTo(cx + h * 0.45f, cy)
        path.lineTo(cx + h * 0.45f, cy + h * 0.85f)
        path.lineTo(cx - h * 0.45f, cy + h * 0.85f)
        path.lineTo(cx - h * 0.45f, cy)
        path.lineTo(cx - h, cy)
        path.close()
        val old = p.style
        p.style = if (filled) Paint.Style.FILL_AND_STROKE else Paint.Style.STROKE
        c.drawPath(path, p)
        if (locked) {
            p.style = Paint.Style.FILL
            c.drawRect(cx - h * 0.45f, cy + h * 1.05f, cx + h * 0.45f, cy + h * 1.2f, p)
        }
        p.style = old
    }

    fun backspace(c: Canvas, cx: Float, cy: Float, s: Float, p: Paint) {
        val w = s * 1.15f
        val h = s * 0.8f
        val l = cx - w / 2
        val r = cx + w / 2
        path.reset()
        path.moveTo(l, cy)
        path.lineTo(l + h * 0.55f, cy - h / 2)
        path.lineTo(r, cy - h / 2)
        path.lineTo(r, cy + h / 2)
        path.lineTo(l + h * 0.55f, cy + h / 2)
        path.close()
        val old = p.style
        p.style = Paint.Style.STROKE
        c.drawPath(path, p)
        val k = h * 0.17f
        val xc = cx + w * 0.1f
        c.drawLine(xc - k, cy - k, xc + k, cy + k, p)
        c.drawLine(xc - k, cy + k, xc + k, cy - k, p)
        p.style = old
    }

    fun enter(c: Canvas, cx: Float, cy: Float, s: Float, p: Paint) {
        val old = p.style
        p.style = Paint.Style.STROKE
        path.reset()
        val h = s * 0.45f
        path.moveTo(cx + h, cy - h * 0.8f)
        path.lineTo(cx + h, cy + h * 0.2f)
        path.lineTo(cx - h, cy + h * 0.2f)
        c.drawPath(path, p)
        path.reset()
        path.moveTo(cx - h + h * 0.55f, cy + h * 0.2f - h * 0.55f)
        path.lineTo(cx - h, cy + h * 0.2f)
        path.lineTo(cx - h + h * 0.55f, cy + h * 0.2f + h * 0.55f)
        c.drawPath(path, p)
        p.style = old
    }
}
