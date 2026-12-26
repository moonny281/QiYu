package com.qiyu.moonny.layout

import android.graphics.RectF

object LayoutCalculator {
    private val ROW1 = "qwertyuiop"
    private val ROW2 = "asdfghjkl"
    private val ROW3 = "zxcvbnm"
    private val DIGITS = "1234567890"

    fun rows(r: LayoutRequest): List<KeyRow> = when (r.page) {
        PageKind.QWERTY -> qwerty(r)
        PageKind.SYMBOLS -> symbols(r, second = false)
        PageKind.SYMBOLS2 -> symbols(r, second = true)
        PageKind.NUMPAD -> numpad(r)
    }

    private fun letter(c: Char, r: LayoutRequest, hint: String?): KeySpec {
        val up = r.shift != ShiftState.OFF && !r.chinese
        val s = if (up) c.uppercaseChar().toString() else c.toString()
        return KeySpec(label = s, output = s, hint = hint, longPress = hint)
    }

    private fun qwerty(r: LayoutRequest): List<KeyRow> {
        val rows = ArrayList<KeyRow>()
        if (r.numberRow) rows.add(KeyRow(DIGITS.map { KeySpec(it.toString()) }))
        rows.add(KeyRow(ROW1.mapIndexed { i, c -> letter(c, r, if (r.numberRow) null else DIGITS[i].toString()) }))
        rows.add(KeyRow(
            listOf(KeySpec("", action = KeyAction.SPACER, weight = 0.5f)) +
                ROW2.map { letter(it, r, null) } +
                listOf(KeySpec("", action = KeyAction.SPACER, weight = 0.5f))
        ))
        // 中文拼音没有大写输入：同一位置放分词键
        val shiftKey = if (r.chinese) KeySpec("分词", action = KeyAction.SEPARATOR, weight = 1.5f, isActionKey = true)
        else KeySpec("⇧", action = KeyAction.SHIFT, weight = 1.5f, isActionKey = true)
        rows.add(KeyRow(
            listOf(shiftKey) +
                ROW3.map { letter(it, r, null) } +
                listOf(KeySpec("⌫", action = KeyAction.BACKSPACE, weight = 1.5f, isActionKey = true))
        ))
        val lang = KeySpec(if (r.chinese) "中" else "EN", action = KeyAction.MODE_LANG, weight = 1.2f, isActionKey = true)
        val sym = KeySpec("?123", action = KeyAction.MODE_SYMBOLS, weight = 1.3f, isActionKey = true)
        val enter = KeySpec(r.enterLabel, action = KeyAction.ENTER, weight = 1.7f, isActionKey = true)
        val space = KeySpec(if (r.chinese) "栖语" else "space", action = KeyAction.SPACE, weight = 3.6f)
        val last = when (r.field) {
            FieldKind.EMAIL -> listOf(
                sym, KeySpec("@", weight = 1f), space.copy(weight = 3f), KeySpec(".", weight = 1f),
                KeySpec(".com", weight = 1.4f), enter,
            )
            FieldKind.URI -> listOf(
                sym, KeySpec("/", weight = 1f), space.copy(weight = 3f), KeySpec(".", weight = 1f),
                KeySpec(".com", weight = 1.4f), enter,
            )
            else -> if (r.chinese) listOf(
                sym, lang,
                KeySpec("，", action = KeyAction.PUNCT, weight = 1f, longPress = "、"),
                space,
                KeySpec("。", action = KeyAction.PUNCT, weight = 1f, longPress = "…"),
                enter,
            ) else listOf(
                sym, lang,
                KeySpec(",", action = KeyAction.PUNCT, weight = 1f, longPress = "!"),
                space,
                KeySpec(".", action = KeyAction.PUNCT, weight = 1f, longPress = "?"),
                enter,
            )
        }
        rows.add(KeyRow(last))
        return rows
    }

    private fun p(c: String, longPress: String? = null) = KeySpec(c, action = KeyAction.PUNCT, longPress = longPress)

