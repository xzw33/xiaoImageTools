import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { useUiStore } from './stores/ui'
import './assets/main.css'
import './assets/roster.css'
import './assets/updater.css'

const pinia = createPinia()
const app = createApp(App).use(pinia)
// 挂载前应用已保存的主题与关闭行为，并同步原生标题栏，避免首帧闪烁
const ui = useUiStore(pinia)
ui.applyTheme()
ui.syncCloseBehavior()
app.mount('#app')
