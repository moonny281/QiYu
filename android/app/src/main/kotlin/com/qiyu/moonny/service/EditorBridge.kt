package com.qiyu.moonny.service

import android.text.InputType
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import com.qiyu.moonny.layout.FieldKind

/** Thin wrapper over the host app's [InputConnection]. */
class EditorBridge {
    var ic: InputConnection? = null
    var info: EditorInfo? = null

    fun commit(text: String) { ic?.commitText(text, 1) }

    fun deleteBefore(n: Int) { ic?.deleteSurroundingText(n, 0) }

    fun sendKey(code: Int) {
        val c = ic ?: return
        c.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        c.sendKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    }

    fun moveCursor(steps: Int) {
        val code = if (steps < 0) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT
        repeat(kotlin.math.abs(steps)) { sendKey(code) }
    }

    fun textBefore(n: Int): String = ic?.getTextBeforeCursor(n, 0)?.toString() ?: ""

    fun autoCapsWanted(): Boolean {
        val i = info ?: return false
        return (ic?.getCursorCapsMode(i.inputType) ?: 0) != 0
    }

    private fun action(): Int {
        val i = info ?: return EditorInfo.IME_ACTION_NONE
        if ((i.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0) return EditorInfo.IME_ACTION_NONE
        if ((i.inputType and InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0) return EditorInfo.IME_ACTION_NONE
        return i.imeOptions and EditorInfo.IME_MASK_ACTION
    }

    fun enterLabel(): String = when (action()) {
        EditorInfo.IME_ACTION_GO -> "前往"
        EditorInfo.IME_ACTION_SEARCH -> "搜索"
        EditorInfo.IME_ACTION_SEND -> "发送"
        EditorInfo.IME_ACTION_NEXT -> "下一项"
        EditorInfo.IME_ACTION_DONE -> "完成"
        else -> "↵"
    }

    fun sendEnter() {
        val a = action()
        if (a != EditorInfo.IME_ACTION_NONE && a != EditorInfo.IME_ACTION_UNSPECIFIED) {
            ic?.performEditorAction(a)
        } else {
            sendKey(KeyEvent.KEYCODE_ENTER)
        }
    }

    fun fieldKind(): FieldKind {
        val t = info?.inputType ?: return FieldKind.TEXT
        val cls = t and InputType.TYPE_MASK_CLASS
        val v = t and InputType.TYPE_MASK_VARIATION
        return when (cls) {
            InputType.TYPE_CLASS_NUMBER ->
                if (v == InputType.TYPE_NUMBER_VARIATION_PASSWORD) FieldKind.PASSWORD else FieldKind.NUMBER
            InputType.TYPE_CLASS_DATETIME -> FieldKind.NUMBER
            InputType.TYPE_CLASS_PHONE -> FieldKind.PHONE
            InputType.TYPE_CLASS_TEXT -> when (v) {
                InputType.TYPE_TEXT_VARIATION_PASSWORD,
                InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
                InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD -> FieldKind.PASSWORD
                InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
                InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS -> FieldKind.EMAIL
                InputType.TYPE_TEXT_VARIATION_URI -> FieldKind.URI
                else -> FieldKind.TEXT
            }
            else -> FieldKind.TEXT
        }
    }
}
