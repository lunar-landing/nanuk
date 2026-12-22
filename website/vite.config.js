import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// GitHub Pages 项目站点：https://lunar-landing.github.io/nanuk/
export default defineConfig({
  base: '/nanuk/',
  plugins: [vue()],
})
