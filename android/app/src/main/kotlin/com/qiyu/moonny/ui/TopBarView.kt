package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.TextView
import com.qiyu.moonny.R
import com.qiyu.moonny.theme.CompiledTheme
import uniffi.ime_ffi.FfiCandidate

enum class Tool { CLIPBOARD, EMOJI, PHRASE, INCOGNITO, SETTINGS, HIDE }

interface TopBarListener {
    fun onCandidate(index: Int)
    fun onCandidatePin(index: Int, pinned: Boolean)
    fun onCandidateBlock(index: Int)
    fun onExpandToggle()
    fun onTool(tool: Tool)
}

/** Fixed-height strip above the keyboard: tool icons when idle, preedit + candidates while typing. */
class TopBarView(context: Context) : FrameLayout(context) {
    private val d = resources.displayMetrics.density
    var listener: TopBarListener? = null
    private var theme: CompiledTheme? = null

    private val toolbar = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    private val toolButtons = HashMap<Tool, ImageView>()

    private val composing = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL; visibility = GONE }
    private val candidateRow = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL }
    var canPin = true
    private val preedit = TextView(context).apply {
        setSingleLine(); ellipsize = TextUtils.TruncateAt.START; textSize = 12f; typeface = Typeface.MONOSPACE
        setPadding((12 * d).toInt(), (2 * d).toInt(), (12 * d).toInt(), 0); gravity = Gravity.CENTER_VERTICAL
    }
    private val scroller = HorizontalScrollView(context).apply { isHorizontalScrollBarEnabled = false; overScrollMode = OVER_SCROLL_NEVER }
    private val strip = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    private val expand = ImageView(context).apply { setPadding((10 * d).toInt(), 0, (10 * d).toInt(), 0); scaleType = ImageView.ScaleType.CENTER }

    private val notice = TextView(context).apply { gravity = Gravity.CENTER; textSize = 13f; visibility = GONE }
    private val inlineScroll = HorizontalScrollView(context).apply { isHorizontalScrollBarEnabled = false; visibility = GONE }
    val inlineRow = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }

    private var candidateFont = 1f
    private var expanded = false

    init {
        val tools = listOf(
            Tool.CLIPBOARD to R.drawable.ic_clipboard, Tool.EMOJI to R.drawable.ic_emoji, Tool.PHRASE to R.drawable.ic_phrase,
            Tool.INCOGNITO to R.drawable.ic_incognito, Tool.SETTINGS to R.drawable.ic_sliders, Tool.HIDE to R.drawable.ic_chevron_down,
        )
        for ((tool, res) in tools) {
            val iv = ImageView(context).apply {
                setImageResource(res); scaleType = ImageView.ScaleType.CENTER
                setOnClickListener { listener?.onTool(tool) }
                contentDescription = tool.name
            }
            toolButtons[tool] = iv
            toolbar.addView(iv, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f))
        }
        addView(toolbar, LayoutParams(-1, -1))

        scroller.addView(strip, ViewGroup.LayoutParams(-2, -1))
        composing.addView(preedit, LinearLayout.LayoutParams(-1, (18 * d).toInt()))
        candidateRow.addView(scroller, LinearLayout.LayoutParams(0, -1, 1f))
        candidateRow.addView(expand, LinearLayout.LayoutParams((44 * d).toInt(), -1))
        composing.addView(candidateRow, LinearLayout.LayoutParams(-1, 0, 1f))
        expand.setOnClickListener { listener?.onExpandToggle() }
        addView(composing, LayoutParams(-1, -1))

        inlineScroll.addView(inlineRow, ViewGroup.LayoutParams(-2, -1))
        addView(inlineScroll, LayoutParams(-1, -1))
        addView(notice, LayoutParams(-1, -1))
    }

    fun setTheme(t: CompiledTheme) {
        theme = t
        setBackgroundColor(if (t.hasBackground) Color.TRANSPARENT else t.candidateBg)
        for ((tool, iv) in toolButtons) if (tool != Tool.INCOGNITO) iv.setColorFilter(t.keyHintText.opaque())
        preedit.setTextColor(t.keyHintText)
        notice.setTextColor(t.keyHintText)
        expand.setColorFilter(t.keyHintText.opaque())
    }

    private fun Int.opaque() = this or (0xFF shl 24)

    fun setCandidateFont(scale: Float) { candidateFont = scale }

    /** 高亮当前已打开面板对应的快捷键 */
    fun setActiveTool(active: Tool?) {
        val t = theme ?: return
        for (tool in listOf(Tool.CLIPBOARD, Tool.EMOJI, Tool.PHRASE)) {
            toolButtons[tool]?.setColorFilter(if (tool == active) t.accent else t.keyHintText.opaque())
        }
    }

    fun setIncognito(on: Boolean) {
        val t = theme ?: return
        toolButtons[Tool.INCOGNITO]?.setColorFilter(if (on) t.accent else t.keyHintText.opaque())
    }

    fun showToolbar() {
        toolbar.visibility = VISIBLE; composing.visibility = GONE; notice.visibility = GONE
        inlineScroll.visibility = if (inlineRow.childCount > 0) VISIBLE else GONE
        if (inlineScroll.visibility == VISIBLE) toolbar.visibility = GONE
    }

    fun showNotice(text: String) {
        notice.text = text
        notice.visibility = VISIBLE; toolbar.visibility = GONE; composing.visibility = GONE; inlineScroll.visibility = GONE
    }

    fun clearInline() { inlineRow.removeAllViews(); inlineScroll.visibility = GONE }

    fun showInline(has: Boolean) {
        if (has) { inlineScroll.visibility = VISIBLE; toolbar.visibility = GONE } else showToolbar()
    }

    fun setExpanded(e: Boolean) {
        expanded = e
        expand.setImageResource(if (e) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down)
    }

    fun showCandidates(pre: String, list: List<FfiCandidate>) {
        val t = theme ?: return
        toolbar.visibility = GONE; notice.visibility = GONE; inlineScroll.visibility = GONE
        composing.visibility = VISIBLE
        preedit.text = pre
        preedit.visibility = if (pre.isEmpty()) GONE else VISIBLE   // 英文时候选占满整栏
        preedit.setTextColor(t.keyHintText)
        strip.removeAllViews()
        setExpanded(expanded)
        list.take(14).forEachIndexed { i, c ->
            val tv = TextView(context).apply {
                text = c.text
                textSize = 19f * candidateFont
                setSingleLine()
                gravity = Gravity.CENTER
                setPadding((13 * d).toInt(), 0, (13 * d).toInt(), 0)
                typeface = if (i == 0) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
                setTextColor(if (i == 0) t.accent else t.keyText)
                setOnClickListener { listener?.onCandidate(i) }
                setOnLongClickListener { v -> showMenu(v, i, c); true }
            }
            strip.addView(tv, LinearLayout.LayoutParams(-2, -1))
            if (i < list.size - 1 && i < 13) {
                strip.addView(View(context).apply { setBackgroundColor(t.divider) },
                    LinearLayout.LayoutParams((1 * d).toInt().coerceAtLeast(1), (16 * d).toInt()).apply { gravity = Gravity.CENTER_VERTICAL })
            }
        }
        scroller.scrollTo(0, 0)
        expand.visibility = if (list.size > 1) VISIBLE else GONE
    }

    private fun showMenu(anchor: View, index: Int, c: FfiCandidate) {
        val m = PopupMenu(context, anchor)
        if (canPin) m.menu.add(0, 1, 0, if (c.isPinned) "取消置顶" else "置顶「${c.text}」")
        m.menu.add(0, 2, 1, if (canPin) "不再显示此词" else "忘记此词")
        m.setOnMenuItemClickListener {
            if (it.itemId == 1) listener?.onCandidatePin(index, !c.isPinned) else listener?.onCandidateBlock(index)
            true
        }
        m.show()
    }
}
