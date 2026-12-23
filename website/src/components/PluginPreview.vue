<script setup>
import { computed, ref, watch } from 'vue'
import { previewFallback } from '../marketAssets.js'

const props = defineProps({ item: Object, night: Boolean })
const image = computed(() => props.night && props.item.nightPreviewUrl ? props.item.nightPreviewUrl : props.item.previewUrl)
const failed = ref(false)
watch(image, () => { failed.value = false })
</script>

<template>
  <div class="canvas">
    <img v-if="image && !failed" :key="image" class="shot" :src="image"
         :alt="item.name + ' · ' + (item.caption || '界面预览')" @error="failed = !previewFallback($event)">
    <div v-else class="empty">
      <strong>{{ item.name }}</strong>
      <button v-if="failed" @click="failed = false">图片加载失败，点击重试</button>
      <span v-else>作者暂未提供界面预览</span>
    </div>
  </div>
</template>

<style scoped>
.canvas{
  display:grid;place-items:center;min-height:280px;padding:64px 6% 40px;
  background:radial-gradient(circle at 88% 15%,#ffffff73 0 14%,transparent 14.2%),
             radial-gradient(circle at 6% 94%,#b4a3ec66 0 26%,transparent 26.2%),
             linear-gradient(135deg,#d2c6f8,#f2deef);
}
.shot{width:100%;border-radius:14px;box-shadow:0 20px 45px -14px #30204f59,0 3px 10px #30204f16}
.empty{display:grid;text-align:center;color:#382952}
.empty strong{font-size:30px}
.empty button{background:transparent;border:none;color:inherit}
@container (max-width:520px){
  .canvas{padding:58px 5% 24px;min-height:200px}
}
</style>
