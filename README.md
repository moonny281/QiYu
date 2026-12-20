# 栖语输入法（Qiyu IME）

**包名**：`com.qiyu.moonny`  
**核心架构**：Rust 单线程 Actor 引擎 + Kotlin 极薄 `InputMethodService` Shell  
**隐私承诺**：零网络权限（无 `INTERNET`）、本地 `redb` + `ChaCha20-Poly1305` 强加密、Android Keystore（StrongBox/TEE）密钥托管、密码框全隔离无痕模式。

## 目录结构

- `docs/ARCHITECTURE.md`：修订后的完整技术架构文档（v2.0）
- `docs/CODE_PLAN.md`：分阶段开发规划、打分规格、许可合规与测试矩阵（v2.0）
- `rust/`：Rust Workspace（`ime-crypto`、`ime-store`、`ime-dict`、`ime-lm`、`ime-core`、`ime-ffi`、`tools/dict-compiler`、`tools/uniffi-bindgen`）
- `android/`：Android 工程（`com.qiyu.moonny`，内置 6 套官方皮肤与自由尺寸调节）
- `.github/workflows/build-apk.yml`：手动触发（`workflow_dispatch`）的 CI/CD 构建与 Release 发布流

## GitHub 构建 APK 指南

1. 将本仓库推送到 GitHub（若通过网页手动上传，建议**先上传 `.github/workflows/build-apk.yml` 与 `VERSION`**，再上传其余源码；工作流仅配置了 `workflow_dispatch`，上传过程不会触发多余构建）。
2. 如需正式签名发布，在仓库 `Settings -> Secrets and variables -> Actions` 中配置（可选，未配置时自动构建 Debug APK 与未签名/测试签名 Release APK）：
   - `KEYSTORE_BASE64`
   - `KEYSTORE_PASSWORD`
   - `KEY_ALIAS`
   - `KEY_PASSWORD`
3. 进入 GitHub 仓库 **Actions -> Build Qiyu IME APK -> Run workflow** 手动触发。
4. 构建完成后，可在 Workflow Artifacts 或 GitHub Releases 下载 APK 及 `SHA256SUMS.txt`（`versionName` 自动读取根 `VERSION`，`versionCode` 自动按 `GITHUB_RUN_NUMBER` 单调递增）。
