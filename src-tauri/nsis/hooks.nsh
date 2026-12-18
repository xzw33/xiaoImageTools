; xiaoImageTools 安装向导自定义文案
; 由 tauri.conf.json -> bundle.windows.nsis.installerHooks 引入，在各页面宏展开前生效

; 欢迎页
!define MUI_WELCOMEPAGE_TITLE "欢迎安装 xiaoImageTools"
!define MUI_WELCOMEPAGE_TEXT "xiaoImageTools 是一款本地运行的截图与角色拼图工具。$\r$\n$\r$\n· 角色拼图：角色库、名单生成与可调布局拼图$\r$\n· 屏幕截图：F1 / Alt+Q 快速框选，自动识别应用窗口$\r$\n· 背景、水印与多格式导出$\r$\n$\r$\n所有图片处理均在本机完成，不上传网络。$\r$\n$\r$\n点击“下一步”选择安装位置并继续安装。"

; 安装目录页
!define MUI_DIRECTORYPAGE_TEXT_TOP "选择 xiaoImageTools 的安装位置。默认安装到当前用户目录，无需管理员权限。"

; 完成页（模板在 MUI_PAGE_FINISH 前插入本宏，可在此覆盖页面文案）
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_FINISHPAGE_TITLE "xiaoImageTools 安装完成"
  !define MUI_FINISHPAGE_TEXT "xiaoImageTools v${VERSION} 已成功安装到你的电脑。$\r$\n$\r$\n所有图片处理都在本机完成，不上传网络。$\r$\n点击“完成”退出安装向导。"
  !define MUI_FINISHPAGE_RUN_TEXT "立即运行 xiaoImageTools"
!macroend
