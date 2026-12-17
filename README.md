# xiaoImageTools

截图与多图合成桌面工具（Tauri 2 + Rust + Vue 3 + TypeScript + Pinia）。

## 已实现功能

- **角色拼图与结果编辑**：角色库管理（英文 / 中文 / 照片，照片上传自动裁切压缩为 320×320 JPEG）；前后缀设置；按 `+`、`，`、`,`、`、` 分隔的中文名单生成英文文本（未匹配显示“未知”）；生成拼接结果并在同一结果上继续编辑布局、背景、水印与输出；所有修改自动保存
- **可调布局与画布**：支持竖向（每行 1 张）、横向（单行）、换行（可动态设置每行列数）；画布宽度/高度、间距、外边距与图片适应方式（适应 / 填充 / 拉伸）均可调整，修改布局后基于上次生成结果自动重算预览
- **背景**：纯色（含透明度）、背景图片（透明度 + 铺放方式）、透明背景
- **水印**：锚点 + 偏移 + 缩放 + 不透明度，支持预览中直接拖拽定位，支持平铺与旋转
- **实时预览**：布局、背景、水印或输出配置修改后 300 ms 防抖，由 Rust 生成长边 ≤ 800 px 的 WebP 代理图，前端仅通过 asset 协议加载
- **导出**：PNG / JPEG（可调质量）/ WebP，可指定保存路径或自动输出到 `%APPDATA%/com.xiaotools.app/composite-tmp`
- **可取消**：前端生成 `jobId`，后端 `JobRegistry` + `CancellationToken`，导出时可取消
- **屏幕截图与标注**：集成 `@open-snapora/tauri` / `tauri-plugin-snapora`（锁版本 + 锁提交），支持多屏采集、窗口吸附、框选、矩形 / 椭圆 / 箭头 / 画笔 / 文字 / 马赛克 / 水印标注、撤销重做、取色与桌面置顶贴图；全局快捷键 `Ctrl+Shift+A` 触发截图（主窗口聚焦时自动隐藏并在结束后恢复）；确认后 PNG 写入系统剪贴板并保存到 `capture-tmp` 与最近截图
- **历史记录**：本次会话导出记录，可定位输出文件
- **应用内自动更新**：启动约 1.8 秒后自动检查更新（之后每 2 小时静默检查）；发现新版本时弹窗显示版本与更新内容，点击“立即更新”后显示下载进度、校验签名、静默安装并自动重启；失败可重试；“关于”页支持手动检查更新，版本号动态读取
- **界面**：左侧菜单 + 中间工作区 + 右侧可折叠设置面板，深色 / 浅色主题

## 界面结构

```
┌────────────┬──────────────────────────────┬──────────────┐
│ 左侧菜单    │  顶栏（标题 / 状态 / 导出按钮）  │ 右侧设置面板  │
│ 创作        ├──────────────────────────────┤ 随菜单切换    │
│  角色拼图    │  角色列表 / 名单生成 / 拼接结果  │ 可折叠        │
│  屏幕截图    │  预览（背景 + 水印可拖拽）       │              │
│  历史记录    ├──────────────────────────────┤              │
│ 系统        │  状态栏（尺寸 / 耗时 / 进度）    │              │
│  偏好设置    │                              │              │
│  关于       │                              │              │
└────────────┴──────────────────────────────┴──────────────┘
```

功能模块注册在 `src/nav.ts`：新增功能时添加一个 `NavItem`（`main` 中间视图、`panel` 右侧面板、可选 `actions` 顶栏操作），并在 `src/stores/ui.ts` 的 `ViewId` 中加入对应 id。

## 目录

```
crates/core/       平台无关核心：契约、布局、合成、水印、编码（可独立 cargo test）
src-tauri/         Tauri 薄适配层：commands、JobRegistry、窗口与权限配置
src/
├── nav.ts         功能模块 / 菜单注册表（角色拼图 / 截图 / 历史 / 偏好 / 关于）
├── lib/           类型、坐标换算、校验、图标（含 Vitest 单测）
├── stores/        Pinia：composite / roster / capture / ui / update
├── components/    通用 UI（图标、折叠卡片、分段控件、滑块、开关等）
├── features/
│   ├── roster/    角色拼图：角色库、名单生成、拼接结果预览舞台、布局设置面板
│   ├── composite/ 结果合成引擎：背景/水印/输出设置分区、预览导出 composable（服务角色拼图结果）
│   ├── capture/   截图页、useCapture（Snapora 截图、结果保存与全局快捷键）
│   ├── history/   历史记录
│   ├── settings/  偏好设置、关于
│   ├── updater/   全局更新弹窗（进度 / 重试）
│   ├── layout/    侧边栏、顶栏、右侧面板、Toast
│   └── progress/  进度条
└── assets/        设计系统样式（深浅主题）与更新弹窗样式
.github/workflows/  release.yml：推送 v* 标签后自动构建、签名并发布 GitHub Release
AGENTS.md          AI 与开发者的架构约定、编码铁律与发布规范
```

