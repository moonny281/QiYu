package com.qiyu.moonny.settings

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.CompoundButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView

/** Colour palette of the settings screens (follows the system light/dark setting). */
class Pal(ctx: Context) {
    val dark = (ctx.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    val bg = if (dark) 0xFF14120F.toInt() else 0xFFF4F1EA.toInt()
    val card = if (dark) 0xFF211E1A.toInt() else 0xFFFFFFFF.toInt()
    val text = if (dark) 0xFFF1ECE3.toInt() else 0xFF2B2926.toInt()
    val sub = if (dark) 0xFF9C958A.toInt() else 0xFF7A756B.toInt()
    val accent = 0xFFD95D39.toInt()
    val divider = if (dark) 0xFF332F29.toInt() else 0xFFEAE5DA.toInt()
}

fun Context.dp(v: Float): Int = (v * resources.displayMetrics.density).toInt()

fun rounded(color: Int, radiusDp: Float, ctx: Context, strokeColor: Int = 0, strokeDp: Float = 0f) = GradientDrawable().apply {
    setColor(color); cornerRadius = ctx.dp(radiusDp).toFloat()
    if (strokeDp > 0f) setStroke(ctx.dp(strokeDp), strokeColor)
}

object SettingsUi {
    fun section(ctx: Context, p: Pal, text: String) = TextView(ctx).apply {
        this.text = text; textSize = 13f; setTextColor(p.accent); typeface = Typeface.DEFAULT_BOLD
        setPadding(ctx.dp(22f), ctx.dp(20f), ctx.dp(22f), ctx.dp(8f))
    }

    fun note(ctx: Context, p: Pal, text: String) = TextView(ctx).apply {
        this.text = text; textSize = 12.5f; setTextColor(p.sub); setLineSpacing(0f, 1.25f)
        setPadding(ctx.dp(22f), ctx.dp(8f), ctx.dp(22f), ctx.dp(4f))
    }

    fun card(ctx: Context, p: Pal, vararg rows: View): LinearLayout {
        val c = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            background = rounded(p.card, 16f, ctx)
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { setMargins(ctx.dp(14f), 0, ctx.dp(14f), 0) }
        }
        rows.forEachIndexed { i, r ->
            if (i > 0) c.addView(View(ctx).apply { setBackgroundColor(p.divider) }, LinearLayout.LayoutParams(-1, 1).apply { marginStart = ctx.dp(16f) })
            c.addView(r)
        }
        return c
    }

