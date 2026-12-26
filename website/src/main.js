import { createApp } from 'vue'
import App from './App.vue'
import router from './router/index.js'
import { initTheme } from './composables/theme.js'

import './styles/base.css'
import './styles/nav.css'
import './styles/site.css'
import './styles/plugins.css'
import './styles/docs.css'
import './styles/blog.css'

initTheme()
createApp(App).use(router).mount('#app')
