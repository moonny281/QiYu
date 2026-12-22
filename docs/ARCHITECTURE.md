> **注意**：v0.3 起解码器、存储与界面层已重写，实现细节以 `docs/ENGINE.md` 与源码为准；本文保留为早期设计背景。

# 栖语输入法（com.qiyu.moonny）技术架构文档 v2.0

## 1. 产品定位与核心原则

- **应用名称**：栖语（Qiyu IME）
- **应用包名**：`com.qiyu.moonny`
- **核心技术栈**：Rust 单线程 Actor 解码引擎 + Kotlin 极薄 `InputMethodService` Shell
- **设计红线**：
  1. **零网络权限**：`AndroidManifest.xml` 严格禁止 `INTERNET`、`ACCESS_NETWORK_STATE`、`ACCESS_WIFI_STATE`，CI 流水线自动拦截违规提交。
  2. **本地强加密**：由 Rust 侧生成 32-byte DEK，Kotlin 仅负责 Android Keystore（StrongBox/TEE）包装与解包；习惯数据采用纯 Rust `redb` + `ChaCha20-Poly1305` 加密持久化，避免 SQLCipher/OpenSSL 交叉编译复杂性。
  3. **不阻塞、不崩溃**：Rust 引擎运行在独立单线程 Actor；所有 FFI 入口用 `catch_unwind` 兜底，发生 panic 时自动降级为“直通键盘”，并由 Kotlin 看门狗重建引擎。

## 2. 统一分层架构与目录结构

```text
qiyu-ime/
├── VERSION                           # 单一版本号来源，供 Gradle 与 CI 读取
├── .github/workflows/build-apk.yml   # 仅 workflow_dispatch 手动触发构建与发布
├── docs/
│   ├── ARCHITECTURE.md               # 本架构文档
│   └── CODE_PLAN.md                  # 修订后的代码规划与路线图
├── rust/                             # 统一 Rust Workspace
│   ├── Cargo.toml
│   ├── deny.toml                     # cargo-deny 许可证与安全审计配置
│   ├── .cargo/config.toml
│   ├── crates/
│   │   ├── ime-crypto/               # 纯加密原语：DEK 生成、Zeroizing、ChaCha20-Poly1305、Argon2id
│   │   ├── ime-store/                # 业务持久化：redb 加密封装、用户词/Bigram/固顶词、天级时间戳
│   │   ├── ime-dict/                 # 双 FST 词库（全拼 FST + 简拼 FST）、mmap + madvise、多格式导入
│   │   ├── ime-lm/                   # 静态 N-gram、EWMA 用户习惯、英文拼写纠错、词网格融合打分
│   │   ├── ime-core/                 # 音节表、双拼、模糊音展开、增量 DAG、单线程 Actor 状态机
│   │   └── ime-ffi/                  # UniFFI 0.29 导出层（无 cli feature）+ catch_unwind 防护
│   └── tools/
│       ├── dict-compiler/            # PC 端离线词库与 N-gram 编译器
│       └── uniffi-bindgen/           # 独立 Host 端 Kotlin 绑定生成器
└── android/                          # Android 工程 (com.qiyu.moonny)
```

## 3. 性能指标与触摸渲染管线

### 3.1 拆分延迟与内存指标

| 指标 | 目标值 | 说明 |
| :--- | :--- | :--- |
| 触摸反馈延迟（纯 Kotlin，不经 Rust） | `< 4 ms` | `ACTION_DOWN` 立即触发震动反馈与按键放大气泡，零 FFI 等待 |
| 候选刷新延迟（跨 FFI + Rust Actor + 渲染） | `< 12 ms`（1 帧内） | `ACTION_UP`（确认非滑动）或连击结算时投递至 Actor 通道，候选允许晚一帧平滑刷新 |
| 内存占用（PSS / 匿名内存） | 匿名内存 `< 25 MB`，总 PSS `< 45 MB` | `mmap` 词库计入共享文件映射而非匿名堆；加载后调用 `madvise(MADV_WILLNEED)` 预热热页避免首查抖动 |

