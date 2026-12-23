<script setup>
const logo = import.meta.env.BASE_URL + "assets/nanuk-logo.png"
</script>
<template>
<svg class="bear-art" viewBox="0 0 512 512" aria-hidden="true">
  <defs><mask id="bear-mask"><image :href="logo" width="512" height="512"/><ellipse cx="335" cy="380" rx="158" ry="96" fill="white"/></mask></defs>
  <circle cx="334" cy="344" r="263" fill="#ffbd77"/>
  <path fill="#fff9db" d="M81 60 Q85 108 126 111 Q85 114 81 162 Q77 114 36 111 Q77 108 81 60"/>
  <path fill="#fff" d="M390 512V390H512V512Z"/>
  <image :href="logo" width="512" height="512" mask="url(#bear-mask)"/>
</svg>
</template>
