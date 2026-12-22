package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.widget.FrameLayout
import com.qiyu.moonny.theme.CompiledTheme

/** Root of the IME window: paints theme background colour / wallpaper behind every child. */
class ImeRootView(context: Context) : FrameLayout(context) {
    private var theme: CompiledTheme? = null
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val src = Rect()
    private val dst = Rect()

    init { setWillNotDraw(false); clipChildren = false; clipToPadding = false }

    fun setTheme(t: CompiledTheme) { theme = t; invalidate() }

    override fun onDraw(canvas: Canvas) {
        val t = theme ?: return
        val bmp = t.background
        if (bmp != null) {
            // center-crop wallpaper
            val vr = width.toFloat() / height
            val br = bmp.width.toFloat() / bmp.height
            if (br > vr) {
                val w = (bmp.height * vr).toInt()
                src.set((bmp.width - w) / 2, 0, (bmp.width + w) / 2, bmp.height)
            } else {
                val h = (bmp.width / vr).toInt()
                src.set(0, (bmp.height - h) / 2, bmp.width, (bmp.height + h) / 2)
            }
            dst.set(0, 0, width, height)
            canvas.drawBitmap(bmp, src, dst, null)
            if (t.overlayAlpha > 0f) {
                paint.color = if (t.isDark) 0xFF000000.toInt() else 0xFFFFFFFF.toInt()
                paint.alpha = (t.overlayAlpha * 255).toInt()
                canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), paint)
                paint.alpha = 255
            }
        } else {
            canvas.drawColor(t.keyboardBg)
        }
    }
}
