# xiaoTools

截图与多图合成桌面工具（Tauri 2 + Rust + Vue 3 + TypeScript + Pinia）。

## 已实现功能

- **合成工作台**：多图网格合成（列数 / 间距 / 外边距 / 适应方式 / 单元格尺寸 / 目标宽度）
- **背景**：纯色（含透明度）、背景图片（透明度 + 铺放方式）、透明背景
- **水印**：锚点 + 偏移 + 缩放 + 不透明度，支持预览中直接拖拽定位，支持平铺与旋转
- **实时预览**：配置修改后 300 ms 防抖，由 Rust 生成长边 ≤ 800 px 的 WebP 代理图，前端仅通过 asset 协议加载
- **导出**：PNG / JPEG（可调质量）/ WebP，可指定保存路径或自动输出到 `%APPDATA%/com.xiaotools.app/composite-tmp`
- **可取消**：前端生成 `jobId`，后端 `JobRegistry` + `CancellationToken`，导出时可取消
- **屏幕截图**：优先 Windows Graphics Capture（`xcap`），失败回退 GDI BitBlt；支持全局快捷键 `Ctrl+Shift+A`
- **角色拼图**（原型功能）：角色库管理（英文 / 中文 / 照片，照片上传自动裁切压缩为 320×320 JPEG）；前后缀设置；按 `+`、`，`、`,`、`、` 分隔的中文名单生成英文文本（未匹配显示“未知”）；按 `ceil(√n)` 列、4px 间距、#f8f9fa 底色拼接 1200×1200 拼图并支持另存为 JPG；所有修改自动保存
- **素材管理**：拖拽排序、拖入系统文件、点击添加、截图后自动加入队列
- **历史记录**：本次会话导出记录，可定位输出文件
- **界面**：左侧菜单 + 中间工作区 + 右侧可折叠设置面板，深色 / 浅色主题

## 界面结构

```
┌────────────┬──────────────────────────────┬──────────────┐
│ 左侧菜单    │  顶栏（标题 / 状态 / 导出按钮）  │ 右侧设置面板  │
│ 创作        ├──────────────────────────────┤ 随菜单切换    │
│  合成工作台  │  素材队列（横向缩略图）         │ 可折叠        │
│  屏幕截图    │  预览舞台（棋盘格 + 水印覆盖层） │              │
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
├── nav.ts         功能模块 / 菜单注册表（合成工作台 / 角色拼图 / 截图 / 历史 / 偏好 / 关于）
├── lib/           类型、坐标换算、校验、图标（含 Vitest 单测）
├── stores/        Pinia：composite / roster / capture / ui
├── components/    通用 UI（图标、折叠卡片、分段控件、滑块、开关等）
├── features/
│   ├── composite/ 工作台、预览、设置分区、useComposite
│   ├── capture/   截图页、useCapture（全局快捷键）
│   ├── roster/    角色拼图：角色库、生成结果、右侧前后缀设置面板
│   ├── history/   历史记录
│   ├── settings/  偏好设置、关于
│   ├── layout/    侧边栏、顶栏、右侧面板、Toast
│   └── progress/  进度条
└── assets/        设计系统样式（深浅主题）
```

### 角色拼图数据

位于 `%APPDATA%/com.xiaotools.app`：

- `roster.json`：前后缀与角色列表（自动保存）
- `roster-photos/`：裁切压缩后的 320×320 角色照片
- `roster-tmp/`：生成的 1200×1200 拼图（JPEG）

## 开发

```bash
npm install
npm run tauri dev      # 启动桌面应用（需 Rust 工具链）
```

## 测试与构建

```bash
cargo test --workspace   # Rust 核心与 Tauri 适配层单测
npm run test             # Vitest（坐标换算 / 校验 / Pinia store）
npm run build            # vue-tsc 类型检查 + Vite 构建
```

> Windows 上 Rust 工具链若未加入 PATH，请先将 `%USERPROFILE%\.cargo\bin` 加入 PATH。