### 角色拼图数据

位于 `%APPDATA%/com.xiaotools.app`：

- `roster.json`：前后缀与角色列表（自动保存）
- `roster-photos/`：裁切压缩后的 320×320 角色照片
- `roster-tmp/`：透明底角色拼图缓存（PNG，供背景 / 水印合成）
- `composite-tmp/`：未指定路径的最终导出图片与预览代理图

## 开发规范

完整架构约定与强制编码规则见 [AGENTS.md](AGENTS.md)。编写函数或接口时必须遵守：

1. 不自行增加参数校验、防御性判断；
2. 不捕获未要求捕获的异常，异常向上抛出；
3. 不存在静默 fallback、默认返回；
4. 数据不存在、格式错误时直接触发原生报错；
5. 不做额外兼容处理，契约之外的情况一律不保证正常运行。

需求写多少，代码就写多少，不额外加健壮性分支。新增功能后至少通过 `cargo test --workspace`、`npm run test`、`npm run build`。

## 发布与自动更新

更新功能基于官方 `tauri-plugin-updater` + `tauri-plugin-process`，安装包与 `latest.json` 托管在 **GitHub Releases**（公开仓库可直接作为更新 CDN）：

- 检查地址：`https://github.com/xzw33/xiaoImageTools/releases/latest/download/latest.json`
- 当前版本：`0.2.0`（`package.json`、`Cargo.toml` 的 `workspace.package.version`、`src-tauri/tauri.conf.json` 三处保持一致）
- 签名公钥已写入 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`
- 签名私钥（**不要提交到仓库**）：`%USERPROFILE%\.tauri\xiaoImageTools_updater.key`（无密码，请备份并妥善保管；丢失后无法再为更新包签名）

### 一次性配置 GitHub Secrets

在 GitHub 仓库 `Settings → Secrets and variables → Actions` 添加：

| Secret | 值 |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | 私钥文件的完整内容（`%USERPROFILE%\.tauri\xiaoImageTools_updater.key`） |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 当前密钥为空密码，可留空或填占位值 |

### 发布新版本

1. 同步修改版本号（例如 `0.2.1`）：`package.json`、`Cargo.toml`、`src-tauri/tauri.conf.json`
2. 提交改动并推送标签：
   ```bash
   git add -A && git commit -m "release: v0.2.1"
   git tag v0.2.1
   git push origin main --tags
   ```
3. GitHub Actions（`.github/workflows/release.yml`）在 `windows-latest` 上自动执行：
   - `tauri build` 生成 NSIS 安装包与 `.sig` 签名，上传到 GitHub Release
   - 自动生成并上传 `latest.json`（仅 NSIS 安装包参与更新清单）
4. 已安装旧版本的用户：启动或周期检查时发现版本变化 → 弹窗提示 → 点击“立即更新” → 下载（带进度）→ minisign 验签 → NSIS 静默安装并重启，重启后为新版本。

> 首次使用自动更新：需要先发布并安装包含 updater 的版本（当前 `v0.2.0`），之后再发布更高版本才会收到更新提示。发布时保持 Release 为非草稿、非预发布，否则 `releases/latest` 不会指向它。

### 本地验证构建（可选）

```bash
TAURI_SIGNING_PRIVATE_KEY="$HOME/.tauri/xiaoImageTools_updater.key" \
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" npm run tauri build
```

产物位于 `target/release/bundle/nsis/`：`xiaoImageTools_<version>_x64-setup.exe` 与同名 `.sig`。

## 开发

```bash
npm install            # 同时通过 postinstall 同步 Snapora overlay 资源到 public/overlay
npm run tauri dev      # 启动桌面应用（需 Rust 工具链）
```

截图功能使用 `@open-snapora/tauri@1.0.7`（精确版本）与 `tauri-plugin-snapora`（Git 依赖锁定到 commit `f3a6e2ac`）；`predev` / `prebuild` / `postinstall` 会自动执行 `open-snapora-tauri sync public/overlay`，生成的 `public/overlay/` 不入库。

## 测试与构建

```bash
cargo test --workspace   # Rust 核心与 Tauri 适配层单测
npm run test             # Vitest（坐标换算 / 校验 / Pinia store）
npm run build            # vue-tsc 类型检查 + Vite 构建
```

> Windows 上 Rust 工具链若未加入 PATH，请先将 `%USERPROFILE%\.cargo\bin` 加入 PATH。