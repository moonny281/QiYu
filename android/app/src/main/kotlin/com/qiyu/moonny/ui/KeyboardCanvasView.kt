package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Handler
import android.os.Looper
import android.util.SparseArray
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.SoundEffectConstants
import android.view.View
import com.qiyu.moonny.layout.KeyAction
import com.qiyu.moonny.layout.KeyRow
import com.qiyu.moonny.layout.KeySpec
import com.qiyu.moonny.layout.LayoutCalculator
import com.qiyu.moonny.layout.RenderedKey
import com.qiyu.moonny.layout.ShiftState
import com.qiyu.moonny.theme.CompiledTheme
import kotlin.math.abs
import kotlin.math.hypot

interface KeyboardListener {
    fun onKey(spec: KeySpec)
    /** Return true when the long press was handled (the normal tap is then suppressed). */
    fun onLongPress(spec: KeySpec): Boolean
    fun onBackspaceRepeat()
    fun onSpaceSwipe(steps: Int)
    fun onPreview(key: RenderedKey?)
}

/**
 * Single-canvas keyboard: static layer cached in a bitmap, pressed keys drawn on top.
 * Multi-touch aware, so fast two-thumb typing never drops a key.
 */
class KeyboardCanvasView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val handler = Handler(Looper.getMainLooper())

    var listener: KeyboardListener? = null
    var hapticLevel = 1
    var soundEnabled = false

    private var rows: List<KeyRow> = emptyList()
    private var keys: List<RenderedKey> = emptyList()
    private var theme: CompiledTheme? = null
    private var shift = ShiftState.OFF
    private var gapDp = 4f
    private var fontScale = 1f
    private var cache: Bitmap? = null
    private var cacheDirty = true

    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val icon = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
    private val tmp = RectF()

    private class Press(val id: Int, var key: RenderedKey, val downX: Float) {
        var longFired = false
        var swiped = false
        var lastSwipeX = downX
        var longRunnable: Runnable? = null
        var repeatRunnable: Runnable? = null
    }
    private val presses = SparseArray<Press>()

    fun setTheme(t: CompiledTheme) { theme = t; cacheDirty = true; invalidate() }
    fun setStyle(gapDp: Float, fontScale: Float) { this.gapDp = gapDp; this.fontScale = fontScale; relayout(); }
    fun setRows(r: List<KeyRow>, shiftState: ShiftState) { rows = r; shift = shiftState; relayout() }

    private fun relayout() {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w > 0 && h > 0) {
            keys = LayoutCalculator.compute(rows, w, h, gapDp * density, 3f * density, 4f * density)
        }
        cacheDirty = true
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        cache?.recycle(); cache = null
        relayout()
    }

    fun keyRects(): List<RenderedKey> = keys

    // ------------------------------------------------------------------ drawing
    override fun onDraw(canvas: Canvas) {
        val t = theme ?: return
        if (width <= 0 || height <= 0) return
        if (cacheDirty || cache == null) {
            val bmp = cache?.takeIf { it.width == width && it.height == height }
                ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { cache = it }
            bmp.eraseColor(0)
            val c = Canvas(bmp)
            for (k in keys) drawKey(c, t, k, pressed = false)
            cacheDirty = false
        }
        canvas.drawBitmap(cache!!, 0f, 0f, null)
        for (i in 0 until presses.size()) {
            val k = presses.valueAt(i).key
            drawKey(canvas, t, k, pressed = true)
        }
    }

    private fun drawKey(c: Canvas, t: CompiledTheme, k: RenderedKey, pressed: Boolean) {
        val spec = k.spec
        val r = k.rect
        val radius = t.cornerRadiusDp * density
        val isEnter = spec.action == KeyAction.ENTER
        val bg = when {
            pressed -> if (isEnter) blendDark(t.enterKeyBg) else t.keyPressedBg
            isEnter -> t.enterKeyBg
            spec.isActionKey || spec.action == KeyAction.SHIFT -> t.actionKeyBg
            else -> t.keyBg
        }
        val shadowDy = t.shadowOffsetYDp * density
        if (!pressed && t.keyShadow != 0 && Color_alpha(t.keyShadow) > 0 && t.elevationDp > 0f) {
            fill.color = t.keyShadow
            tmp.set(r.left, r.top + shadowDy, r.right, r.bottom + shadowDy)
            c.drawRoundRect(tmp, radius, radius, fill)
        }
        fill.color = bg
        val inset = if (pressed) 0.6f * density else 0f
        tmp.set(r.left + inset, r.top + inset, r.right - inset, r.bottom - inset)
        c.drawRoundRect(tmp, radius, radius, fill)
        if (t.borderWidthDp > 0f && Color_alpha(t.keyBorder) > 0) {
            stroke.color = t.keyBorder
            stroke.strokeWidth = t.borderWidthDp * density
            c.drawRoundRect(tmp, radius, radius, stroke)
        }

        val fg = if (isEnter) t.enterKeyText else t.keyText
        text.color = fg
        val cx = r.centerX()
        val cy = r.centerY()
        val base = (minOf(r.height() * 0.40f, 24f * density)) * fontScale
        when (spec.action) {
            KeyAction.SHIFT -> {
                icon.color = fg
                icon.strokeWidth = 1.8f * density
                KeyIcons.shift(c, cx, cy, base * 0.9f, icon, shift != ShiftState.OFF, shift == ShiftState.LOCKED)
            }
            KeyAction.BACKSPACE -> { icon.color = fg; icon.strokeWidth = 1.8f * density; KeyIcons.backspace(c, cx, cy, base * 0.95f, icon) }
            KeyAction.ENTER -> if (spec.label == "↵") {
                icon.color = fg; icon.strokeWidth = 1.9f * density; KeyIcons.enter(c, cx, cy, base * 0.95f, icon)
            } else drawLabel(c, spec.label, cx, cy, base * 0.62f, Typeface.DEFAULT_BOLD)
            KeyAction.SPACE -> drawLabel(c, spec.label, cx, cy, base * 0.5f, Typeface.DEFAULT, alpha = 150)
            KeyAction.MODE_LANG, KeyAction.MODE_SYMBOLS, KeyAction.MODE_SYMBOLS2, KeyAction.MODE_BACK ->
                drawLabel(c, spec.label, cx, cy, base * 0.62f, Typeface.DEFAULT_BOLD)
            else -> {
                val size = if (spec.label.length > 1) base * 0.62f else base
                drawLabel(c, spec.label, cx, cy, size, Typeface.DEFAULT)
                spec.hint?.let {
                    text.color = t.keyHintText
                    text.textSize = base * 0.38f
                    text.typeface = Typeface.DEFAULT
                    c.drawText(it, r.right - 7f * density, r.top + base * 0.50f, text.apply { textAlign = Paint.Align.RIGHT })
                    text.textAlign = Paint.Align.CENTER
                }
            }
        }
    }

    private fun drawLabel(c: Canvas, s: String, cx: Float, cy: Float, size: Float, tf: Typeface, alpha: Int = 255) {
        text.textSize = size
        text.typeface = tf
        text.alpha = alpha
        val m = text.fontMetrics
        c.drawText(s, cx, cy - (m.ascent + m.descent) / 2f, text)
        text.alpha = 255
    }

    @Suppress("FunctionName")
    private fun Color_alpha(c: Int) = c ushr 24

    private fun blendDark(c: Int): Int {
        val a = c ushr 24
        val r = ((c shr 16) and 0xFF) * 85 / 100
        val g = ((c shr 8) and 0xFF) * 85 / 100
        val b = (c and 0xFF) * 85 / 100
        return (a shl 24) or (r shl 16) or (g shl 8) or b
    }

    // ------------------------------------------------------------------ touch
    private fun hit(x: Float, y: Float): RenderedKey? {
        var best: RenderedKey? = null
        var bestD = Float.MAX_VALUE
        for (k in keys) {
            val r = k.rect
            val gx = gapDp * density / 2
            if (x >= r.left - gx && x <= r.right + gx && y >= r.top - gx && y <= r.bottom + gx) {
                val d = hypot(x - r.centerX(), y - r.centerY())
                if (d < bestD) { bestD = d; best = k }
            }
        }
        return best
    }

    private fun feedback() {
        when (hapticLevel) {
            1 -> performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            2 -> performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        }
        if (soundEnabled) playSoundEffect(SoundEffectConstants.CLICK)
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = e.actionIndex
                val k = hit(e.getX(idx), e.getY(idx)) ?: return true
                val id = e.getPointerId(idx)
                val p = Press(id, k, e.getX(idx))
                presses.put(id, p)
                feedback()
                listener?.onPreview(k)
                scheduleLong(p)
                invalidate()
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until e.pointerCount) {
                    val p = presses.get(e.getPointerId(i)) ?: continue
                    val x = e.getX(i)
                    val y = e.getY(i)
                    if (p.key.spec.action == KeyAction.SPACE && !p.longFired) {
                        val step = 22f * density
                        if (abs(x - p.downX) > step * 1.2f || p.swiped) {
                            p.swiped = true
                            val steps = ((x - p.lastSwipeX) / step).toInt()
                            if (steps != 0) { p.lastSwipeX += steps * step; listener?.onSpaceSwipe(steps) }
                        }
                    } else if (!p.longFired) {
                        val nk = hit(x, y)
                        if (nk != null && nk !== p.key) {
                            cancelTimers(p)
                            p.key = nk
                            listener?.onPreview(nk)
                            scheduleLong(p)
                            invalidate()
                        }
                    }
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val idx = e.actionIndex
                val p = presses.get(e.getPointerId(idx))
                if (p != null) { finish(p, cancelled = false) }
            }
            MotionEvent.ACTION_CANCEL -> {
                for (i in presses.size() - 1 downTo 0) finish(presses.valueAt(i), cancelled = true)
            }
        }
        return true
    }

    private fun scheduleLong(p: Press) {
        val spec = p.key.spec
        if (spec.action == KeyAction.BACKSPACE) {
            val rep = object : Runnable {
                override fun run() {
                    p.longFired = true
                    listener?.onBackspaceRepeat()
                    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                    handler.postDelayed(this, 45)
                }
            }
            p.repeatRunnable = rep
            handler.postDelayed(rep, 380)
        } else if (spec.longPress != null || spec.action == KeyAction.MODE_LANG || spec.action == KeyAction.SPACE) {
            val run = Runnable {
                if (listener?.onLongPress(spec) == true) {
                    p.longFired = true
                    listener?.onPreview(null)
                    performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                }
            }
            p.longRunnable = run
            handler.postDelayed(run, 360)
        }
    }

    private fun cancelTimers(p: Press) {
        p.longRunnable?.let { handler.removeCallbacks(it) }
        p.repeatRunnable?.let { handler.removeCallbacks(it) }
        p.longRunnable = null
        p.repeatRunnable = null
    }

    private fun finish(p: Press, cancelled: Boolean) {
        cancelTimers(p)
        presses.remove(p.id)
        listener?.onPreview(null)
        if (!cancelled && !p.longFired && !p.swiped) listener?.onKey(p.key.spec)
        invalidate()
    }

    override fun onDetachedFromWindow() {
        for (i in 0 until presses.size()) cancelTimers(presses.valueAt(i))
        presses.clear()
        super.onDetachedFromWindow()
    }
}
