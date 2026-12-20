# AGENTS.md

本文件面向 AI 助手与开发者，说明 xiaoImageTools 的架构边界、开发约定与强制编码规则。开始改动前请先阅读本文件与 `README.md`。

## 1. 项目概览

Windows 桌面工具：角色拼图（角色库、名单生成、可调布局的拼接结果及结果上的背景/水印/输出编辑）、屏幕截图、应用内自动更新。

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
pnpm install             # 安装前端依赖（版本见 package.json 的 packageManager）
pnpm run tauri dev       # 启动桌面应用（需 Rust 工具链）
pnpm run test            # Vitest 前端单测
pnpm run build           # vue-tsc 类型检查 + Vite 构建
cargo test --workspace   # Rust 核心与 Tauri 适配层单测
```

Windows 上若找不到 Rust 工具链，先把 `%USERPROFILE%\.cargo\bin` 加入 `PATH`。

提交前至少运行：`cargo test --workspace`、`pnpm run test`、`pnpm run build`。新增核心逻辑需补充对应单测（Rust 放模块内 `#[cfg(test)]`，前端放 `__tests__/*.spec.ts`）。

## 4. 分层与职责

### crates/core（平台无关核心）

- 不依赖 Tauri 类型，可脱离 Tauri 独立 `cargo test`。
- `contract.rs`：全部 IPC 数据契约（`CompositeConfig`、`ProgressEvent`、`RosterBook` 等）。
- `error.rs`：`CompositeError`（`#[serde(tag = "kind", rename_all = "camelCase")]`）。
- `layout.rs` / `composite.rs` / `watermark.rs` / `encode.rs`：网格布局、合成主流程、水印、编码（预览代理图长边 ≤ 800 WebP）。
- `capture.rs`：`xcap` 截图、GDI BitBlt 回退；框选截图先捕获鼠标所在显示器，枚举该显示器内可见应用窗口并按像素矩形裁剪输出 PNG。
- `roster.rs`：角色库解析、英文文本生成、可调布局与画布尺寸的透明底拼图、照片导入、持久化。
- `roster_source.rs`：递归扫描角色图片来源目录，返回相对文件夹层级与缓存缩略图；默认目录为应用数据目录下的 `roster-source/`。
- `scripts/`：脚本库与执行器。`store.rs` 管理 `scripts.json` 与 `download-scripts/`，`runner.rs` 用 QuickJS 执行 `plan(ctx)`，`payload.rs` 校验标准返回格式（`schemaVersion: 1`、`groups[].images[]`）。脚本只能通过受控 `ctx` 读取所属脚本白名单内的 HTTPS 内容，不能直接写文件或调用系统能力；脚本不负责下载。
- `downloads/`：只负责图片下载。`folders.rs` 校验来源目录内子文件夹路径；`http.rs` 负责域名白名单、HTTPS/公网校验、限速与单文件下载（也被脚本沙箱复用）；`engine.rs` 只接受校验后的 `ImageDownloadPayload`，按组/文件名执行目标检查、覆盖/跳过/取消/进度，不执行脚本、不解析网页。
- `lib.rs`：`APP_IDENTIFIER = "com.xiaotools.app"` 与 `app_data_root()`。

### src-tauri（Tauri 薄适配层）

- 不含图像处理业务逻辑，只做命令注册、参数接收与转发。
- `commands.rs`：所有命令均为 `#[tauri::command]`，返回 `Result<T, CompositeError>`。
- `state.rs`：`JobRegistry`（`jobId` → `CancellationToken`）。
- CPU/IO 密集工作必须放入 `tauri::async_runtime::spawn_blocking`。
- 新增 command 需在 `src-tauri/src/lib.rs` 的 `invoke_handler` 注册；新增插件或系统能力需同步 `src-tauri/capabilities/default.json`。
- 下载任务由 `DownloadState` 管理：同时只允许一个脚本执行或下载任务，标准 payload 按 `payloadId` 保存在进程内，脚本上传/编辑/替换/删除会清空 payload；命令不得绕过 `crate::scripts` 的沙箱/格式规则或 `crate::downloads` 的域名、路径和覆盖规则。
- 窗口外观由 `sync_window_chrome` 控制：深色主题设置 DWM 标题栏配色，必须与 `src/assets/main.css` 的深色背景令牌一致；浅色主题保持系统默认标题栏，不覆盖背景色。
- 框选截图窗口 label 为 `capture-overlay`（`main.ts` 按 `?captureOverlay=1` 挂载 `CaptureOverlay.vue`），权限已在 `capabilities/default.json` 的 `windows` 中登记。热启动链路：`lib.rs` setup 中延迟约 1.5 秒经 `run_on_main_thread` 调用 `commands::prewarm_capture_overlay` 在主线程预创建并加载隐藏窗口（WebView2 控件创建必须在主线程），把冷启动移出快捷键路径；`start_capture_selection` 抓帧写入 `CaptureOverlayState`、`set_position`/`set_size` 到目标显示器后 `emit_to("capture-overlay", "capture-overlay:activate")`；前端监听该事件调用 `activate()` 拉取 context、重置交互状态，图片就绪后由 `show_capture_overlay` 显示并聚焦。截图窗口常驻复用：`close_capture_overlay` 与 `on_window_event` 的 `CloseRequested` 拦截都改为 `hide()` 而非销毁；前端 `onMounted` 主动探测 state 兜底事件丢失，预热态保持隐藏不弹出。耗时用 `eprintln!` / `console.debug` 记录。

### src（Vue 前端）

- 一律使用 `<script setup lang="ts">` + Composition API，路径别名 `@/` 指向 `src/`。
- `src/stores/`（Pinia setup store）：`composite`、`capture`、`scripts`、`downloads`、`roster`、`ui`、`update`。`scripts` 管理脚本库 CRUD；`downloads` 管理脚本选择、payload 预览、目标检查、下载进度与来源文件夹。
- `src/features/`：每个功能由视图（`main`）、右侧面板（`panel`）、可选顶栏操作（`actions`）及 composable 组成。
- `src/features/roster/`：角色拼图视图、树状角色图片来源选择器（`RolePhotoPicker.vue`、`useRosterSource.ts`）、拼接结果预览舞台、布局设置面板；结果通过 `useCompositeStore` 复用背景/水印/输出设置分区与预览导出 composable。来源覆盖路径保存在 `localStorage` 的 `xiaotools.rosterSourceDir`，未设置时由 Rust 解析到默认目录。
- `src/features/scripts/`：独立的“脚本管理”页、上传/编辑脚本信息弹窗和接口说明面板，只负责脚本库上传、编辑信息、替换、删除及打开脚本目录。
- `src/features/downloads/`：独立的“图片下载”页、右侧来源文件夹面板、`SourceFolderDialog.vue`（手动建目录与选择目标）、标准结果预览、下载确认和进度弹窗。下载页只能选择脚本、执行、预览标准返回数据和下载，不包含链接管理或脚本管理；标准数据只决定组/图片名，不决定目录，多组映射、覆盖确认和来源目录路径校验都由后端完成。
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
- `roster-source/`：默认角色图片来源目录；角色管理中的选择器递归读取该目录（或设置页指定的来源目录）下的图片
- `roster-source-thumbs/`：角色图片来源选择器的 192×192 JPEG 缩略图缓存
- `scripts.json`：脚本库元数据（名称、入口链接、允许域名、脚本文件名）；不在界面管理旧 `downloads.json` / links
- `download-scripts/`：用户上传的 QuickJS 下载脚本；标准执行结果仅保存在进程内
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
