# AGENTS.md — zzjun4ai Rust + GPUI Kit 项目强制开发规范

> 本模板基于 `gpui-kit`（聚合 `gpui-base` + `gpui-component` + `gpui-fast` 增量布局引擎）。所有 AI 编程助手在修改代码前必须遵守以下规则。

## 1. 核心技术栈（禁止擅自更换）
- **UI 框架**：`gpui-kit = { version = "1", features = ["gpui-fast"] }`（唯一 UI 依赖入口）。
- **异步运行时**：`src/bridge/tokio_bridge.rs` 托管的精简 2 线程 `tokio::runtime::Runtime`。
- **数据存储**：`directories::BaseDirs` + 字面目录名 **`zzjun4ai.<app>.desktop`**；SQLite 使用 `rusqlite`（`bundled`）。
- **WebDAV 同步**：Apache OpenDAL（`opendal` + `services-webdav`）+ `keyring` 系统钥匙串托管密码。
- **选择性更新**：`reqwest`（`rustls-tls`）+ `semver` + `sha2` + `self-replace`。
- **错误处理**：`thiserror`（`core/` 与 `infra/`）+ `tracing`（日志）。

## 2. GPUI Kit v1 硬性规则（防幻觉）
1. **使用现代 API**：`Entity<T>`、`WeakEntity<T>`、`Context<T>`、`Window`、`App`、`gpui_kit::init(cx)`、`gpui_kit::open_window(...)`（已自动挂载 `Root`，不要手动再包一层 `Root::new`）。
   - **禁止**生成旧版 Zed GPUI v0.1 API：`View<T>`、`Model<T>`、`ViewContext<T>`、`cx.new_view`。
2. **显式导入扩展 Trait**：`ActiveTheme as _`、`ButtonVariants as _`、`Sizable as _`、`Disableable as _`、`Selectable as _`、`WindowExt as _`。
3. **`render()` 必须是纯函数**：严禁在 `render()` 内调用 `cx.new(...)`、磁盘 I/O 或网络请求。
4. **订阅必须保存**：`cx.subscribe_in` / `cx.subscribe` 返回的 `Subscription` 必须存放在视图的 `_subscriptions: Vec<Subscription>` 中。
5. **Tokio 桥接**：调用 `reqwest` / `opendal` / `tokio::fs` 必须通过 `bridge::tokio_bridge::spawn_tokio(...)`。
6. **弱引用回写**：跨 `.await` 前必须 `let this = cx.entity().downgrade();`，完成后用 `this.update(cx, ...)` 并仅在状态实质变化时 `cx.notify()`。
7. **`gpui-fast` 缓存友好**：重复元素使用稳定业务 ID（如 `("task-row", task.id)`）作为 `ElementId`，**严禁**使用循环索引。
8. **布局陷阱**：`h_flex()` 默认在交叉轴居中；包含全高列（侧栏 + 主内容区）的 `h_flex()` 必须加 `.items_stretch()`，弹性子容器加 `.min_w_0().min_h_0()`。

## 3. UI 设计规范（`zzjun4ai-flat` 现代扁平化）
1. **零硬编码颜色**：`src/ui/` 中严禁出现 hex/`rgb(...)`/`hsla(...)` 字面量，一律从 `cx.theme()` 读取语义 Token。
2. **全局主题修改**：始终使用 `Theme::update(cx, |theme| ...)` 或 `Theme::change(mode, None, cx)`，不要直接调用 `Theme::global_mut(cx)`。
3. **按钮层级**：同一可见操作区最多 **1 个 `primary()`** 按钮；应用内命令统一用 `Button`（不用 `Link`）；纯图标按钮必须带 Tooltip。
4. **Overlay 交互**：破坏性确认使用 `window.open_alert_dialog(...)`，对象与动作写明确（如「删除任务 "..."？」+「删除」按钮）。

## 4. 分层边界与文件体积
- `src/ui/`：只做渲染与动作派发，禁止直接调用 `rusqlite` / `reqwest` / `opendal` / `std::fs::write`。
- `src/core/`：纯 Rust 领域模型与错误类型，禁止依赖 `gpui-kit`。
- `src/bridge/`：Tokio 桥接与防抖后台同步调度。
- `src/infra/`：`paths.rs`、`single_instance.rs`、`telemetry.rs`、`secrets.rs`、`storage.rs`、`webdav.rs`、`updater.rs`。
- **单文件上限**：每个 `.rs` 文件 **≤ 400 行**。

## 5. 数据目录与安全红线
1. **禁止**使用 `directories::ProjectDirs::from(...)`；必须使用 `infra::paths::AppPaths::resolve(meta::APP_SLUG)`。
2. 配置写入必须使用 `write_atomic`（同目录临时文件 + `sync_all` + `rename`）。
3. SQLite 必须启用 `WAL`、`synchronous = NORMAL`、`cache_size = -4000`（4 MB 上限）；WebDAV 上传前必须使用 `VACUUM INTO` 生成快照。
4. WebDAV 密码与 GitHub Token 严禁明文落盘，统一使用 `keyring`。
5. 严禁同步 `cache/`、`logs/`、`updates/`、`state/window.json`、`state/app.lock`。
6. 更新下载必须校验 `SHA-256` 并通过 `self_replace::self_replace` 原子替换。

## 6. 每次修改后的强制验证
```powershell
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
```
