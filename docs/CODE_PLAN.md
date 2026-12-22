> **注意**：v0.3 起解码器、存储与界面层已重写，实现细节以 `docs/ENGINE.md` 与源码为准；本文保留为早期设计背景。

# 栖语输入法（com.qiyu.moonny）代码规划与动工指南 v2.0

## 1. 调整后的里程碑路线图

为避免“早期功能堆砌但日常不可用”，将**可日用最小集**前移至 M1 末尾：

| 阶段 | 核心交付 | 验收标准 |
| :--- | :--- | :--- |
| **M1：可日用最小集（MVP）** | Rust Workspace + `uniffi-bindgen` + Gradle 构建闭环；单线程 Actor + `catch_unwind` 直通降级；26 键 Canvas 局部刷新 + 独立 Preedit 候选栏；基础中英切换、Shift/CapsLock、标点符号面板、退格长按连删、`onUpdateSelection` 重置 | 真机可替代系统输入法完成日常中英文与标点聊天，崩溃不杀进程 |
| **M2：双 FST 词库与高速联想** | `tools/dict-compiler` 编译全拼/简拼双 FST；`noCompress` + 首次启动解压至 `deviceProtectedStorage` + `madvise(WILLNEED)`；静态量化 Bigram 上屏联想；SAF 导入 `.dict.yaml` / `.scel` / `.txt` | 匿名内存 `< 25 MB`，候选刷新 `< 12 ms`，热导入词库不卡顿 |
| **M3：习惯记忆与纯 Rust 加密闭环** | `ime-crypto` 生成 DEK + Kotlin `KeystoreVault` 封装；`ime-store`（`redb` + `ChaCha20-Poly1305`）天级时间戳存储；带上限 EWMA 提权 + 长按删词；密码框全隔离 + 可选 `FLAG_SECURE` + Argon2id 加密备份 | 零网络权限 CI 红线通过；密文不可读；密码框零写入 |
| **M4：换肤引擎、自由尺寸与系统生态** | 内置 6 套视觉主题（支持 `#RRGGBBAA` 与 Material You 动态色）+ 本地手动导入 `.imetheme`；竖/横屏独立拖拽调尺寸、单手/悬浮/分体与折叠屏适配；Autofill 内联建议、Emoji 面板、TalkBack 无障碍与撤销上屏 | 6 套皮肤无缝热切；折叠屏与国产 ROM 后台重启稳定恢复 |

## 2. 关键模块代码落地清单

- **`rust/crates/ime-crypto`**：纯加密原语（`generate_dek`、`MasterKey`、`encrypt_record`、`decrypt_record`、`seal_backup`、`open_backup`）。
- **`rust/crates/ime-store`**：基于 `redb` 的加密 KV 持久化（用户词表、Bigram 计数表、黑名单/删除词表），所有时间戳统一为 `day_epoch = unix_secs / 86400`。
- **`rust/crates/ime-dict`**：`MappedDict`（`full_pinyin.fst` + `abbr_pinyin.fst` + `madvise` 预热）、`DictStack`、以及 `.scel` / `.dict.yaml` / `.txt` 解析器。
- **`rust/crates/ime-lm`**：静态 N-gram、EWMA 衰减打分器（带 `MAX_AUTO_BOOST` 上限）、英文基础词典与 Damerau-Levenshtein 距离 1 拼写纠错。
- **`rust/crates/ime-core`**：PHF 音节表、双拼映射、音节级模糊音展开、增量 DAG-Viterbi 解码、单线程 Actor（`std::sync::mpsc`）。
- **`rust/crates/ime-ffi`**：UniFFI 0.29 导出对象 + `std::panic::catch_unwind` 防护。
- **`android/app/src/main/kotlin/com/qiyu/moonny/`**：完整 Kotlin Shell（`QiyuImeService`、`EditorBridge`、`TouchDispatcher`、`KeyboardCanvasView`、`CandidateBarView`、`ResizeOverlayView`、`ThemeManager`、`LayoutCalculator`、`KeystoreVault`、`AssetExtractor`、`SettingsActivity`）。
