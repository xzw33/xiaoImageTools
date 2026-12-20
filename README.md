# xiaoImageTools

截图与多图合成桌面工具（Tauri 2 + Rust + Vue 3 + TypeScript + Pinia）。

## 已实现功能

- **角色拼图与结果编辑**：角色库管理（英文 / 中文 / 照片，照片上传自动裁切压缩为 320×320 JPEG）；“选图”打开树状图片来源选择器，按文件夹层级分类展示缩略图并支持搜索、刷新，来源目录在偏好设置中指定（未设置时使用 `%APPDATA%/com.xiaotools.app/roster-source`），并可在偏好设置弹窗中手动新建子文件夹；前后缀设置；按 `+`、`，`、`,`、`、` 分隔的中文名单生成英文文本（未匹配显示“未知”）；生成拼接结果并在同一结果上继续编辑布局、背景、水印与输出；所有修改自动保存
- **可调布局与画布**：支持竖向（每行 1 张）、横向（单行）、换行（可动态设置每行列数）；画布宽度/高度、间距、外边距与图片适应方式（适应 / 填充 / 拉伸）均可调整，修改布局后基于上次生成结果自动重算预览
- **背景**：纯色（含透明度）、背景图片（透明度 + 铺放方式）、透明背景
- **水印**：锚点 + 偏移 + 缩放 + 不透明度，支持预览中直接拖拽定位，支持平铺与旋转
- **实时预览**：布局、背景、水印或输出配置修改后 300 ms 防抖，由 Rust 生成长边 ≤ 800 px 的 WebP 代理图，前端仅通过 asset 协议加载
- **导出**：PNG / JPEG（可调质量）/ WebP，可自定义输出图片文件名（扩展名随格式自动变化），默认文件名使用角色拼图的中文名称输入值；可指定保存路径，或自动输出到 `%APPDATA%/com.xiaotools.app/composite-tmp`
- **可取消**：前端生成 `jobId`，后端 `JobRegistry` + `CancellationToken`，导出时可取消
- **脚本管理与图片下载（分离）**：脚本管理页上传、编辑信息、替换、删除应用内的 JavaScript 下载脚本（QuickJS 沙箱），每个脚本配置入口链接与允许域名并保存在应用数据目录；图片下载页只选择已上传脚本执行，接收固定标准 JSON（`schemaVersion: 1`、`groups[].images[]`），只下载其中的图片 URL，并按 `group.name` 与 `image.fileName` 处理组目录和文件名。解析网页、生成图片清单全部由脚本负责；用户可在应用内弹窗按 `游戏/分类/角色` 手动创建文件夹，单组直接下载到所选目录，多组使用父文件夹下与组名同名的子文件夹（目录不会自动创建），支持同名文件默认跳过、显式覆盖、进度与取消，下载结果直接进入现有角色图片选择器
- **屏幕截图（热启动）**：优先 Windows Graphics Capture（`xcap`），失败回退 GDI BitBlt；应用启动后延迟约 1.5 秒在主线程预创建隐藏的 `capture-overlay` 窗口并加载截图页，把 WebView2 冷启动移出快捷键路径；确认/取消时窗口只 `hide()` 复用、不销毁（Alt+F4 也只隐藏）；按鼠标所在显示器抓帧并移动覆盖层：移动鼠标自动选中悬浮应用窗口（无应用则为整块显示器），单击确认，按住拖动手动框选，点住选区内部可移动，拖动四条边可调整大小，操作按钮在选区右下角；Enter 确认、Esc 取消；全局快捷键 `F1` 或 `Alt+Q` 触发，结果保存为 PNG 并记录在最近截图；各阶段耗时通过 `eprintln!` / `console.debug` 输出便于调优
- **历史记录**：本次会话导出记录，可定位输出文件
- **应用内自动更新**：启动约 1.8 秒后自动检查更新（之后每 2 小时静默检查）；发现新版本时弹窗显示版本与更新内容，点击“立即更新”后显示下载进度、校验签名、静默安装并自动重启；失败可重试；“关于”页支持手动检查更新，版本号动态读取
- **系统托盘**：应用常驻系统托盘；偏好设置可在“关闭时最小化到托盘”（隐藏主窗口）与“直接退出”之间切换（默认最小化到托盘）；左键托盘图标或菜单“显示主窗口”恢复，菜单“退出”始终真正结束进程
- **界面**：左侧菜单 + 中间工作区 + 右侧可折叠设置面板，深色 / 浅色主题