### 3.2 触摸时机与局部渲染

- **严格区分 DOWN 与 UP**：
  - `ACTION_DOWN`：仅做触觉反馈（震动）+ 弹出按键气泡 + 记录触点起始坐标；不向 Rust 发送按键。
  - `ACTION_MOVE`：判定是否为空格移光标、退格左滑删词、按键上滑输符号；一旦进入滑动手势状态则取消本次按键提交。
  - `ACTION_UP`（或快速多指连击中第二指按下时对第一指提前结算）：确认非滑动后才向 Rust Actor 投递按键事件。
- **局部 `invalidate(dirtyRect)`**：静态按键底图缓存到离屏 `Bitmap`，按键按下/抬起时仅重绘受影响的 `dirtyRect`，禁止整盘全量重绘。
- **独立预编辑区（Preedit Strip）**：拼音组合串显示在候选栏顶部独立预编辑区，不向目标应用写入 `ComposingText`，彻底规避微信、浏览器 WebView 等对 Composing Span 的兼容性问题。

## 4. 词库存储、双 FST 键空间与语言模型打分规格

### 4.1 `assets` 与 `mmap` 落盘策略

Android 压缩后的 `assets` 无法直接 `mmap`。本项目采取以下标准流程：
1. `android/app/build.gradle.kts` 中配置 `androidResources { noCompress += listOf("imedict", "imelm") }`。
2. 首次启动（或版本号变化）时，由 `AssetExtractor` 将只读基础词库复制到 `deviceProtectedStorageContext.filesDir/dicts/`（确保 Direct Boot 锁屏前即可访问），再由 Rust `memmap2` 映射并执行 `madvise(MADV_WILLNEED)` 预热索引热页。

### 4.2 双 FST 键空间与模糊音策略

- **双 FST 拆分**：全拼键空间（`full_pinyin.fst`，如 `zhong'guo`）与声母简拼键空间（`abbr_pinyin.fst`，如 `zg`）物理拆分为两个独立 FST，消除简拼与全拼前缀冲突。
- **模糊音处理**：采用**音节切分层规则展开**（`ime-core/src/fuzzy.rs`），在构建 DAG 音节边时对命中 `z↔zh`、`c↔ch`、`s↔sh`、`n↔l`、`f↔h`、`in↔ing`、`en↔eng`、`an↔ang` 的单音节附加等价音节边并施加惩罚分，避免编写和维护高复杂度的自定义 FST 替换 Automaton。

### 4.3 语言模型与词网格融合打分规格

词网格（Word Lattice）中，每个候选路径 $W = (w_1, w_2, \dots, w_n)$ 的总对数得分统一在对数概率空间计算：

$$S(W) = \sum_{i=1}^{n} \Big[ \lambda_{	ext{uni}} \log P_{	ext{uni}}(w_i) + \lambda_{	ext{bi}} \log P_{	ext{bi}}(w_i \mid w_{i-1}) + \lambda_{	ext{user}} \cdot U_{	ext{ewma}}(w_i, w_{i-1}) - 	ext{Penalty}_{	ext{fuzzy/typo}}(w_i) \Big]$$

- **静态 Unigram**：来自词库词频归一化后的 $\log P_{	ext{uni}}(w_i)$（存储在 `.imedict` 的 `i16` 量化分值中）。
- **静态 Bigram**：来自离线开源语料（如 Wikipedia 中文语料 / CC-100 清洗统计）裁剪量化后的转移概率（`.imelm`），未命中时回退至 $lpha(w_{i-1}) \cdot P_{	ext{uni}}(w_i)$。
- **动态用户习惯分 $U_{	ext{ewma}}$**：
  - 时间戳粗化到**自然日（`day_epoch = unix_secs / 86400`）**，保护用户行为时间线隐私。
  - 按天衰减：$C_{	ext{new}} = C_{	ext{old}} \cdot 2^{-\Delta 	ext{days} / 21} + 1.0$。
  - **自动提权上限**：$\min(\log(1 + C_{	ext{new}}), 	ext{MAX\_AUTO\_BOOST})$，避免误选词永久霸榜；同时支持候选栏**长按删除/取消置顶**。

