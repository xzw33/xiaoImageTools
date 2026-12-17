# AGENTS.md

本文件面向 AI 助手与开发者，说明 xiaoImageTools 的架构边界、开发约定与强制编码规则。开始改动前请先阅读本文件与 `README.md`。

## 1. 项目概览

Windows 桌面工具：角色拼图（角色库、名单生成、可调布局的拼接结果及结果上的背景/水印/输出编辑）、原生选区截图、应用内自动更新。

- 桌面壳：Tauri 2
- 后端：Rust（workspace：`crates/core` 平台无关核心 + `src-tauri` 薄适配层）
- 前端：Vue 3 Composition API + TypeScript（strict）+ Vite + Pinia
- UI：自研 CSS 设计系统（`src/assets/*.css`，CSS 变量实现深/浅主题），不使用 UI 组件库
- 测试：Rust 单测 + Vitest

核心架构原则：**Rust 持有全部像素数据与系统能力；前端只持有配置意图、文件路径和 asset URL。大图永不经过 IPC 传输。**

## 2. 强制编码规则（最高优先级）

编写任何函数、接口、模块时必须遵守：

1. 不自行增加参数校验、防御性判断；
2. 不捕获未要求捕获的异常，异常向上抛出；
3. 不存在静默 fallback、默认返回；
4. 数据不存在、格式错误时直接触发原生报错；
5. 不做额外兼容处理，契约之外的情况一律不保证正常运行。

```
需求写多少，代码就写多少，不额外 “帮我变健壮”。
```

适用范围：新增或修改的每一行代码。不要以“更健壮”“用户体验更好”“防止崩溃”为理由添加需求之外的分支。

## 3. 常用命令

```bash
npm install              # 安装前端依赖
npm run tauri dev        # 启动桌面应用（需 Rust 工具链）
npm run test             # Vitest 前端单测
npm run build            # vue-tsc 类型检查 + Vite 构建
cargo test --workspace   # Rust 核心与 Tauri 适配层单测
```

Windows 上若找不到 Rust 工具链，先把 `%USERPROFILE%\.cargo\bin` 加入 `PATH`。

提交前至少运行：`cargo test --workspace`、`npm run test`、`npm run build`。新增核心逻辑需补充对应单测（Rust 放模块内 `#[cfg(test)]`，前端放 `__tests__/*.spec.ts`）。

## 4. 分层与职责

### crates/core（平台无关核心）

- 不依赖 Tauri 类型，可脱离 Tauri 独立 `cargo test`。
- `contract.rs`：全部 IPC 数据契约（`CompositeConfig`、`ProgressEvent`、`RosterBook` 等）。
- `error.rs`：`CompositeError`（`#[serde(tag = "kind", rename_all = "camelCase")]`）。
- `layout.rs` / `composite.rs` / `watermark.rs` / `encode.rs`：网格布局、合成主流程、水印、编码（预览代理图长边 ≤ 800 WebP）。
- `roster.rs`：角色库解析、英文文本生成、可调布局与画布尺寸的透明底拼图、照片导入、持久化。
- `lib.rs`：`APP_IDENTIFIER = "com.xiaotools.app"` 与 `app_data_root()`。

### src-tauri（Tauri 薄适配层）

- 不含图像处理业务逻辑，只做命令注册、参数接收与转发。
- `commands.rs`：所有命令均为 `#[tauri::command]`，返回 `Result<T, CompositeError>`。
- `state.rs`：`JobRegistry`（`jobId` → `CancellationToken`）。
- CPU/IO 密集工作必须放入 `tauri::async_runtime::spawn_blocking`。
- 新增 command 需在 `src-tauri/src/lib.rs` 的 `invoke_handler` 注册；新增插件或系统能力需同步 `src-tauri/capabilities/default.json`。
- 窗口外观由 `sync_window_chrome` 控制：深色主题设置 DWM 标题栏配色，必须与 `src/assets/main.css` 的深色背景令牌一致；浅色主题保持系统默认标题栏，不覆盖背景色。
- `src-tauri/src/screenshot/`：项目内原生截图模块（`service` 编排、`monitor`/`capture` 冻结目标显示器并枚举可见窗口用于吸附、`overlay` Win32 原生选区窗口、`selection` 归一化、`output` 裁剪/PNG/剪贴板、`platform/windows` 鼠标与 DPI）。不依赖前端页面与业务 store；全局快捷键在 `lib.rs` setup 中由 Rust 注册并直接调用 `ScreenshotService::request_capture`；结果通过 `capture-region-complete` / `capture-region-failed` 事件通知前端。
- 原生选区交互：未锁定时悬浮选择 Z 序最前的应用窗口（无窗口则全屏）；单击锁定当前应用，拖动手动画矩形；锁定后拖动选区内部可整体移动，拖动四条边可调整大小；选区内部右下角提供“取消/完成”按钮，Enter/双击确认、Esc/右键取消；出现时执行从四周向中心汇聚的缩放动画。
- 选区要精确等于某个应用窗口时，`service` 调用 `capture::capture_window_by_id`（xcap 窗口采集）获取该窗口自身像素，避免屏幕冻结画面中遮挡它的窗口混入结果；采集失败时回退为裁剪冻结画面。
- `commands::screenshot`：仅薄封装 `shot_prewarm`、`shot_capture`、`shot_cancel`，图片不经过前端 IPC。