## 界面结构

```
┌────────────┬──────────────────────────────┬──────────────┐
│ 左侧菜单    │  顶栏（标题 / 状态 / 导出按钮）  │ 右侧设置面板  │
│ 创作        ├──────────────────────────────┤ 随菜单切换    │
│  角色拼图    │  角色列表 / 名单生成 / 拼接结果  │ 可折叠        │
│  屏幕截图    │  预览（背景 + 水印可拖拽）       │              │
│  脚本管理    │  上传 / 编辑 / 替换 / 删除脚本    │              │
│  图片下载    │  执行标准脚本 · 手动选目录 · 下载 │              │
│  历史记录    ├──────────────────────────────┤              │
│ 系统        │  状态栏（尺寸 / 耗时 / 进度）    │              │
│  偏好设置    │                              │              │
│  关于       │                              │              │
└────────────┴──────────────────────────────┴──────────────┘
```

功能模块注册在 `src/nav.ts`：新增功能时添加一个 `NavItem`（`main` 中间视图、`panel` 右侧面板、可选 `actions` 顶栏操作），并在 `src/stores/ui.ts` 的 `ViewId` 中加入对应 id。

## 目录

```
crates/core/       平台无关核心：契约、布局、合成、水印、编码、截图（可独立 cargo test）
src-tauri/         Tauri 薄适配层：commands、JobRegistry、窗口与权限配置
src/
├── nav.ts         功能模块 / 菜单注册表（角色拼图 / 截图 / 脚本管理 / 图片下载 / 历史 / 偏好 / 关于）
├── lib/           类型、坐标换算、校验、图标（含 Vitest 单测）
├── stores/        Pinia：composite / roster / capture / scripts / downloads / ui / update
├── components/    通用 UI（图标、折叠卡片、分段控件、滑块、开关等）
├── features/
│   ├── roster/    角色拼图：角色库、树状图片来源选择器、名单生成、拼接结果预览舞台、布局设置面板
│   ├── composite/ 结果合成引擎：背景/水印/输出设置分区、预览导出 composable（服务角色拼图结果）
│   ├── capture/   截图页、全屏框选窗口 CaptureOverlay、useCapture（全局快捷键）
│   ├── scripts/   脚本管理：上传/编辑/替换/删除脚本与接口说明
│   ├── downloads/ 图片下载：选择脚本、标准结果预览、来源文件夹弹窗、下载确认与进度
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
- `roster-source/`：默认角色图片来源目录（可在偏好设置中改用其他文件夹）
- `roster-source-thumbs/`：图片来源选择器的 192×192 JPEG 缩略图缓存
- `scripts.json`：脚本元数据（名称、入口链接、允许域名与应用内文件名）
- `download-scripts/`：导入的下载脚本（`<scriptId>.js`）
- `composite-tmp/`：未指定路径的最终导出图片与预览代理图

### 脚本管理与图片下载

两个功能是两个独立页面和 store：

- **脚本管理**：上传脚本时选择 `.js` 文件并填写脚本名称、入口链接和允许访问的域名；也可以编辑脚本信息、替换脚本正文、删除脚本、打开脚本目录。上传只校验 JavaScript 语法，不执行顶层代码。脚本条目与允许域名保存在 `scripts.json`，脚本正文复制到 `download-scripts/<scriptId>.js`。
- **图片下载**：只能从脚本库选择一个已上传脚本并执行，不能在本页上传或编辑脚本。执行后只接收下面约定的标准 JSON，并下载 `groups[].images[]` 中的图片。

#### 标准返回格式

脚本必须导出 `export default async function plan(ctx)`，并返回带版本号的 JSON 对象：

```js
export default async function plan(ctx) {
  const html = await ctx.fetchText(ctx.link)
  const items = ctx.select(html, 'a.character')
  return {
    schemaVersion: 1,
    title: '角色列表',
    notes: '可选说明',
    groups: items.map((item) => ({
      name: item.text.trim(),
      images: [{
        url: ctx.resolveUrl(ctx.link, item.attrs.href),
        fileName: item.attrs['data-file'],
      }],
    })),
  }
}
```

- `schemaVersion` 必须为 `1`；`groups`、每组 `images` 数组必需；`title`、`notes` 可选，未知字段忽略。
- 下载器只下载 `groups[].images[]` 里的 URL，不解析网页或其他字段。`group.name` 用作组名和子文件夹名，`image.fileName` 是最终文件名（包含扩展名），`image.headers` 可选但只能包含非敏感请求头。
- `ctx` 提供：`link`、`fetchText(url, options?)`、`fetchJson(url, options?)`、`select(html, selector)`、`resolveUrl(base, relative)`。`ctx.link` 来自该脚本在脚本管理里填写的入口链接。
- `fetchText` / `fetchJson` 会自动解压 `gzip` / `application/gzip` 响应（含 `.json.gz` 数据接口），无需脚本自行解压。
- 脚本在 QuickJS 沙箱内执行，没有文件系统、进程或系统命令权限，也不能直接写文件；只负责解析并返回标准数据。
- 每个脚本配置自己的 `allowedHosts`：入口链接主机必须包含在内；脚本请求、返回的图片 URL 和重定向目标都必须属于白名单内的 HTTPS 域名。不提供 Cookie/Authorization 凭证头、登录态、验证码或浏览器自动化。
- 只有一个组时，图片直接进入所选文件夹；有多个组时选择父文件夹，并为每个选中组使用同名子文件夹，这些子文件夹必须由用户在来源文件夹弹窗中手动创建，下载器不会自动建目录。
- 标准校验失败（版本/字段/组名/文件名/域名/重名）会直接报错，不开始下载，也不静默改名。同名文件默认跳过，仅显式勾选覆盖后替换。
- 单次执行限时 300 秒、最多 500 次页面请求、500 个组、5000 张图片（每组最多 1000 张）；单张图片下载上限 100 MB，单次文本响应上限 5 MB。当前版本不做旧 `downloads.json` / `links` 兼容迁移。

#### 内置示例：蓝色星原角色列表

[promilia-hero-list.js](scripts/download-scripts/promilia-hero-list.js) 解析 `https://promilia.wiki/hero`：读取 24 张角色卡片，再为每个角色请求详情数据，返回 24 个组、48 张图片（头像与完整立绘）。在应用中：

