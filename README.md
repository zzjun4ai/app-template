# zzjun4ai Rust + GPUI Kit 桌面应用模板

基于 [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit)（`gpui-base` + `gpui-component` + [`gpui-fast`](https://github.com/longbridge/gpui-fast)）构建的标准化 Rust 桌面应用模板，遵循 `zzjun4ai` 统一开发规范：

- **统一 UI 构建**：`zzjun4ai-flat` 现代扁平化设计语言、5 区工作台骨架、Light/Dark 双主题热重载与 `cx.theme()` 语义 Token。
- **高性能低内存**：默认开启 `gpui-fast` 增量布局缓存、2 线程 `TokioBridge`、SQLite WAL + `4 MB` 页缓存上限、可选 `mimalloc`。
- **标准化数据目录**：全平台严格使用 **`zzjun4ai.template.desktop`**（支持环境变量覆盖与便携模式）。
- **统一 WebDAV 自动同步**：基于 Apache OpenDAL，支持防抖自动上传、SQLite `VACUUM INTO` 安全快照、原子临时文件提交与冲突备份，密码托管于 OS Keychain（`keyring`）。
- **GitHub 选择性更新**：支持 Stable/Beta 频道、ETag 条件轮询、`release-manifest.json` 模块勾选、下载镜像前缀、SHA-256 校验与 `self-replace` 原子自替换。
- **AI 友好结构**：预置 `AGENTS.md` / `CLAUDE.md`，严格分层（`core/` / `bridge/` / `infra/` / `ui/`），每个 `.rs` 文件 ≤ 400 行。

---

## 目录结构

```text
├── AGENTS.md / CLAUDE.md       # AI 助手强制规范
├── Cargo.toml                  # gpui-kit (gpui-fast) 与全部标准基础设施依赖
├── assets/themes/
│   └── zzjun4ai-theme.json     # zzjun4ai Flat Light & Dark 双主题
├── scripts/init-app.ps1        # 一键重命名模板标识、名称与仓库
├── .github/workflows/          # CI 门禁与三端 Release 自动打包
└── src/
    ├── main.rs                 # 启动：单实例锁、日志/崩溃钩子、TokioBridge、窗口
    ├── app.rs                  # 5 区工作台根视图与后台事件泵
    ├── core/                   # 纯 Rust 领域模型、元数据、错误、事件（零 GPU 依赖）
    ├── bridge/                 # 2 线程 Tokio 桥接与防抖自动同步后台 Worker
    ├── infra/                  # 跨应用可复用基建（paths / secrets / storage / webdav / updater / telemetry）
    └── ui/                     # gpui-kit 表现层（actions / theme / shell / views）
```

---

## 快速开始

### 1. 初始化为你的新应用（可选）

```powershell
.\scripts\init-app.ps1 -AppSlug notes -AppName "zzjun4ai Notes" -GitHubRepo zzjun4ai-notes-desktop
```

### 2. 开发运行与质量门禁

```powershell
cargo run
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
```

### 3. 构建发布版

```powershell
# 默认高性能发布包
cargo build --release

# 极致体积发布包
cargo build --profile release-small

# 可选：启用 Windows 低碎片分配器 mimalloc
cargo build --release --features mimalloc
```

---

## 内置页面演示

| 页面 | 功能说明 |
| :--- | :--- |
| **任务清单** | 完整演示 SQLite CRUD、搜索筛选、优先级标签、`AlertDialog` 删除确认，以及变更自动触发 WebDAV 防抖上传 |
| **WebDAV 同步** | 服务器配置、系统钥匙串密码输入、防抖/定时间隔、冲突策略、`测试连接` 与 `立即同步` |
| **应用更新** | GitHub Release 自动检查、Stable/Beta 频道、镜像加速前缀、可选模块勾选、进度条、跳过版本与自替换 |
| **外观与存储** | 亮/暗主题切换、界面缩放（13/14/16px）、标准化 `zzjun4ai.<app>.desktop` 目录查看与缓存清理 |
