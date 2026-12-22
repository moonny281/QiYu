<p align="center"><img src="branding/qiyu-icon-512.png" width="120" alt="栖语"></p>

<h1 align="center">栖语输入法 · Qiyu IME</h1>
<p align="center">本地 · 加密 · 零联网 的 Android 中文输入法　|　Rust 引擎 + 极薄 Kotlin 外壳</p>

## 特性

**输入引擎（Rust）**
- 词网格 + Viterbi 整句解码：`woxiangchifan` → 我想吃饭；`xi'an` / `xian` 歧义由词库裁决
- 全拼 / 小鹤双拼 / 自然码；简拼（`zg` → 中国）；输入一半的音节也能联想（`zhon` → 中国）
- 模糊音 8 组（z/zh · c/ch · s/sh · n/l · f/h · in/ing · en/eng · an/ang）
- 逐步选词保留余下拼音；多次选词后自动**造词**；联想（下一词预测）
- 候选长按：置顶 / 不再显示；用户词与静态词库统一排序
- 中英混输：英文词库补全 + 拼写纠错（可选自动纠错）、保留大小写
- 个人数据用 ChaCha20-Poly1305 加密存储，密钥由 Android Keystore 保管；时间戳只到「天」
- 用户词库导入（txt / tsv / Rime yaml / 搜狗 scel）、加密备份与恢复（`.qiyubak`）

**键盘（Kotlin）**
- 单画布渲染，多指触控不丢键；按键气泡、长按出数字/符号、退格连删、空格滑动移光标
- 工具栏：剪贴板历史（仅内存）· 表情（分类/最近）· 常用语 · 无痕 · 设置
- 展开全部候选面板；单手模式；数字行；横屏自适应
- 按输入框类型自动切换：数字/电话键盘、邮箱/网址键、密码框（不记录、可禁截屏）
- 回车键随场景变为「搜索 / 发送 / 前往 / 下一项 / 完成」；自动句首大写；双击空格句号
- 自动填充内联建议（密码管理器）直接显示在候选栏
- **12 套皮肤**（朱砂、青瓷、樱、海盐、琥珀夜、墨竹、极简、OLED、磨砂×2、动态取色、高对比），支持导入 `.imetheme` 自定义皮肤包
- 设置中心：皮肤图库、键盘实时预览、输入/模糊音、词库管理、用户词管理、备份、隐私

## 构建

**最简单：GitHub Actions** — 推送后在 *Actions → Build Qiyu IME APK* 手动运行，产物在 Release。

**本地 / Android Studio**
```bash
# 1. 一次性准备
rustup target add aarch64-linux-android
cargo install cargo-ndk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/28.2.13676358
# 2. 生成基础词库与 Kotlin 绑定（仓库版；Android Studio 独立包已内置）
cd rust
python3 tools/build_base_dict.py data/base_dict.tsv
cargo run --release -p dict-compiler -- data/base_dict.tsv ../android/app/src/main/assets/dicts/base.imedict
cargo build --release -p ime-ffi
cargo run --release -p uniffi-bindgen -- generate --library target/release/libime_ffi.so --language kotlin --out-dir ../android/app/build/generated/uniffi
./build_native.sh            # 生成 jniLibs/arm64-v8a/libime_ffi.so
# 3. 用 Android Studio 打开 android/ 目录，Run ▶
```

测试：`cd rust && cargo test --workspace`。用真实词库评估解码质量：
`QIYU_TEST_DICT=/path/to/dicts cargo test -p ime-core real_dict -- --ignored --nocapture`

## 目录
| 路径 | 说明 |
|---|---|
| `rust/crates/ime-core` | 词网格解码、双拼、模糊音、引擎状态机、Actor |
| `rust/crates/ime-dict` | `.imedict` 格式（FST）、导入器、词库编译 |
| `rust/crates/ime-lm` | 用户习惯模型（学习/衰减/屏蔽/置顶）、英文词库 |
| `rust/crates/ime-store` / `ime-crypto` | 加密存储 / 密钥与备份 |
| `rust/crates/ime-ffi` | UniFFI 接口 |
| `android/app` | Kotlin 外壳：服务、键盘视图、主题、设置 |
| `docs/` | `THEME_SPEC.md` 皮肤规范 · `ENGINE.md` 引擎说明 |
| `tools/` | `gen_brand_assets.py` 图标/皮肤生成 · `pack_theme.py` 皮肤打包 |

## 隐私
清单中**不声明任何网络权限**（CI 会校验）。无统计、无广告、无云词库。详见应用内「隐私与安全」。

## 许可
Apache-2.0。内置数据许可见 [NOTICE](NOTICE)。