1. 打开“脚本管理”，点击“上传脚本…”，选择上述 `.js` 文件；填写脚本名称（例如“蓝色星原角色列表”）、入口链接 `https://promilia.wiki/hero`、允许域名 `promilia.wiki`。
2. 打开“图片下载”，选择该脚本并执行；在返回数据预览中勾选需要的组，手动创建并选择 `蓝色星原/角色` 以及各角色同名子文件夹，然后确认下载。

`promilia.wiki`（星原档案室）页面自述为**非官方资料站**；游戏素材版权归原权利人，站点许可说明见其 `/license` 页面。
## 开发规范

完整架构约定与强制编码规则见 [AGENTS.md](AGENTS.md)。编写函数或接口时必须遵守：

1. 不自行增加参数校验、防御性判断；
2. 不捕获未要求捕获的异常，异常向上抛出；
3. 不存在静默 fallback、默认返回；
4. 数据不存在、格式错误时直接触发原生报错；
5. 不做额外兼容处理，契约之外的情况一律不保证正常运行。

需求写多少，代码就写多少，不额外加健壮性分支。新增功能后至少通过 `cargo test --workspace`、`pnpm run test`、`pnpm run build`。

## 发布与自动更新

更新功能基于官方 `tauri-plugin-updater` + `tauri-plugin-process`，安装包与 `latest.json` 托管在 **GitHub Releases**（公开仓库可直接作为更新 CDN）：

- 检查地址：`https://github.com/xzw33/xiaoImageTools/releases/latest/download/latest.json`
- 当前版本：`0.2.4`（`package.json`、`Cargo.toml` 的 `workspace.package.version`、`src-tauri/tauri.conf.json` 三处保持一致）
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
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" pnpm run tauri build
```

产物位于 `target/release/bundle/nsis/`：`xiaoImageTools_<version>_x64-setup.exe` 与同名 `.sig`。

## 开发

项目使用 pnpm 管理前端依赖，版本由 `package.json` 的 `packageManager` 字段指定。

```bash
pnpm install
pnpm run tauri dev     # 启动桌面应用（需 Rust 工具链）
```

## 测试与构建

```bash
cargo test --workspace   # Rust 核心与 Tauri 适配层单测
pnpm run test            # Vitest（坐标换算 / 校验 / Pinia store）
pnpm run build           # vue-tsc 类型检查 + Vite 构建
```

> Windows 上 Rust 工具链若未加入 PATH，请先将 `%USERPROFILE%\.cargo\bin` 加入 PATH。
