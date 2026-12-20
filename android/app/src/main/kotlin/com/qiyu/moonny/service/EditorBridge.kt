package com.qiyu.moonny.service

import android.text.InputType
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection

/**
 * Safe InputConnection wrapper with password/incognito detection and undo-commit tracking.
 */
class EditorBridge {
    private var lastCommittedLength: Int = 0

    fun isSensitiveField(info: EditorInfo?): Boolean {
        if (info == null) return false
        val variation = info.inputType and InputType.TYPE_MASK_VARIATION
        val isPassword = variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
            variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
        val noPersonalized = (info.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) != 0
        return isPassword || noPersonalized
    }

    fun commitText(ic: InputConnection?, text: String) {
        if (ic == null || text.isEmpty()) return
        ic.commitText(text, 1)
        lastCommittedLength = text.length
    }

    fun deleteOneOrUndoCommit(ic: InputConnection?): Boolean {
        if (ic == null) return false
        if (lastCommittedLength > 1) {
            ic.deleteSurroundingText(lastCommittedLength, 0)
            lastCommittedLength = 0
            return true
        }
        lastCommittedLength = 0
        ic.deleteSurroundingText(1, 0)
        return false
    }

    fun moveCursor(ic: InputConnection?, deltaSteps: Int) {
        if (ic == null || deltaSteps == 0) return
        val key = if (deltaSteps > 0) KeyEvent.KEYCODE_DPAD_RIGHT else KeyEvent.KEYCODE_DPAD_LEFT
        repeat(kotlin.math.abs(deltaSteps)) {
            ic.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, key))
            ic.sendKeyEvent(KeyEvent(KeyEvent.ACTION_UP, key))
        }
        lastCommittedLength = 0
    }

    fun clearUndoState() {
        lastCommittedLength = 0
    }
}
