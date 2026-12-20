package com.qiyu.moonny.layout

import android.graphics.RectF

object LayoutCalculator {
    fun buildQwertyRows(isChinese: Boolean, shiftState: ShiftState): List<List<KeySpec>> {
        fun ch(c: String, hint: String? = null): KeySpec {
            val label = if (!isChinese && shiftState != ShiftState.OFF) c.uppercase() else c
            return KeySpec(label = label, output = label, action = KeyAction.CHAR, hint = hint)
        }
        val row1 = listOf(
            ch("q", "1"), ch("w", "2"), ch("e", "3"), ch("r", "4"), ch("t", "5"),
            ch("y", "6"), ch("u", "7"), ch("i", "8"), ch("o", "9"), ch("p", "0")
        )
        val row2 = listOf("a", "s", "d", "f", "g", "h", "j", "k", "l").map { ch(it) }
        val row3 = buildList {
            add(KeySpec(if (shiftState == ShiftState.CAPS_LOCK) "⇪" else "⇧", "", KeyAction.SHIFT, 1.45f, isActionKey = true))
            listOf("z", "x", "c", "v", "b", "n", "m").forEach { add(ch(it)) }
            add(KeySpec("⌫", "", KeyAction.BACKSPACE, 1.45f, isActionKey = true))
        }
        val row4 = listOf(
            KeySpec("符", "", KeyAction.MODE_SYMBOLS, 1.4f, isActionKey = true),
            KeySpec(if (isChinese) "中/En" else "En/中", "", KeyAction.MODE_LANG, 1.4f, isActionKey = true),
            KeySpec("☺", "", KeyAction.MODE_EMOJI, 1.0f, isActionKey = true),
            KeySpec(if (isChinese) "栖语" else "Space", " ", KeyAction.SPACE, 3.6f),
            KeySpec(if (isChinese) "，" else ",", if (isChinese) "，" else ",", KeyAction.PUNCTUATION, 0.9f),
            KeySpec(if (isChinese) "。" else ".", if (isChinese) "。" else ".", KeyAction.PUNCTUATION, 0.9f),
            KeySpec("↵", "\n", KeyAction.ENTER, 1.8f, isActionKey = true),
        )
        return listOf(row1, row2, row3, row4)
    }

    fun buildSymbolRows(isChinese: Boolean): List<List<KeySpec>> {
        val r1 = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0").map {
            KeySpec(it, it, KeyAction.PUNCTUATION)
        }
        val r2 = (if (isChinese) listOf("，", "。", "？", "！", "：", "；", "“", "”", "（", "）")
        else listOf(",", ".", "?", "!", ":", ";", "\"", "'", "(", ")")).map {
            KeySpec(it, it, KeyAction.PUNCTUATION)
        }
        val r3 = buildList {
            listOf("@", "#", "¥", "%", "&", "-", "+", "=", "/").forEach {
                add(KeySpec(it, it, KeyAction.PUNCTUATION))
            }
            add(KeySpec("⌫", "", KeyAction.BACKSPACE, 1.3f, isActionKey = true))
        }
        val r4 = listOf(
            KeySpec("返回", "", KeyAction.MODE_SYMBOLS, 2.0f, isActionKey = true),
            KeySpec("空格", " ", KeyAction.SPACE, 5.0f),
            KeySpec("↵", "\n", KeyAction.ENTER, 2.0f, isActionKey = true),
        )
        return listOf(r1, r2, r3, r4)
    }

    /**
     * Computes visual drawRect and seamless hitRect (expanded by gap/2 to eliminate dead zones).
     */
    fun computeKeys(
        rows: List<List<KeySpec>>,
        totalWidthPx: Float,
        totalHeightPx: Float,
        density: Float,
        prefs: KeyboardSizePrefs,
    ): List<RenderedKey> {
        val gap = prefs.keyGapDp * density
        val sideMargin = prefs.sideMarginDp * density
        val usableW = (totalWidthPx * prefs.widthPercent - sideMargin * 2f).coerceAtLeast(100f)
        val offsetX = when (prefs.layoutMode) {
            LayoutMode.ONE_HANDED_RIGHT -> totalWidthPx - usableW - sideMargin
            LayoutMode.ONE_HANDED_LEFT -> sideMargin
            else -> (totalWidthPx - usableW) / 2f
        }
        val rowCount = rows.size.coerceAtLeast(1)
        val rowHeight = (totalHeightPx - gap * (rowCount + 1)) / rowCount
        val out = ArrayList<RenderedKey>(40)

        rows.forEachIndexed { rIdx, row ->
            val sumWeight = row.sumOf { it.weight.toDouble() }.toFloat()
            val rowTop = gap + rIdx * (rowHeight + gap)
            val totalRowGap = gap * (row.size - 1)
            val unitW = (usableW - totalRowGap) / sumWeight
            var cursorX = offsetX

            row.forEach { spec ->
                val kw = unitW * spec.weight
                val drawRect = RectF(cursorX, rowTop, cursorX + kw, rowTop + rowHeight)
                val hitRect = RectF(
                    drawRect.left - gap / 2f,
                    drawRect.top - gap / 2f,
                    drawRect.right + gap / 2f,
                    drawRect.bottom + gap / 2f
                )
                out.add(RenderedKey(spec, drawRect, hitRect))
                cursorX += kw + gap
            }
        }
        return out
    }
}
