package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Typeface
import android.view.Gravity
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import com.qiyu.moonny.theme.CompiledTheme

class CandidateBarView(context: Context, private var theme: CompiledTheme) : LinearLayout(context) {
    interface Listener {
        fun onCandidateClick(index: Int)
        fun onCandidateLongClick(index: Int)
    }

    var listener: Listener? = null

    private val density = context.resources.displayMetrics.density

    private val preeditView = TextView(context).apply {
        textSize = 12f
        setPadding((12 * density).toInt(), (4 * density).toInt(), (12 * density).toInt(), 0)
        visibility = GONE
    }

    private val candidateRow = LinearLayout(context).apply {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = (42 * density).toInt()
    }

    private val scrollView = HorizontalScrollView(context).apply {
        isHorizontalScrollBarEnabled = false
        addView(candidateRow)
    }

    init {
        orientation = VERTICAL
        minimumHeight = (42 * density).toInt()
        addView(preeditView)
        addView(scrollView, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
        applyTheme(theme)
    }

    fun applyTheme(newTheme: CompiledTheme) {
        theme = newTheme
        setBackgroundColor(theme.candidateBg)
        preeditView.setTextColor(theme.keyHintText)
    }

    fun render(preedit: String, candidates: List<String>, incognito: Boolean) {
        if (incognito) {
            preeditView.visibility = GONE
            candidateRow.removeAllViews()
            return
        }
        preeditView.text = preedit
        preeditView.visibility = if (preedit.isEmpty()) GONE else VISIBLE

        candidateRow.removeAllViews()
        candidates.forEachIndexed { idx, word ->
            val tv = TextView(context).apply {
                text = word
                textSize = 17f
                typeface = if (idx == 0) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
                setTextColor(theme.keyText)
                setPadding((14 * density).toInt(), (8 * density).toInt(), (14 * density).toInt(), (8 * density).toInt())
                setOnClickListener { listener?.onCandidateClick(idx) }
                setOnLongClickListener {
                    listener?.onCandidateLongClick(idx)
                    true
                }
            }
            candidateRow.addView(tv)
        }
        scrollView.scrollTo(0, 0)
    }
}