    private fun symbols(r: LayoutRequest, second: Boolean): List<KeyRow> {
        val rows = ArrayList<KeyRow>()
        val enter = KeySpec(r.enterLabel, action = KeyAction.ENTER, weight = 1.7f, isActionKey = true)
        val back = KeySpec("ABC", action = KeyAction.MODE_BACK, weight = 1.5f, isActionKey = true)
        val del = KeySpec("⌫", action = KeyAction.BACKSPACE, weight = 1.5f, isActionKey = true)
        val space = KeySpec(if (r.chinese) "栖语" else "space", action = KeyAction.SPACE, weight = 4.5f)
        rows.add(KeyRow(DIGITS.map { KeySpec(it.toString()) }))
        if (!second) {
            val r2 = if (r.chinese) listOf("，", "。", "？", "！", "：", "；", "“", "”", "（", "）")
            else listOf(",", ".", "?", "!", ":", ";", "\"", "'", "(", ")")
            rows.add(KeyRow(r2.map { p(it) }))
            val r3 = if (r.chinese) listOf("@", "#", "¥", "%", "&", "*", "~") else listOf("@", "#", "$", "%", "&", "*", "~")
            rows.add(KeyRow(
                listOf(KeySpec("#+=", action = KeyAction.MODE_SYMBOLS2, weight = 1.5f, isActionKey = true)) +
                    r3.map { p(it) } + listOf(del)
            ))
        } else {
            val r2 = if (r.chinese) listOf("《", "》", "「", "」", "【", "】", "—", "…", "·", "、")
            else listOf("[", "]", "{", "}", "#", "%", "^", "*", "+", "=")
            rows.add(KeyRow(r2.map { p(it) }))
            val r3 = if (r.chinese) listOf("_", "\\", "|", "~", "<", ">", "€") else listOf("_", "\\", "|", "~", "<", ">", "€")
            rows.add(KeyRow(
                listOf(KeySpec("123", action = KeyAction.MODE_SYMBOLS, weight = 1.5f, isActionKey = true)) +
                    r3.map { p(it) } + listOf(del)
            ))
        }
        rows.add(KeyRow(listOf(back, p(if (r.chinese) "，" else ","), space, p(if (r.chinese) "。" else "."), enter)))
        return rows
    }

    private fun numpad(r: LayoutRequest): List<KeyRow> {
        fun d(c: String) = KeySpec(c)
        val enter = KeySpec(r.enterLabel, action = KeyAction.ENTER, weight = 1f, isActionKey = true)
        val del = KeySpec("⌫", action = KeyAction.BACKSPACE, isActionKey = true)
        val phone = r.field == FieldKind.PHONE
        return listOf(
            KeyRow(listOf(d("1"), d("2"), d("3"), del)),
            KeyRow(listOf(d("4"), d("5"), d("6"), KeySpec(if (phone) "+" else "-", action = KeyAction.PUNCT, isActionKey = true))),
            KeyRow(listOf(d("7"), d("8"), d("9"), KeySpec(".", action = KeyAction.PUNCT, isActionKey = true))),
            KeyRow(listOf(KeySpec(if (phone) "*" else ",", action = KeyAction.PUNCT, isActionKey = true), d("0"),
                KeySpec(if (phone) "#" else "␣", output = if (phone) "#" else " ", action = if (phone) KeyAction.PUNCT else KeyAction.SPACE, isActionKey = true), enter)),
        )
    }

    /** Lay the rows out inside a [width] × [height] box; keys carry their final pixel rects. */
    fun compute(rows: List<KeyRow>, width: Float, height: Float, gap: Float, sidePad: Float, vertPad: Float): List<RenderedKey> {
        if (rows.isEmpty()) return emptyList()
        val out = ArrayList<RenderedKey>()
        val rowH = (height - vertPad * 2) / rows.size
        rows.forEachIndexed { ri, row ->
            val total = row.keys.sumOf { it.weight.toDouble() }.toFloat()
            val avail = width - sidePad * 2
            var x = sidePad
            val top = vertPad + ri * rowH
            for (k in row.keys) {
                val w = avail * (k.weight / total)
                if (k.action != KeyAction.SPACER) {
                    out.add(RenderedKey(k, RectF(x + gap / 2, top + gap / 2, x + w - gap / 2, top + rowH - gap / 2), ri))
                }
                x += w
            }
        }
        return out
    }
}
