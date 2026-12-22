package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.GridView
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import com.qiyu.moonny.R
import com.qiyu.moonny.theme.CompiledTheme
import uniffi.ime_ffi.FfiCandidate

private fun Context.dp(v: Float) = (v * resources.displayMetrics.density).toInt()

private fun pill(color: Int, r: Float) = GradientDrawable().apply { setColor(color); cornerRadius = r }

/** Full-height grid of every candidate (opened with the ▾ button). */
class CandidatePanelView(context: Context) : FrameLayout(context) {
    var onPick: ((Int) -> Unit)? = null
    private val grid = GridView(context).apply { numColumns = 4; selector = ColorDrawableNone; verticalSpacing = 0; horizontalSpacing = 0 }
    private var items: List<FfiCandidate> = emptyList()
    private var theme: CompiledTheme? = null

    init { addView(grid, LayoutParams(-1, -1)) }

    fun bind(list: List<FfiCandidate>, t: CompiledTheme) {
        items = list; theme = t
        grid.adapter = object : BaseAdapter() {
            override fun getCount() = items.size
            override fun getItem(p: Int) = items[p]
            override fun getItemId(p: Int) = p.toLong()
            override fun getView(p: Int, v: View?, parent: ViewGroup?): View {
                val c = items[p]
                val tv = (v as? TextView) ?: TextView(context).apply {
                    gravity = Gravity.CENTER; setSingleLine(); ellipsize = TextUtils.TruncateAt.END
                    setPadding(context.dp(6f), 0, context.dp(6f), 0)
                    layoutParams = AbsListViewParams(-1, context.dp(50f))
                }
                tv.text = c.text
                tv.textSize = 18f
                tv.typeface = if (p == 0) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
                tv.setTextColor(if (p == 0) t.accent else t.keyText)
                tv.background = pill(if (p % 2 == 0) Color.TRANSPARENT else t.divider and 0x22FFFFFF or 0x14000000, 0f)
                return tv
            }
        }
        grid.setOnItemClickListener { _, _, pos, _ -> onPick?.invoke(pos) }
    }

    @Suppress("FunctionName")
    private fun AbsListViewParams(w: Int, h: Int) = android.widget.AbsListView.LayoutParams(w, h)
}

private val ColorDrawableNone = android.graphics.drawable.ColorDrawable(Color.TRANSPARENT)

/** Emoji picker with category tabs, recents and a bottom bar. */
class EmojiPanelView(context: Context) : LinearLayout(context) {
    var onEmoji: ((String) -> Unit)? = null
    var onBack: (() -> Unit)? = null
    var onDelete: (() -> Unit)? = null
    private val tabs = LinearLayout(context).apply { orientation = HORIZONTAL }
    private val grid = GridView(context).apply { numColumns = 8; selector = ColorDrawableNone }
    private var recents: List<String> = emptyList()
    private var current = 1
    private var theme: CompiledTheme? = null
    private val tabViews = ArrayList<TextView>()

    init {
        orientation = VERTICAL
        val sc = HorizontalScrollView(context).apply { isHorizontalScrollBarEnabled = false; addView(tabs) }
        addView(sc, LayoutParams(-1, context.dp(40f)))
        addView(grid, LayoutParams(-1, 0, 1f))
        val bottom = LinearLayout(context).apply { orientation = HORIZONTAL }
        val back = TextView(context).apply { text = "ABC"; gravity = Gravity.CENTER; textSize = 14f; typeface = Typeface.DEFAULT_BOLD; setOnClickListener { onBack?.invoke() } }
        val del = ImageView(context).apply { setImageResource(R.drawable.ic_back); scaleType = ImageView.ScaleType.CENTER; setOnClickListener { onDelete?.invoke() } }
        bottom.addView(back, LayoutParams(0, -1, 1f)); bottom.addView(View(context), LayoutParams(0, -1, 5f)); bottom.addView(del, LayoutParams(0, -1, 1f))
        addView(bottom, LayoutParams(-1, context.dp(42f)))
        tag = Pair(back, del)
    }

