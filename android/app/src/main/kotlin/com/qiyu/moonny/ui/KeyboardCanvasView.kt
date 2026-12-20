package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityEvent
import com.qiyu.moonny.layout.KeyAction
import com.qiyu.moonny.layout.KeyboardSizePrefs
import com.qiyu.moonny.layout.KeySpec
import com.qiyu.moonny.layout.LayoutCalculator
import com.qiyu.moonny.layout.RenderedKey
import com.qiyu.moonny.theme.CompiledTheme
import kotlin.math.abs

/**
 * High-refresh-rate custom Canvas keyboard:
 * - Caches static key layer into an offscreen Bitmap.
 * - ACTION_DOWN triggers haptic + local dirtyRect invalidation only (never blocks on Rust).
 * - ACTION_UP (when confirmed not a swipe gesture) commits the key to the listener.
 * - Supports long-press repeating Backspace and spacebar swipe cursor movement.
 */
class KeyboardCanvasView(
    context: Context,
    private var theme: CompiledTheme,
    private var sizePrefs: KeyboardSizePrefs,
) : View(context) {

    interface Listener {
        fun onKeyCommitted(spec: KeySpec)
        fun onCursorSwipe(deltaSteps: Int)
    }

    var listener: Listener? = null

    private var rows: List<List<KeySpec>> = emptyList()
    private var renderedKeys: List<RenderedKey> = emptyList()
    private var staticCache: Bitmap? = null
    private var pressedKey: RenderedKey? = null

    private var downX = 0f
    private var downY = 0f
    private var isSwiping = false
    private var lastSwipeCursorX = 0f

    private val handler = Handler(Looper.getMainLooper())
    private val backspaceRepeater = object : Runnable {
        override fun run() {
            if (pressedKey?.spec?.action == KeyAction.BACKSPACE) {
                listener?.onKeyCommitted(pressedKey!!.spec)
                handler.postDelayed(this, 55L)
            }
        }
    }

    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val keyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val shadowPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val hintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.RIGHT }

    init {
        isClickable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    fun updateTheme(newTheme: CompiledTheme) {
        theme = newTheme
        rebuildStaticCache()
        invalidate()
    }

    fun updateLayout(newRows: List<List<KeySpec>>, newPrefs: KeyboardSizePrefs = sizePrefs) {
        rows = newRows
        sizePrefs = newPrefs
        recomputeGeometry()
        rebuildStaticCache()
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val h = ((sizePrefs.heightDp + sizePrefs.bottomInsetDp) * resources.displayMetrics.density).toInt()
        setMeasuredDimension(w, h)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        recomputeGeometry()
        rebuildStaticCache()
    }

    private fun recomputeGeometry() {
        if (width <= 0 || height <= 0 || rows.isEmpty()) return
        val density = resources.displayMetrics.density
        val keyAreaHeight = height - sizePrefs.bottomInsetDp * density
        renderedKeys = LayoutCalculator.computeKeys(
            rows = rows,
            totalWidthPx = width.toFloat(),
            totalHeightPx = keyAreaHeight,
            density = density,
            prefs = sizePrefs,
        )
    }

    private fun rebuildStaticCache() {
        if (width <= 0 || height <= 0) return
        staticCache?.recycle()
        val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        bgPaint.color = theme.keyboardBg
        c.drawRect(0f, 0f, width.toFloat(), height.toFloat(), bgPaint)
        for (rk in renderedKeys) {
            drawSingleKey(c, rk, pressed = false)
        }
        staticCache = bmp
    }

    private fun drawSingleKey(canvas: Canvas, rk: RenderedKey, pressed: Boolean) {
        val d = resources.displayMetrics.density
        val radius = theme.cornerRadiusDp * d
        val rect = rk.drawRect

        if (!pressed && theme.shadowOffsetYDp > 0f && (theme.keyShadow ushr 24) > 0) {
            shadowPaint.color = theme.keyShadow
            val sr = RectF(rect.left, rect.top + theme.shadowOffsetYDp * d, rect.right, rect.bottom + theme.shadowOffsetYDp * d)
            canvas.drawRoundRect(sr, radius, radius, shadowPaint)
        }

        keyPaint.color = when {
            pressed -> theme.keyPressedBg
            rk.spec.action == KeyAction.ENTER -> theme.enterKeyBg
            rk.spec.isActionKey -> theme.actionKeyBg
            else -> theme.keyBg
        }
        canvas.drawRoundRect(rect, radius, radius, keyPaint)

        if (theme.borderWidthDp > 0f && (theme.keyBorder ushr 24) > 0) {
            borderPaint.color = theme.keyBorder
            borderPaint.strokeWidth = theme.borderWidthDp * d
            canvas.drawRoundRect(rect, radius, radius, borderPaint)
        }

        textPaint.color = if (rk.spec.action == KeyAction.ENTER) theme.enterKeyText else theme.keyText
        textPaint.textSize = 18f * d * sizePrefs.fontScale
        val baseline = rect.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f
        canvas.drawText(rk.spec.label, rect.centerX(), baseline, textPaint)

        rk.spec.hint?.let { h ->
            hintPaint.color = theme.keyHintText
            hintPaint.textSize = 10f * d * sizePrefs.fontScale
            canvas.drawText(h, rect.right - 4f * d, rect.top + 12f * d, hintPaint)
        }
    }

    override fun onDraw(canvas: Canvas) {
        staticCache?.let { canvas.drawBitmap(it, 0f, 0f, null) }
        pressedKey?.let { drawSingleKey(canvas, it, pressed = true) }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val slop = 12f * resources.displayMetrics.density
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x
                downY = event.y
                lastSwipeCursorX = event.x
                isSwiping = false
                val hit = renderedKeys.firstOrNull { it.hitRect.contains(event.x, event.y) }
                setPressedKey(hit)
                if (hit != null) {
                    performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                    contentDescription = hit.spec.label
                    sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_HOVER_ENTER)
                    if (hit.spec.action == KeyAction.BACKSPACE) {
                        handler.postDelayed(backspaceRepeater, 400L)
                    }
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val active = pressedKey ?: return true
                if (active.spec.action == KeyAction.SPACE && abs(event.x - lastSwipeCursorX) >= slop) {
                    isSwiping = true
                    val steps = ((event.x - lastSwipeCursorX) / slop).toInt()
                    if (steps != 0) {
                        listener?.onCursorSwipe(steps)
                        lastSwipeCursorX = event.x
                    }
                }
                return true
            }
            MotionEvent.ACTION_UP -> {
                handler.removeCallbacks(backspaceRepeater)
                val active = pressedKey
                setPressedKey(null)
                if (active != null && !isSwiping) {
                    listener?.onKeyCommitted(active.spec)
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                handler.removeCallbacks(backspaceRepeater)
                setPressedKey(null)
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    private fun setPressedKey(next: RenderedKey?) {
        val prev = pressedKey
        if (prev == next) return
        pressedKey = next
        prev?.let { invalidateRect(it.drawRect) }
        next?.let { invalidateRect(it.drawRect) }
    }

    private fun invalidateRect(r: RectF) {
        val pad = (4f * resources.displayMetrics.density).toInt()
        invalidate(Rect(r.left.toInt() - pad, r.top.toInt() - pad, r.right.toInt() + pad, r.bottom.toInt() + pad))
    }
}
