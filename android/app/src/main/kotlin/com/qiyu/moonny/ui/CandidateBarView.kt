package com.qiyu.moonny.ui

import android.content.Context
import android.graphics.Typeface
import android.view.Gravity
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import com.qiyu.moonny.theme.CompiledTheme

/**
 * Displays:
 * 1. Independent Preedit Strip (avoids ComposingText bugs in WeChat / WebViews).
 * 2. Scrollable Candidate Row with tap-to-commit and long-press-to-delete/unpin.
 */
class CandidateBarView(context: Context, private var theme: CompiledTheme) : LinearLayout(context) {
    interface Listener {
        fun onCandidateClick(index: Int)
        fun onCandidateLongClick(index: Int)
    }

    var listener: Listener? = null

    private val preeditView = TextView(context).apply {
        textSize = 12f
        setPadding(24, 4, 24, 2)
        visibility = GONE
    }

    private val candidateRow = LinearLayout(context).apply {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
    }

    private val scrollView = HorizontalScrollView(context).apply {
        isHorizontalScrollBarEnabled = false
        addView(candidateRow)
    }

    init {
        orientation = VERTICAL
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
                setPadding(28, 16, 28, 16)
                setOnClickListener { listener?.onCandidateClick(idx) }
                setOnLongClickListener {
                    listener?.onCandidateLongClick(idx)
                    true
                }
            }
            candidateRow.addView(tv)
        }
    }
}