    private fun titles(ctx: Context, p: Pal, title: String, sub: String?): LinearLayout = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        addView(TextView(ctx).apply { text = title; textSize = 16f; setTextColor(p.text) })
        if (!sub.isNullOrEmpty()) addView(TextView(ctx).apply { text = sub; textSize = 12.5f; setTextColor(p.sub); setPadding(0, ctx.dp(2f), 0, 0) })
    }

    private fun rowBase(ctx: Context): LinearLayout = LinearLayout(ctx).apply {
        orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        setPadding(ctx.dp(16f), ctx.dp(13f), ctx.dp(14f), ctx.dp(13f))
        minimumHeight = ctx.dp(54f)
    }

    fun switchRow(ctx: Context, p: Pal, title: String, sub: String?, checked: Boolean, onChange: (Boolean) -> Unit): View {
        val row = rowBase(ctx)
        val sw = Switch(ctx).apply {
            isChecked = checked
            setOnCheckedChangeListener { _: CompoundButton, v: Boolean -> onChange(v) }
        }
        row.addView(titles(ctx, p, title, sub), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(sw)
        row.setOnClickListener { sw.toggle() }
        return row
    }

    fun navRow(ctx: Context, p: Pal, iconRes: Int?, title: String, sub: String?, onClick: () -> Unit): View {
        val row = rowBase(ctx)
        if (iconRes != null) row.addView(ImageView(ctx).apply {
            setImageResource(iconRes); setColorFilter(p.accent)
        }, LinearLayout.LayoutParams(ctx.dp(24f), ctx.dp(24f)).apply { marginEnd = ctx.dp(14f) })
        row.addView(titles(ctx, p, title, sub), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(ImageView(ctx).apply { setImageResource(com.qiyu.moonny.R.drawable.ic_chevron_right); setColorFilter(p.sub) }, LinearLayout.LayoutParams(ctx.dp(20f), ctx.dp(20f)))
        row.setOnClickListener { onClick() }
        return row
    }

    fun buttonRow(ctx: Context, p: Pal, title: String, sub: String?, danger: Boolean = false, onClick: () -> Unit): View {
        val row = rowBase(ctx)
        val t = titles(ctx, p, title, sub)
        (t.getChildAt(0) as TextView).setTextColor(if (danger) 0xFFD64545.toInt() else p.accent)
        row.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
        row.setOnClickListener { onClick() }
        return row
    }

    fun infoRow(ctx: Context, p: Pal, title: String, value: String): View {
        val row = rowBase(ctx)
        row.addView(TextView(ctx).apply { text = title; textSize = 16f; setTextColor(p.text) }, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(TextView(ctx).apply { text = value; textSize = 14f; setTextColor(p.sub) })
        return row
    }

    fun sliderRow(ctx: Context, p: Pal, title: String, min: Float, max: Float, step: Float, value: Float,
                  fmt: (Float) -> String, onChange: (Float) -> Unit): View {
        val row = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL; setPadding(ctx.dp(16f), ctx.dp(12f), ctx.dp(16f), ctx.dp(8f)) }
        val head = LinearLayout(ctx).apply { orientation = LinearLayout.HORIZONTAL }
        val vt = TextView(ctx).apply { text = fmt(value); textSize = 14f; setTextColor(p.sub) }
        head.addView(TextView(ctx).apply { text = title; textSize = 16f; setTextColor(p.text) }, LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(vt)
        val steps = ((max - min) / step).toInt()
        val sb = SeekBar(ctx).apply {
            this.max = steps; progress = ((value - min) / step).toInt().coerceIn(0, steps)
            progressTintList = android.content.res.ColorStateList.valueOf(p.accent)
            thumbTintList = android.content.res.ColorStateList.valueOf(p.accent)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, pr: Int, fromUser: Boolean) {
                    val v = min + pr * step
                    vt.text = fmt(v)
                    if (fromUser) onChange(v)
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        row.addView(head); row.addView(sb)
        return row
    }

    fun segmentRow(ctx: Context, p: Pal, title: String, options: List<String>, selected: Int, onSelect: (Int) -> Unit): View {
        val row = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL; setPadding(ctx.dp(16f), ctx.dp(12f), ctx.dp(16f), ctx.dp(14f)) }
        row.addView(TextView(ctx).apply { text = title; textSize = 16f; setTextColor(p.text); setPadding(0, 0, 0, ctx.dp(8f)) })
        val seg = LinearLayout(ctx).apply { orientation = LinearLayout.HORIZONTAL; background = rounded(p.divider, 10f, ctx) }
        val views = ArrayList<TextView>()
        fun paint(sel: Int) {
            views.forEachIndexed { i, tv ->
                tv.background = if (i == sel) rounded(p.accent, 10f, ctx) else null
                tv.setTextColor(if (i == sel) Color.WHITE else p.text)
            }
        }
        options.forEachIndexed { i, o ->
            val tv = TextView(ctx).apply {
                text = o; textSize = 14f; gravity = Gravity.CENTER; setPadding(0, ctx.dp(9f), 0, ctx.dp(9f))
                setOnClickListener { paint(i); onSelect(i) }
            }
            views.add(tv)
            seg.addView(tv, LinearLayout.LayoutParams(0, -2, 1f))
        }
        paint(selected)
        row.addView(seg, LinearLayout.LayoutParams(-1, -2))
        return row
    }

    fun spacer(ctx: Context, dpH: Float) = View(ctx).apply { layoutParams = ViewGroup.LayoutParams(-1, ctx.dp(dpH)) }
}
