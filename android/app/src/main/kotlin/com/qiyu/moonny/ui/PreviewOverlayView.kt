package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.view.MotionEvent
import android.view.View
import com.qiyu.moonny.theme.CompiledTheme

/** Transparent layer above the whole IME that draws the key-preview bubble (may rise over the candidate bar). */
class PreviewOverlayView(context: Context) : View(context) {
    private val d = resources.displayMetrics.density
    private val bg = Paint(Paint.ANTI_ALIAS_FLAG)
    private val tx = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER; typeface = Typeface.DEFAULT_BOLD }
    private val shadow = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x33000000 }
    private val rect = RectF()
    private var key = RectF()
    private var label: String? = null
    private var theme: CompiledTheme? = null
    var offsetY = 0f

    init { isClickable = false; isFocusable = false }

    fun setTheme(t: CompiledTheme) { theme = t; invalidate() }

    fun show(r: RectF?, text: String?) {
        if (r == null || text.isNullOrEmpty()) { label = null } else { key.set(r); label = text }
        invalidate()
    }

    override fun onTouchEvent(event: MotionEvent?): Boolean = false

    /**
     * The IME window is wrap_content. A plain View would take the whole available height when measured
     * AT_MOST and stretch the keyboard over the screen, so only fill the parent when told an exact size.
     */
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.EXACTLY) MeasureSpec.getSize(widthMeasureSpec) else 0
        val h = if (MeasureSpec.getMode(heightMeasureSpec) == MeasureSpec.EXACTLY) MeasureSpec.getSize(heightMeasureSpec) else 0
        setMeasuredDimension(w, h)
    }

    override fun onDraw(c: Canvas) {
        val s = label ?: return
        val t = theme ?: return
        val w = maxOf(key.width() * 1.35f, 54f * d)
        val h = 62f * d
        var left = key.centerX() - w / 2
        left = left.coerceIn(2f * d, width - w - 2f * d)
        val bottom = key.top + offsetY - 2f * d
        rect.set(left, bottom - h, left + w, bottom)
        if (rect.top < 0f) rect.offset(0f, -rect.top)
        c.drawRoundRect(rect.left, rect.top + 2f * d, rect.right, rect.bottom + 2f * d, 12f * d, 12f * d, shadow)
        bg.color = t.popupBg
        c.drawRoundRect(rect, 12f * d, 12f * d, bg)
        tx.color = t.popupText
        tx.textSize = 28f * d
        val m = tx.fontMetrics
        c.drawText(s, rect.centerX(), rect.centerY() - (m.ascent + m.descent) / 2f, tx)
    }
}