### src（Vue 前端）

- 一律使用 `<script setup lang="ts">` + Composition API，路径别名 `@/` 指向 `src/`。
- `src/stores/`（Pinia setup store）：`composite`、`capture`、`roster`、`ui`、`update`。
- `src/features/`：每个功能由视图（`main`）、右侧面板（`panel`）、可选顶栏操作（`actions`）及 composable 组成。
- `src/features/roster/`：角色拼图视图、拼接结果预览舞台、布局设置面板；结果通过 `useCompositeStore` 复用背景/水印/输出设置分区与预览导出 composable。
- 前端调用后端统一通过 composable / store 封装（如 `useComposite.ts`、`useCapture.ts`），组件内不散落裸 `invoke`。
- 预览图通过 Tauri asset 协议 URL 加载（`convertFileSrc`），禁止 base64 / 像素数组过 IPC。

## 5. 导航与新增功能

功能注册表在 `src/nav.ts`：

1. 在 `src/nav.ts` 的 `NAV_ITEMS` 追加 `NavItem`（`id`、`label`、`description`、`icon`、`group`、`main`、`panel`、`panelTitle`、可选 `actions`）。
2. 在 `src/stores/ui.ts` 的 `ViewId` 中加入对应 id。
3. 图标名需在 `src/lib/icons.ts` 中已定义或补充。

不引入 vue-router，页面切换由 `useUiStore` 的 `activeView` 控制（左菜单 + 中间视图 + 右侧可折叠面板 + 顶栏操作）。
- 不再有独立“合成工作台”或“图片合成”标签入口；角色拼图是唯一入口，背景/水印/输出编辑直接作用于拼接结果，导出复用合成引擎但无独立页面。
- `ViewId` 与 `NAV_ITEMS` 保持一一对应，不保留已删除功能的 id。

## 6. IPC 契约约定

- 所有跨 IPC 类型定义在 `crates/core/src/contract.rs`，字段 `#[serde(rename_all = "camelCase")]`；前端镜像类型在 `src/lib/types.ts`，两侧必须一致。
- `ProgressEvent` 为 `#[serde(tag = "type", rename_all_fields = "camelCase")]`，通过 `tauri::ipc::Channel<ProgressEvent>` 发送。
- 取消：前端生成 `jobId`，调用 `composite_images` 时携带；取消调用 `cancel_composite`；`JobRegistry` 负责注册与清理。
- 错误：`CompositeError` 序列化为 `{ kind, message }`，前端按 `kind` 展示。

## 7. 数据目录

固定使用 `%APPDATA%/com.xiaotools.app`（由 `app_data_root()` 提供，与 Tauri `$APPDATA` asset 作用域对齐）：

- `composite-tmp/`：未指定路径的导出图片与预览代理图
- `capture-tmp/`：截图 PNG
- `roster.json`：角色库前后缀与角色列表
- `roster-photos/`：裁切压缩后的 320×320 角色照片
- `roster-tmp/`：透明底角色拼图缓存（PNG，布局调整时重新生成）
- `composite-tmp/`：未指定路径的最终导出图片与预览代理图

注意：产品可见名称为 **xiaoImageTools**；`identifier`（`com.xiaotools.app`）、Rust crate 名（`xiaotools-core`、`xiaotools_lib`）与 `localStorage` 键名是内部标识，保留不变以兼容已有数据与更新链路。

## 8. 版本与发布

- 版本号三处必须同步：`package.json`、根 `Cargo.toml` 的 `[workspace.package].version`、`src-tauri/tauri.conf.json`。
- 发布：提交并推送 `v*` 标签（或在 Actions 手动触发 `release.yml`），CI 自动构建 NSIS 安装包、签名并上传 `latest.json` 到 GitHub Release。
- 更新端点：`https://github.com/xzw33/xiaoImageTools/releases/latest/download/latest.json`。
- 签名私钥 `%USERPROFILE%\.tauri\xiaoImageTools_updater.key` 绝不入库、绝不写入文档；GitHub Actions 中已配置为 Secret `TAURI_SIGNING_PRIVATE_KEY`。
- 修改窗口/更新/发布相关配置后，确认 `src-tauri/tauri.conf.json`、`capabilities/default.json`、`release.yml` 三者一致。
- 系统托盘在 `src-tauri/src/lib.rs` 的 `setup_tray` 中创建（`tauri` 启用 `tray-icon` feature）：关闭主窗口行为由 `CloseBehaviorState` 控制（默认隐藏到托盘，`commands::set_close_behavior` 由前端偏好 `xiaotools.closeToTray` 同步；直接退出模式调用 `app.exit(0)`）；左键托盘或“显示主窗口”菜单恢复，菜单“退出”始终调用 `app.exit(0)`。

## 9. 文档

- `README.md`：功能清单、目录说明、发布与更新流程。
- `AGENTS.md`：本文件，开发规范与编码铁律。
- 原始需求文档已移除；以 `README.md` 与用户当前需求为准。
