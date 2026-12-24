import { createApp } from 'vue'
import { createPinia } from 'pinia'

import '@fortawesome/fontawesome-free/css/all.min.css'
// 代码块字体自托管 400/500 双字重：代码块 font-weight:500（墨线加重）需要 Medium 档，系统未装 JetBrains Mono 时兜底
import '@fontsource/jetbrains-mono/400.css'
import '@fontsource/jetbrains-mono/500.css'
// 聊天区排版字体（方案 A · 思源黑精排）：Inter 管 Latin/数字，思源黑体变量字重（wght 100-900）管中文，
// 650/700 档标题可精确命中；均按 unicode-range 切片，浏览器只取用到的子集
import '@fontsource-variable/inter'
import '@fontsource-variable/noto-sans-sc'
import '@/styles/index.css'

import App from './App.vue'
import GIcon from './components/icons/GIcon.vue'
import { initTheme, useTheme } from './composables/theme'
import { i18n } from './i18n'

const app = createApp(App)

app.use(createPinia())
app.use(i18n)
// 全局图标组件（docs/global-icon-set-v1.html）：模板直接 <GIcon name="x" />，免逐文件 import
app.component('GIcon', GIcon)
initTheme()
void useTheme().loadMarketplaceThemes()
app.mount('#app')
