package com.qiyu.moonny.settings

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import com.qiyu.moonny.BuildConfig
import com.qiyu.moonny.R
import com.qiyu.moonny.core.EngineHost
import com.qiyu.moonny.core.QiyuPrefs
import com.qiyu.moonny.layout.FieldKind
import com.qiyu.moonny.layout.LayoutCalculator
import com.qiyu.moonny.layout.LayoutRequest
import com.qiyu.moonny.layout.PageKind
import com.qiyu.moonny.layout.ShiftState
import com.qiyu.moonny.service.PhraseStore
import com.qiyu.moonny.theme.ThemeManager
import com.qiyu.moonny.ui.KeyboardCanvasView
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class SettingsActivity : Activity() {
    private lateinit var prefs: QiyuPrefs
    private lateinit var themes: ThemeManager
    private lateinit var pal: Pal
    private lateinit var phrases: PhraseStore
    private lateinit var body: LinearLayout
    private lateinit var titleView: TextView
    private lateinit var backBtn: ImageView
    private val stack = ArrayList<String>()
    private var current = "home"
    private var pendingPassphrase: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        prefs = QiyuPrefs.get(this); themes = ThemeManager.get(this); pal = Pal(this); phrases = PhraseStore(this)

        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(pal.bg) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        backBtn = ImageView(this).apply {
            setImageResource(R.drawable.ic_back); setColorFilter(pal.text); scaleType = ImageView.ScaleType.CENTER
            setOnClickListener { onBackPressed() }
        }
        titleView = TextView(this).apply { textSize = 22f; setTextColor(pal.text); typeface = android.graphics.Typeface.DEFAULT_BOLD }
        head.addView(backBtn, LinearLayout.LayoutParams(dp(52f), dp(56f)))
        head.addView(titleView, LinearLayout.LayoutParams(0, -2, 1f))
        root.addView(head, LinearLayout.LayoutParams(-1, dp(60f)))
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, 0, 0, dp(40f)) }
        root.addView(ScrollView(this).apply { addView(body); isFillViewport = true }, LinearLayout.LayoutParams(-1, 0, 1f))
        setContentView(root)

        root.setOnApplyWindowInsetsListener { v, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val b = insets.getInsets(WindowInsets.Type.systemBars())
                v.setPadding(b.left, b.top, b.right, b.bottom)
            } else {
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            }
            insets
        }
        if (Build.VERSION.SDK_INT >= 30 && !pal.dark) {
            window.insetsController?.setSystemBarsAppearance(
                android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
                android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
            )
        }
        show(intent.getStringExtra("page") ?: "home", push = false)
    }

    override fun onResume() { super.onResume(); if (current == "home") show("home", push = false) }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (stack.isNotEmpty()) show(stack.removeAt(stack.size - 1), push = false) else @Suppress("DEPRECATION") super.onBackPressed()
    }

    private fun show(page: String, push: Boolean = true) {
        if (push && page != current) stack.add(current)
        current = page
        body.removeAllViews()
        backBtn.visibility = if (page == "home" && stack.isEmpty()) View.GONE else View.VISIBLE
        titleView.setPadding(if (backBtn.visibility == View.GONE) dp(22f) else 0, 0, 0, 0)
        when (page) {
            "home" -> home()
            "themes" -> themesPage()
            "keyboard" -> keyboardPage()
            "input" -> inputPage()
            "data" -> dataPage()
            "words" -> wordsPage(blocked = false)
            "blocked" -> wordsPage(blocked = true)
            "phrases" -> phrasesPage()
            "privacy" -> privacyPage()
            "about" -> aboutPage()
            else -> home()
        }
    }

    private fun add(v: View) = body.addView(v)
    private fun section(t: String) = add(SettingsUi.section(this, pal, t))
    private fun card(vararg rows: View) = add(SettingsUi.card(this, pal, *rows))
    private fun note(t: String) = add(SettingsUi.note(this, pal, t))
    private fun toast(t: String) = Toast.makeText(this, t, Toast.LENGTH_SHORT).show()
    private fun bg(block: () -> Unit) = Thread { try { block() } catch (e: Throwable) { runOnUiThread { toast("操作失败：${e.message}") } } }.start()

    // ------------------------------------------------------------------ home
    private fun isEnabled(): Boolean {
        val imm = getSystemService(InputMethodManager::class.java)
        return imm.enabledInputMethodList.any { it.packageName == packageName }
    }

    private fun isSelected(): Boolean {
        val id = Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD) ?: return false
        return id.startsWith("$packageName/")
    }

    private fun home() {
        titleView.text = "栖语"
        val banner = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
            background = rounded(pal.card, 20f, this@SettingsActivity); setPadding(dp(18f), dp(18f), dp(18f), dp(18f))
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(14f), dp(4f), dp(14f), 0) }
        }
        banner.addView(ImageView(this).apply { setImageResource(R.mipmap.ic_launcher) }, LinearLayout.LayoutParams(dp(64f), dp(64f)))
        val tcol = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16f), 0, 0, 0) }
        tcol.addView(TextView(this).apply { text = "栖语输入法"; textSize = 20f; setTextColor(pal.text); typeface = android.graphics.Typeface.DEFAULT_BOLD })
        tcol.addView(TextView(this).apply { text = "本地 · 加密 · 零联网  v${BuildConfig.VERSION_NAME}"; textSize = 13f; setTextColor(pal.sub) })
        banner.addView(tcol)
        add(banner)

        val en = isEnabled(); val sel = isSelected()
        if (!(en && sel)) {
            section("开始使用")
            card(
                SettingsUi.buttonRow(this, pal, (if (en) "✓ " else "① ") + "启用栖语输入法", "在系统设置里打开栖语开关", onClick = {
                    startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
                }),
                SettingsUi.buttonRow(this, pal, (if (sel) "✓ " else "② ") + "切换到栖语", "弹出输入法选择器", onClick = {
                    getSystemService(InputMethodManager::class.java).showInputMethodPicker()
                }),
            )
        }
        section("试打一下")
        val field = EditText(this).apply {
            hint = "点这里试试栖语键盘…"; setTextColor(pal.text); setHintTextColor(pal.sub)
            background = rounded(pal.card, 14f, this@SettingsActivity); setPadding(dp(16f), dp(14f), dp(16f), dp(14f))
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(14f), 0, dp(14f), 0) }
        }
        add(field)
        section("设置")
        card(
            SettingsUi.navRow(this, pal, R.drawable.ic_palette, "皮肤外观", themes.current().name) { show("themes") },
            SettingsUi.navRow(this, pal, R.drawable.ic_keyboard, "键盘", "高度、单手、数字行、反馈") { show("keyboard") },
            SettingsUi.navRow(this, pal, R.drawable.ic_input, "输入", "双拼、模糊音、联想学习") { show("input") },
            SettingsUi.navRow(this, pal, R.drawable.ic_book, "词库与个人数据", "导入词库、用户词、加密备份") { show("data") },
            SettingsUi.navRow(this, pal, R.drawable.ic_phrase, "常用语", "${phrases.list().size} 条") { show("phrases") },
            SettingsUi.navRow(this, pal, R.drawable.ic_shield, "隐私与安全", "零网络权限") { show("privacy") },
            SettingsUi.navRow(this, pal, R.drawable.ic_info, "关于", null) { show("about") },
        )
    }

    // ------------------------------------------------------------------ themes
    private fun themesPage() {
        titleView.text = "皮肤外观"
        val list = themes.list()
        val currentId = prefs.themeId
        val grid = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(10f), 0, dp(10f), 0) }
        list.chunked(2).forEach { pair ->
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for (meta in pair) {
                val t = themes.load(meta.id) ?: continue
                val cell = LinearLayout(this).apply {
                    orientation = LinearLayout.VERTICAL; setPadding(dp(6f), dp(6f), dp(6f), dp(6f))
                    background = rounded(pal.card, 16f, this@SettingsActivity, if (meta.id == currentId) pal.accent else 0, if (meta.id == currentId) 2.5f else 0f)
                }
                cell.addView(ThemePreviewView(this, t), LinearLayout.LayoutParams(-1, dp(104f)))
                cell.addView(TextView(this).apply {
                    text = meta.name + if (meta.custom) "  · 自定义" else ""; textSize = 14f; setTextColor(pal.text)
                    setPadding(dp(4f), dp(8f), 0, dp(2f))
                })
                cell.setOnClickListener { themes.select(meta.id); show("themes", push = false) }
                if (meta.custom) cell.setOnLongClickListener {
                    AlertDialog.Builder(this).setTitle("删除皮肤").setMessage("删除「${meta.name}」？")
                        .setPositiveButton("删除") { _, _ -> themes.delete(meta.id); show("themes", push = false) }
                        .setNegativeButton("取消", null).show(); true
                }
                row.addView(cell, LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(4f), dp(4f), dp(4f), dp(4f)) })
            }
            if (pair.size == 1) row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
            grid.addView(row)
        }
        add(grid)
        section("自定义")
        card(
            SettingsUi.buttonRow(this, pal, "导入皮肤包 (.imetheme)", "皮肤包是包含 theme.json 与可选壁纸的 zip", onClick = {
                startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), REQ_THEME)
            }),
        )
        note("长按自定义皮肤可删除。制作方法见仓库 docs/THEME_SPEC.md，可用 tools/pack_theme.py 一键打包。")
    }

    // ------------------------------------------------------------------ keyboard
    private fun keyboardPage() {
        titleView.text = "键盘"
        val preview = KeyboardCanvasView(this)
        fun refresh() {
            val t = themes.current()
            preview.setTheme(t)
            preview.setStyle(prefs.keyGapDp, prefs.fontScale)
            preview.setRows(LayoutCalculator.rows(LayoutRequest(PageKind.QWERTY, true, ShiftState.OFF, false, prefs.numberRow, "↵", FieldKind.TEXT)), ShiftState.OFF)
            val h = (if (prefs.numberRow) 1.17f else 1f) * prefs.heightScale * 232f
            preview.layoutParams = FrameLayout.LayoutParams(-1, dp(h)).apply { setMargins(dp(8f), dp(4f), dp(8f), dp(4f)) }
        }
        preview.hapticLevel = 0
        add(FrameLayout(this).apply {
            background = rounded(themes.current().keyboardBg, 16f, this@SettingsActivity)
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(14f), 0, dp(14f), 0) }
            addView(preview, FrameLayout.LayoutParams(-1, dp(232f)))
        })
        refresh()
        section("尺寸")
        card(
            SettingsUi.sliderRow(this, pal, "键盘高度", 0.75f, 1.3f, 0.05f, prefs.heightScale, { "${(it * 100).toInt()}%" }) { prefs.heightScale = it; refresh() },
            SettingsUi.sliderRow(this, pal, "按键字号", 0.8f, 1.3f, 0.05f, prefs.fontScale, { "${(it * 100).toInt()}%" }) { prefs.fontScale = it; refresh() },
            SettingsUi.sliderRow(this, pal, "按键间距", 2f, 8f, 1f, prefs.keyGapDp, { "${it.toInt()} dp" }) { prefs.keyGapDp = it; refresh() },
            SettingsUi.segmentRow(this, pal, "单手模式", listOf("关闭", "靠左", "靠右"), prefs.oneHanded) { prefs.oneHanded = it },
        )
        section("布局")
        card(
            SettingsUi.switchRow(this, pal, "数字行", "在字母上方显示 1–0 一行", prefs.numberRow) { prefs.numberRow = it; refresh() },
            SettingsUi.switchRow(this, pal, "按键气泡", "按下时在手指上方放大显示字符", prefs.keyPreview) { prefs.keyPreview = it },
        )
        section("反馈")
        card(
            SettingsUi.segmentRow(this, pal, "震动", listOf("关闭", "轻", "强"), prefs.haptic) { prefs.haptic = it },
            SettingsUi.switchRow(this, pal, "按键音", "使用系统按键音效", prefs.keySound) { prefs.keySound = it },
        )
    }

    // ------------------------------------------------------------------ input
    private fun inputPage() {
        titleView.text = "输入"
        section("拼音方案")
        card(
            SettingsUi.segmentRow(this, pal, "输入方案", listOf("全拼", "小鹤双拼", "自然码"),
                when (prefs.scheme) { "xiaohe" -> 1; "ziranma" -> 2; else -> 0 }) {
                prefs.scheme = listOf("full", "xiaohe", "ziranma")[it]; applyEngineConfig()
            },
        )
        note("双拼下按键两两成音：例如小鹤「我想」= wo xl。输入栏会显示还原后的全拼。")
        section("模糊音")
        fun fz(title: String, get: () -> Boolean, set: (Boolean) -> Unit) =
            SettingsUi.switchRow(this, pal, title, null, get()) { set(it); applyEngineConfig() }
        card(
            fz("z ⇄ zh", { prefs.fuzzyZZh }) { prefs.fuzzyZZh = it },
            fz("c ⇄ ch", { prefs.fuzzyCCh }) { prefs.fuzzyCCh = it },
            fz("s ⇄ sh", { prefs.fuzzySSh }) { prefs.fuzzySSh = it },
            fz("n ⇄ l", { prefs.fuzzyNL }) { prefs.fuzzyNL = it },
            fz("f ⇄ h", { prefs.fuzzyFH }) { prefs.fuzzyFH = it },
            fz("in ⇄ ing", { prefs.fuzzyInIng }) { prefs.fuzzyInIng = it },
            fz("en ⇄ eng", { prefs.fuzzyEnEng }) { prefs.fuzzyEnEng = it },
            fz("an ⇄ ang", { prefs.fuzzyAnAng }) { prefs.fuzzyAnAng = it },
        )
        section("智能")
        card(
            SettingsUi.switchRow(this, pal, "学习我的用词", "记住常用词、造词与联想，全部加密保存在本机", prefs.learn) { prefs.learn = it; applyEngineConfig() },
            SettingsUi.switchRow(this, pal, "英文自动纠错", "空格键时把明显拼错的单词改正", prefs.englishAutocorrect) { prefs.englishAutocorrect = it; applyEngineConfig() },
            SettingsUi.switchRow(this, pal, "句首自动大写", null, prefs.autoCapitalize) { prefs.autoCapitalize = it },
            SettingsUi.switchRow(this, pal, "双击空格输入句号", "英文输入时生效", prefs.doubleSpacePeriod) { prefs.doubleSpacePeriod = it },
            SettingsUi.switchRow(this, pal, "默认中文输入", "关闭后默认以英文开始", prefs.startInChinese) { prefs.startInChinese = it },
        )
    }

    private fun applyEngineConfig() {
        bg { EngineHost.get(this)?.setConfig(prefs.toFfiConfig()) }
    }

    // ------------------------------------------------------------------ data
    private fun dataPage() {
        titleView.text = "词库与个人数据"
        val statsRow = TextView(this).apply { text = "读取中…"; textSize = 14f; setTextColor(pal.sub); setPadding(dp(16f), dp(14f), dp(16f), dp(14f)) }
        val dictBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        section("概览"); card(statsRow)
        section("词库"); card(dictBox)
        card(SettingsUi.buttonRow(this, pal, "导入词库", "支持 .txt / .tsv / .yaml (Rime) / .scel (搜狗细胞词库)", onClick = {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), REQ_DICT)
        }))
        section("个人数据")
        card(
            SettingsUi.navRow(this, pal, null, "我的用词", "查看、置顶或删除学到的词") { show("words") },
            SettingsUi.navRow(this, pal, null, "已屏蔽的词", "恢复被「不再显示」的词") { show("blocked") },
            SettingsUi.buttonRow(this, pal, "导出加密备份", "用口令加密，换机时可恢复", onClick = { askPassphrase("导出备份", "设置备份口令（至少 6 位，请牢记）") { p ->
                pendingPassphrase = p
                val stamp = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
                startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, "qiyu-$stamp.qiyubak"), REQ_BACKUP_OUT)
            } }),
            SettingsUi.buttonRow(this, pal, "导入加密备份", "合并到当前用词，不会覆盖更新的记录", onClick = { askPassphrase("导入备份", "输入备份口令") { p ->
                pendingPassphrase = p
                startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), REQ_BACKUP_IN)
            } }),
            SettingsUi.buttonRow(this, pal, "清除个人数据", "删除所有学到的词与联想，无法恢复", danger = true, onClick = {
                AlertDialog.Builder(this).setTitle("清除个人数据").setMessage("将删除所有学到的词、联想记录与被屏蔽的词。内置词库不受影响。")
                    .setPositiveButton("清除") { _, _ -> bg { EngineHost.get(this)?.clearUserData(); runOnUiThread { toast("已清除"); show("data", push = false) } } }
                    .setNegativeButton("取消", null).show()
            }),
        )
        bg {
            val e = EngineHost.get(this)
            val st = e?.stats()
            val dicts = e?.listDictionaries() ?: emptyList()
            runOnUiThread {
                statsRow.text = if (st == null) "输入引擎未就绪" else
                    "词库 ${st.dictCount} 个 · ${st.dictEntries} 词条\n我的用词 ${st.userWords} · 联想 ${st.bigrams} · 已屏蔽 ${st.blockedWords}" +
                        if (e.hasUserStore()) "" else "\n（设备尚未解锁，个人数据暂不可用）"
                dictBox.removeAllViews()
                dicts.forEachIndexed { i, d ->
                    if (i > 0) dictBox.addView(View(this).apply { setBackgroundColor(pal.divider) }, LinearLayout.LayoutParams(-1, 1))
                    dictBox.addView(if (d.builtin) SettingsUi.infoRow(this, pal, "${d.name}（内置）", "${d.entries} 条")
                    else SettingsUi.buttonRow(this, pal, d.name, "${d.entries} 条 · 点击删除", onClick = {
                        AlertDialog.Builder(this).setTitle("删除词库").setMessage("删除「${d.name}」？")
                            .setPositiveButton("删除") { _, _ -> bg { EngineHost.get(this)?.removeDictionary(d.name); runOnUiThread { show("data", push = false) } } }
                            .setNegativeButton("取消", null).show()
                    }))
                }
            }
        }
    }

    private fun wordsPage(blocked: Boolean) {
        titleView.text = if (blocked) "已屏蔽的词" else "我的用词"
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        note(if (blocked) "这些词不会再出现在候选中。点击「恢复」可重新启用。" else "按近期使用频率排序，最多显示 300 个。点击词条可删除。")
        section(""); card(box)
        bg {
            val e = EngineHost.get(this)
            val list = if (blocked) e?.listBlockedWords(300u) else e?.listUserWords(300u, System.currentTimeMillis() / 1000)
            runOnUiThread {
                if (list.isNullOrEmpty()) box.addView(TextView(this).apply { text = "暂无"; setTextColor(pal.sub); setPadding(dp(16f), dp(16f), dp(16f), dp(16f)) })
                list?.forEachIndexed { i, w ->
                    if (i > 0) box.addView(View(this).apply { setBackgroundColor(pal.divider) }, LinearLayout.LayoutParams(-1, 1))
                    box.addView(SettingsUi.buttonRow(this, pal, w.word + if (w.pinned) "  📌" else "", w.pinyin + if (blocked) " · 点击恢复" else " · 点击删除", onClick = {
                        bg { EngineHost.get(this)?.deleteUserWord(w.pinyin, w.word); runOnUiThread { show(current, push = false) } }
                    }))
                }
            }
        }
    }

    private fun askPassphrase(title: String, msg: String, then: (String) -> Unit) {
        val et = EditText(this).apply { inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; hint = "口令" }
        AlertDialog.Builder(this).setTitle(title).setMessage(msg).setView(et)
            .setPositiveButton("继续") { _, _ -> val p = et.text.toString(); if (p.length >= 6 || title.startsWith("导入")) then(p) else toast("口令至少 6 位") }
            .setNegativeButton("取消", null).show()
    }

    // ------------------------------------------------------------------ phrases
    private fun phrasesPage() {
        titleView.text = "常用语"
        val items = phrases.list().toMutableList()
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        items.forEachIndexed { i, s ->
            if (i > 0) box.addView(View(this).apply { setBackgroundColor(pal.divider) }, LinearLayout.LayoutParams(-1, 1))
            box.addView(SettingsUi.buttonRow(this, pal, s, "点击编辑或删除", onClick = {
                val et = EditText(this).apply { setText(s); setSelection(s.length) }
                AlertDialog.Builder(this).setTitle("编辑常用语").setView(et)
                    .setPositiveButton("保存") { _, _ -> items[i] = et.text.toString(); phrases.save(items); show("phrases", push = false) }
                    .setNeutralButton("删除") { _, _ -> items.removeAt(i); phrases.save(items); show("phrases", push = false) }
                    .setNegativeButton("取消", null).show()
            }))
        }
        if (items.isEmpty()) box.addView(TextView(this).apply { text = "还没有常用语"; setTextColor(pal.sub); setPadding(dp(16f), dp(16f), dp(16f), dp(16f)) })
        card(box)
        add(SettingsUi.spacer(this, 12f))
        card(SettingsUi.buttonRow(this, pal, "＋ 添加常用语", null, onClick = {
            val et = EditText(this).apply { hint = "例如：我在开会，稍后回电" }
            AlertDialog.Builder(this).setTitle("添加常用语").setView(et)
                .setPositiveButton("添加") { _, _ -> if (et.text.isNotBlank()) { items.add(et.text.toString().trim()); phrases.save(items); show("phrases", push = false) } }
                .setNegativeButton("取消", null).show()
        }))
        note("在键盘工具栏点「常用语」图标即可一键输入。")
    }

    // ------------------------------------------------------------------ privacy / about
    private fun privacyPage() {
        titleView.text = "隐私与安全"
        card(SettingsUi.buttonRow(this, pal, "清空智能模型的个人数据", "删除个人记忆、排序偏好与微调权重", danger = true) {
            bg {
                val ok = com.tinyime.sdk.TinyImeEngine.init(applicationContext) && com.tinyime.sdk.TinyImeEngine.resetUserProfile()
                runOnUiThread { toast(if (ok) "已清空" else "清空失败") }
            }
        })
        card(
            SettingsUi.infoRow(this, pal, "网络权限", "无"),
            SettingsUi.infoRow(this, pal, "个人词库", "ChaCha20-Poly1305 加密"),
            SettingsUi.infoRow(this, pal, "密钥保管", "Android Keystore"),
        )
        section("选项")
        card(
            SettingsUi.switchRow(this, pal, "密码框禁止截屏", "输入密码时为键盘窗口加上 FLAG_SECURE", prefs.secureFlag) { prefs.secureFlag = it },
            SettingsUi.switchRow(this, pal, "剪贴板历史", "仅保存在内存，键盘关闭即清空；敏感内容不记录", prefs.clipboardHistory) { prefs.clipboardHistory = it },
        )
        note("密码框、无痕模式下不记录任何输入，也不显示联想。词频时间戳只精确到「天」。")
    }

    private fun aboutPage() {
        titleView.text = "关于"
        card(
            SettingsUi.infoRow(this, pal, "版本", BuildConfig.VERSION_NAME),
            SettingsUi.infoRow(this, pal, "引擎", "Rust · FST 词网格解码"),
            SettingsUi.infoRow(this, pal, "许可证", "Apache-2.0"),
        )
        section("开源数据")
        note("中文词库数据：jieba (MIT)、mozillazg/pinyin-data (MIT)、phrase-pinyin-data (MIT)。\n英文词表：SCOWL（宽松许可证，详见 NOTICE）。\n栖语不含任何统计、广告或网络组件。")
    }

    // ------------------------------------------------------------------ results
    private fun nameOf(uri: Uri): String {
        contentResolver.query(uri, null, null, null, null)?.use { c ->
            val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (i >= 0 && c.moveToFirst()) return c.getString(i)
        }
        return "dict"
    }

    private fun copyToCache(uri: Uri, name: String): File {
        val f = File(cacheDir, "import_" + name.replace('/', '_'))
        contentResolver.openInputStream(uri)?.use { i -> f.outputStream().use { o -> i.copyTo(o) } }
        return f
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (resultCode != RESULT_OK || uri == null) return
        when (requestCode) {
            REQ_THEME -> bg {
                val r = contentResolver.openInputStream(uri)?.use { themes.importPack(it) }
                runOnUiThread {
                    if (r != null && r.isSuccess) { themes.select(r.getOrThrow()); toast("皮肤已导入"); show("themes", push = false) }
                    else toast("导入失败：${r?.exceptionOrNull()?.message ?: "无法读取文件"}")
                }
            }
            REQ_DICT -> bg {
                val name = nameOf(uri)
                val f = copyToCache(uri, name)
                val n = try { EngineHost.get(this)?.importDictionary(f.absolutePath, name.substringBeforeLast('.')) } finally { f.delete() }
                runOnUiThread { toast("已导入 ${n ?: 0u} 个词条"); show("data", push = false) }
            }
            REQ_BACKUP_OUT -> bg {
                val tmp = File(cacheDir, "backup.qiyubak")
                val n = EngineHost.get(this)?.exportBackup(tmp.absolutePath, pendingPassphrase ?: "")
                contentResolver.openOutputStream(uri)?.use { o -> tmp.inputStream().use { it.copyTo(o) } }
                tmp.delete(); pendingPassphrase = null
                runOnUiThread { toast("已导出 ${n ?: 0u} 个词") }
            }
            REQ_BACKUP_IN -> bg {
                val f = copyToCache(uri, "restore.qiyubak")
                val n = try { EngineHost.get(this)?.importBackup(f.absolutePath, pendingPassphrase ?: "") } finally { f.delete(); pendingPassphrase = null }
                runOnUiThread { toast("已恢复 ${n ?: 0u} 个词"); show("data", push = false) }
            }
        }
    }

    companion object {
        private const val REQ_THEME = 101
        private const val REQ_DICT = 102
        private const val REQ_BACKUP_OUT = 103
        private const val REQ_BACKUP_IN = 104
    }
}