## 5. 加密、隐私隔离与密钥流转

1. **纯 Rust 加密与存储分离**：
   - `ime-crypto`：生成 32-byte 随机 DEK、提供 `MasterKey(Zeroizing<[u8; 32]>)`、`ChaCha20-Poly1305` 记录级/页级加密、Argon2id 口令备份加解密。
   - `ime-store`：基于纯 Rust 嵌入式 KV 引擎 `redb`，所有 Value（用户词、Bigram、固顶状态）在写入前经 `ime-crypto` 做 `ChaCha20-Poly1305` 加密（带表名 + Key 作为 AAD 防止密文替换攻击）。
2. **DEK 生命周期**：首次初始化由 Rust 生成 DEK 并交由 Kotlin `KeystoreVault` 通过 Android Keystore（优先 StrongBox）加密为 `vault.key`；日常启动由 Kotlin 解包后传入 Rust `Zeroizing<[u8; 32]>` 并立即在 Kotlin 侧覆写临时数组。
3. **密码框全面隔离**：检测到密码框或 `IME_FLAG_NO_PERSONALIZED_LEARNING` 时，同步禁用候选栏、联想预测、习惯学习与剪贴板历史，并支持在设置中开启 `WindowManager.LayoutParams.FLAG_SECURE` 防截屏/录屏。

## 6. 日用必备能力与许可证合规

### 6.1 日用核心交互

- **中英混输与英文纠错**：支持中/英一键切换、Shift 单次大写与双击 Caps Lock 锁定、英文前缀补全与 Damerau-Levenshtein 距离为 1 的基础拼写纠错。
- **标点/符号/Emoji 面板与长按连删**：内置中英文标点与符号分页、Emoji 选择面板、退格键长按 `400ms` 后每 `55ms` 自动连删、**撤销上屏**（刚上屏后立即按退格可恢复上次候选或撤回整词）。
- **系统集成**：完整处理 `onUpdateSelection`（光标被外部移动时重置组合状态）、Android 11+ Autofill 内联建议（`onCreateInlineSuggestionsRequest` / `onInlineSuggestionsResponse`）、TalkBack 无障碍播报与语义描述。

### 6.2 词库与开源许可证合规

- **内置基础词库**：本项目采用 Apache-2.0 协议分发 APK。由于 `iDvel/rime-ice`（雾凇拼音）采用 **GPL-3.0** 协议，直接将其打包进 APK 会触发强传染性要求整个 APK 按 GPL-3.0 开源分发。因此：
  - 随 APK 预置的基础词库须选用 **Apache-2.0 / MIT / CC-BY-4.0 / Public Domain** 许可的开源字词表（如 Unihan + CC-CEDICT / 自建清洗语料）。
  - **雾凇拼音（`.dict.yaml`）与搜狗细胞词库（`.scel`）**：绝不随 APK 预置，仅在客户端提供通用格式解析器，由用户根据个人授权自行下载并通过 SAF 手动导入本地使用。
- **自动化合规检查**：CI 阶段运行 `cargo-deny` 与 `cargo-audit` 审计 Rust 依赖许可证与已知漏洞。

## 7. 工具链版本核对与测试矩阵

- **UniFFI 0.29**：运行时库 `ime-ffi` 仅引入 `uniffi = "0.29"`（绝不带 `features = ["cli"]`）；绑定生成逻辑独立在 `rust/tools/uniffi-bindgen`（Host 二进制）。
- **NDK r28+ 与 16 KB 页对齐**：Android NDK r28+ 与 AGP 8.5.1+ 默认按 16 KB 页对齐编译和打包，无需额外手动传链接器参数（仅当降级至 NDK r27 及以下时才需 `-Wl,-z,max-page-size=16384`）。
- **测试矩阵**：覆盖标准直板机、**折叠屏（展开/折叠态布局动态切换）**，以及 MIUI / ColorOS / OriginOS 等国产 ROM 的后台杀进程与 IME 重启恢复测试。