    fun bind(t: CompiledTheme, recent: List<String>) {
        theme = t; recents = recent
        @Suppress("UNCHECKED_CAST") val pair = tag as Pair<TextView, ImageView>
        pair.first.setTextColor(t.keyHintText); pair.second.setColorFilter(t.keyHintText or (0xFF shl 24))
        tabs.removeAllViews(); tabViews.clear()
        val icons = listOf("🕘") + EmojiData.categories.map { it.first }
        icons.forEachIndexed { i, ic ->
            val tv = TextView(context).apply {
                text = ic; textSize = 18f; gravity = Gravity.CENTER
                setPadding(context.dp(14f), 0, context.dp(14f), 0)
                setOnClickListener { select(i) }
            }
            tabViews.add(tv); tabs.addView(tv, LayoutParams(-2, -1))
        }
        select(if (recents.isEmpty()) 1 else 0)
    }

    private fun select(i: Int) {
        current = i
        val t = theme ?: return
        tabViews.forEachIndexed { idx, tv -> tv.background = if (idx == i) pill(t.divider, context.dp(10f).toFloat()) else null }
        val data = if (i == 0) recents else EmojiData.items(i - 1)
        grid.adapter = object : BaseAdapter() {
            override fun getCount() = data.size
            override fun getItem(p: Int) = data[p]
            override fun getItemId(p: Int) = p.toLong()
            override fun getView(p: Int, v: View?, parent: ViewGroup?): View {
                val tv = (v as? TextView) ?: TextView(context).apply {
                    gravity = Gravity.CENTER; textSize = 24f
                    layoutParams = android.widget.AbsListView.LayoutParams(-1, context.dp(46f))
                }
                tv.text = data[p]
                return tv
            }
        }
        grid.setOnItemClickListener { _, _, pos, _ -> onEmoji?.invoke(data[pos]) }
    }
}

/** Generic titled list (clipboard history, quick phrases). */
class ListPanelView(context: Context) : LinearLayout(context) {
    var onPick: ((String) -> Unit)? = null
    var onBack: (() -> Unit)? = null
    var onAction: (() -> Unit)? = null
    private val title = TextView(context).apply { textSize = 15f; typeface = Typeface.DEFAULT_BOLD; gravity = Gravity.CENTER_VERTICAL }
    private val action = TextView(context).apply { textSize = 13f; gravity = Gravity.CENTER; setPadding(context.dp(14f), 0, context.dp(14f), 0); setOnClickListener { onAction?.invoke() } }
    private val back = ImageView(context).apply { setImageResource(R.drawable.ic_keyboard); scaleType = ImageView.ScaleType.CENTER; setOnClickListener { onBack?.invoke() } }
    private val list = ListView(context).apply { divider = null; selector = ColorDrawableNone }
    private val empty = TextView(context).apply { gravity = Gravity.CENTER; textSize = 14f }

    init {
        orientation = VERTICAL
        val head = LinearLayout(context).apply { orientation = HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(back, LayoutParams(context.dp(48f), -1))
        head.addView(title, LayoutParams(0, -1, 1f))
        head.addView(action, LayoutParams(-2, -1))
        addView(head, LayoutParams(-1, context.dp(42f)))
        val body = FrameLayout(context)
        body.addView(list, FrameLayout.LayoutParams(-1, -1))
        body.addView(empty, FrameLayout.LayoutParams(-1, -1))
        addView(body, LayoutParams(-1, 0, 1f))
    }

    fun bind(t: CompiledTheme, heading: String, actionText: String?, emptyText: String, items: List<String>) {
        title.text = heading; title.setTextColor(t.keyText)
        back.setColorFilter(t.keyHintText or (0xFF shl 24))
        action.text = actionText ?: ""; action.visibility = if (actionText == null) GONE else VISIBLE; action.setTextColor(t.accent)
        empty.text = emptyText; empty.setTextColor(t.keyHintText)
        empty.visibility = if (items.isEmpty()) VISIBLE else GONE
        list.adapter = object : BaseAdapter() {
            override fun getCount() = items.size
            override fun getItem(p: Int) = items[p]
            override fun getItemId(p: Int) = p.toLong()
            override fun getView(p: Int, v: View?, parent: ViewGroup?): View {
                val tv = (v as? TextView) ?: TextView(context).apply {
                    textSize = 15f; maxLines = 2; ellipsize = TextUtils.TruncateAt.END
                    setPadding(context.dp(14f), context.dp(10f), context.dp(14f), context.dp(10f))
                }
                tv.text = items[p]; tv.setTextColor(t.keyText)
                tv.background = pill(t.keyBg and 0x00FFFFFF or 0x66000000, context.dp(10f).toFloat())
                tv.layoutParams = android.widget.AbsListView.LayoutParams(-1, -2)
                return tv
            }
        }
        list.setOnItemClickListener { _, _, pos, _ -> onPick?.invoke(items[pos]) }
    }
}
