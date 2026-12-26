package com.tinyime.sdk

import android.content.Context
import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.json.JSONArray
import java.io.File

data class Candidate(
    val text: String,
    val consumeSyls: Int,
    val consumeChars: Int,
    val source: String,
    val score: Float
)

data class PredictionResult(
    val candidates: List<Candidate>,
    val rawJson: String
)

internal object TinyImeNative {
    init {
        System.loadLibrary("tinyime_core")
    }

    external fun nativeInit(
        modelPath: String,
        vocabPath: String,
        dictPath: String,
        replayPath: String,
        userProfileDir: String
    ): Boolean

    external fun nativePredict(
        context: String,
        pinyinRaw: String,
        scene: Int
    ): String

    external fun nativeCommit(
        context: String,
        pinyinRaw: String,
        chosenIndex: Int,
        candidatesJson: String,
        isSensitiveField: Boolean
    )

    external fun nativeLearnPhrase(pinyinRaw: String, word: String)

    external fun nativeDemoteWord(word: String)

    external fun nativeRunIdleLoraFinetune(epochs: Int, lr: Float): String

    external fun nativeResetUserProfile(): Boolean
}

/**
 * TinyIME 端侧统一封装（只读模型资产与用户私有侧载物理分离）
 */
object TinyImeEngine {
    const val SCENE_GENERAL = 0
    const val SCENE_CHAT = 1
    const val SCENE_WORK = 2

    @Volatile
    private var initialized = false

    val ready: Boolean get() = initialized

    fun learnPhrase(pinyinRaw: String, word: String) {
        if (initialized) TinyImeNative.nativeLearnPhrase(pinyinRaw, word)
    }

    /**
     * 在 InputMethodService.onCreate() 中异步调用一次即可。
     * 自动把 APK assets/tinyime/ 下的只读模型和词库解压到 filesDir/tinyime_assets/，
     * 并把用户侧载记忆与 LoRA 权重隔离存放在 filesDir/user_profile/。
     */
    @Synchronized
    fun init(context: Context): Boolean {
        if (initialized) return true
        val appCtx = context.applicationContext
        // 解锁前凭据加密存储不可用（输入法是 directBootAware）
        if (appCtx.getSystemService(android.os.UserManager::class.java)?.isUserUnlocked != true) return false
        val assetOutDir = File(appCtx.filesDir, "tinyime_assets").apply { mkdirs() }
        // APK 更新后重新解压只读资产
        val stamp = File(assetOutDir, "stamp")
        val apkTime = File(appCtx.applicationInfo.sourceDir).lastModified().toString()
        if (!stamp.exists() || stamp.readText() != apkTime) {
            assetOutDir.listFiles()?.forEach { it.delete() }
            stamp.writeText(apkTime)
        }
        val userProfileDir = File(appCtx.filesDir, "user_profile").apply { mkdirs() }

        val modelFile = copyAssetIfNeeded(appCtx, "tinyime/tinyime_int8.bin", File(assetOutDir, "tinyime_int8.bin"))
        val vocabFile = copyAssetIfNeeded(appCtx, "tinyime/vocab.json", File(assetOutDir, "vocab.json"))
        val dictFile = copyAssetIfNeeded(appCtx, "tinyime/cn_phrase_dict.bin", File(assetOutDir, "cn_phrase_dict.bin"))
        val replayFile = copyAssetIfNeeded(appCtx, "tinyime/replay_corpus.txt", File(assetOutDir, "replay_corpus.txt"))

        val ok = TinyImeNative.nativeInit(
            modelPath = modelFile.absolutePath,
            vocabPath = vocabFile.absolutePath,
            dictPath = if (dictFile.exists()) dictFile.absolutePath else "",
            replayPath = if (replayFile.exists()) replayFile.absolutePath else "",
            userProfileDir = userProfileDir.absolutePath
        )
        initialized = ok
        return ok
    }

    fun predict(contextText: String, pinyinRaw: String, scene: Int = SCENE_GENERAL): PredictionResult {
        if (!initialized || pinyinRaw.isBlank()) {
            return PredictionResult(emptyList(), "[]")
        }
        val raw = TinyImeNative.nativePredict(contextText, pinyinRaw, scene)
        val arr = JSONArray(raw)
        val list = ArrayList<Candidate>(arr.length())
        for (i in 0 until arr.length()) {
            val o = arr.getJSONObject(i)
            list.add(
                Candidate(
                    text = o.optString("text", ""),
                    consumeSyls = o.optInt("consumeSyls", 0),
                    consumeChars = o.optInt("consumeChars", 0),
                    source = o.optString("source", ""),
                    score = o.optDouble("score", 0.0).toFloat()
                )
            )
        }
        return PredictionResult(list, raw)
    }

    /**
     * 用户点选第 chosenIndex 个候选词时调用：
     * - 自动更新 L1 实时记忆（新词/二元搭配/时间衰减）
     * - 自动触发 L2 在线重排（Pairwise SGD 纠偏）
     * - 密码框 / 验证码框自动静默停录
     */
    fun onCandidateCommitted(
        contextText: String,
        pinyinRaw: String,
        chosenIndex: Int,
        lastPrediction: PredictionResult,
        editorInfo: EditorInfo? = null
    ) {
        if (!initialized) return
        val sensitive = isSensitiveInput(editorInfo)
        TinyImeNative.nativeCommit(
            context = contextText,
            pinyinRaw = pinyinRaw,
            chosenIndex = chosenIndex,
            candidatesJson = lastPrediction.rawJson,
            isSensitiveField = sensitive
        )
    }

    /** 长按候选词删词 / 永久降权 */
    fun demoteOrBanWord(word: String) {
        if (!initialized || word.isBlank()) return
        TinyImeNative.nativeDemoteWord(word)
    }

    /** 充电空闲时调用：执行 L3 端侧 LoRA 轻量微调（自动混入通用回放句防遗忘） */
    fun runIdleLoraFinetune(epochs: Int = 2, lr: Float = 0.0004f): String {
        if (!initialized) return """{"ok":false}"""
        return TinyImeNative.nativeRunIdleLoraFinetune(epochs, lr)
    }

    /** 一键清空用户所有侧载数据（L1/L2/L3），恢复出厂状态 */
    fun resetUserProfile(): Boolean {
        if (!initialized) return false
        return TinyImeNative.nativeResetUserProfile()
    }

    /** 自动识别密码框、数字密码、邮箱与验证码框，保护隐私且防脏数据 */
    fun isSensitiveInput(info: EditorInfo?): Boolean {
        if (info == null) return false
        val inputType = info.inputType
        val cls = inputType and InputType.TYPE_MASK_CLASS
        val variation = inputType and InputType.TYPE_MASK_VARIATION
        if (cls == InputType.TYPE_CLASS_NUMBER || cls == InputType.TYPE_CLASS_PHONE) return true
        if (cls == InputType.TYPE_CLASS_TEXT) {
            return variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS ||
                variation == InputType.TYPE_TEXT_VARIATION_URI
        }
        return false
    }

    private fun copyAssetIfNeeded(context: Context, assetPath: String, target: File): File {
        if (target.exists() && target.length() > 0) return target
        runCatching {
            context.assets.open(assetPath).use { input ->
                val tmp = File(target.path + ".tmp")
                tmp.outputStream().use { output -> input.copyTo(output) }
                tmp.renameTo(target)
            }
        }
        return target
    }
}
