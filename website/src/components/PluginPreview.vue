<script setup>
import { ref } from 'vue'
import { previewFallback } from '../marketAssets.js'

defineProps({ item: Object, night: Boolean })
const failed = ref(false)
const logo = import.meta.env.BASE_URL + 'assets/nanuk-logo.png'
</script>

<template>
  <div class="canvas" :class="{ dark: night }">
    <div v-if="item.id === 'hello-view'" class="window">
      <div class="bar"><i/><i/><i/><span>Nanuk</span></div>
      <div class="workspace">
        <div class="sidebar">
          <div class="brand"><img :src="logo" alt=""> 插件中心</div>
          <div>需要我</div><div>自动化</div><div>资料库</div>
          <div class="current">Hello</div>
        </div>
        <div class="panel">
          <strong>Hello，我是外部界面插件</strong>
          <p>这个页面来自插件包，由 Nanuk 载入。当前的本地模块如下：</p>
          <ul>
            <li>materials — 运行中</li>
            <li>schedules — 已停用</li>
            <li>needsme — 运行中</li>
          </ul>
          <p>在插件管理页停用后，导航入口与这个页面会即时消失。</p>
        </div>
      </div>
    </div>
    <img v-else-if="item.previewUrl && !failed" class="shot" :src="item.previewUrl"
         :alt="item.name + ' 界面预览'" @error="failed = !previewFallback($event)">
    <div v-else class="empty"><strong>{{ item.name }}</strong><span>作者暂未提供界面预览</span></div>
  </div>
</template>

<style scoped>
.canvas{
  --ink:#302b38; --app:#f7f6fa; --panel:#fff; --line-local:#e3dfeb; --select:#e9e2fd;
  display:grid;place-items:center;min-height:100%;padding:64px 6% 40px;color:var(--ink);
  background:radial-gradient(circle at 88% 15%,#ffffff73 0 14%,transparent 14.2%),
             radial-gradient(circle at 6% 94%,#b4a3ec66 0 26%,transparent 26.2%),
             linear-gradient(135deg,#d2c6f8,#f2deef);
}
.canvas.dark{--ink:#edf0f4;--app:#101118;--panel:#1a1b24;--line-local:#323444;--select:#484064}
.window,.shot{width:100%;border:1px solid var(--line-local);border-radius:14px;background:var(--app);box-shadow:0 20px 45px -14px #30204f59,0 3px 10px #30204f16;overflow:hidden}
.bar{display:flex;align-items:center;position:relative;gap:6px;border-bottom:1px solid var(--line-local);height:34px;padding:0 14px}
.bar i{width:9px;height:9px;border-radius:50%;background:#f67b69}
.bar i+i{background:#f9c764}
.bar i:last-of-type{background:#70c791}
.bar span{position:absolute;left:50%;transform:translateX(-50%);font-size:12px;font-weight:600}
.workspace{display:grid;grid-template-columns:24% 1fr;min-height:268px}
.sidebar{padding:16px 9px;border-right:1px solid var(--line-local);font-size:13px}
.sidebar div{padding:6px 12px;border-radius:7px;margin:3px 0}
.sidebar .brand{display:flex;align-items:center;gap:7px;padding:3px 6px 14px;font-weight:bold}
.brand img{width:22px;border-radius:6px}
.current{background:var(--select);font-weight:bold}
.panel{margin:5%;padding:5%;border-radius:12px;align-self:center;background:var(--panel);border:1px solid var(--line-local);line-height:1.65}
.panel strong{font-size:17px}
.panel p,.panel ul{font-size:13px;margin:9px 0;opacity:.82}
.panel ul{padding-left:18px;font-family:monospace}
.panel p:last-child{margin-bottom:0}
.empty{display:grid;text-align:center;color:#382952}
.empty strong{font-size:30px}
@container (max-width:520px){
  .canvas{padding:58px 5% 24px}
  .sidebar{display:none}
  .workspace{display:block;min-height:0}
  .panel strong{font-size:15px}
  .panel p,.panel ul{font-size:12px}
}
</style>
