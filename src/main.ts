import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import CaptureOverlay from './features/capture/CaptureOverlay.vue'
import { useUiStore } from './stores/ui'
import './assets/main.css'
import './assets/roster.css'
import './assets/updater.css'
import './assets/capture-overlay.css'

if (new URLSearchParams(window.location.search).has('captureOverlay')) {
  document.documentElement.classList.add('capture-overlay-mode')
  createApp(CaptureOverlay).mount('#app')
} else {
  const pinia = createPinia()
  const app = createApp(App).use(pinia)
// 挂载前应用已保存的主题与关闭行为，并同步原生标题栏，避免首帧闪烁
const ui = useUiStore(pinia)
ui.applyTheme()
ui.syncCloseBehavior()
  app.mount('#app')
}
