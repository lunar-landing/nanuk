<script setup>
</script>

<template>
<div class="notfound">
  <p class="code">404</p>
  <h1>页面不存在</h1>
  <p>你要找的页面不在这里——回首页或去文档中心找找。</p>
  <p class="acts">
    <router-link class="v-btn v-btn-dark" to="/">回首页</router-link>
    <router-link class="v-btn v-btn-ghost" to="/docs">文档中心</router-link>
  </p>
</div>
</template>

<style>
.notfound{max-width:560px;margin:0 auto;padding:120px 24px 60px;text-align:center}
.notfound .code{font-family:var(--mono);font-size:12px;letter-spacing:.3em;color:var(--t3)}
.notfound h1{margin:10px 0 12px;font-size:34px;font-weight:650;letter-spacing:-.02em;color:var(--t1)}
.notfound p{color:var(--t2);font-size:14px;margin:0 0 10px}
.notfound .acts{display:flex;gap:12px;justify-content:center;margin-top:26px}
.notfound .acts a{display:inline-flex;align-items:center;height:40px;padding:0 18px;border-radius:9px;font-size:14px;font-weight:600;border:1px solid transparent}
.notfound .acts .v-btn-dark{background:var(--btn-bg);color:var(--btn-fg)}
.notfound .acts .v-btn-ghost{border-color:var(--line-strong);color:var(--t1)}
</style>
