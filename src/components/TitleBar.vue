<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Minus, Square, X, Copy, Settings2, Keyboard, Cloud, CloudAlert } from '@lucide/vue'

defineProps<{ cloudLabel: string; dailyVisible: boolean }>()
defineEmits<{ appearance: []; keys: []; cloud: []; today: []; quit: [] }>()
const desktop = getCurrentWindow()
const maximized = ref(false)
let stop: (() => void) | undefined
let disposed = false

async function updateSize() {
  maximized.value = await desktop.isMaximized()
}

onMounted(async () => {
  stop = await desktop.onResized(updateSize)
  if (disposed) stop()
  else await updateSize()
})
onUnmounted(() => {
  disposed = true
  stop?.()
})
</script>

<template>
  <header data-tauri-drag-region>
    <div class="brand"><img src="/mark.svg" alt="" />Your Brain</div>
    <slot />
    <div class="drag" data-tauri-drag-region></div>
    <button class="icon-button sync" aria-label="Workspace sync" :title="cloudLabel==='Offline' ? 'Offline · Proxy settings and retry' : 'Workspace sync · ' + cloudLabel + ' · Sync now (CTRL+SHIFT+Y)'" @click="$emit('cloud')">
      <CloudAlert v-if="/attention|copies|delayed|Offline/.test(cloudLabel)" :size="17" color="#ffb887" />
      <Cloud v-else :size="17" :color="cloudLabel === 'Saved on device' ? '#76dfc9' : undefined" />
      <span>{{ cloudLabel }}</span>
    </button>
    <button class="icon-button" aria-label="Keyboard shortcuts" title="Keyboard shortcuts (F1)" @click="$emit('keys')"><Keyboard :size="17" /></button>
    <button class="icon-button" aria-label="Application settings" title="Application settings (CTRL+,)" @click="$emit('appearance')">
      <Settings2 :size="18" />
    </button>
    <button class="today" :aria-pressed="dailyVisible" title="Daily checklist (Ctrl+Alt+P)" @click="$emit('today')">Today</button>
    <span class="divider"></span>
    <button class="window" title="Minimize" aria-label="Minimize" @click="desktop.minimize()"><Minus :size="16" /></button>
    <button class="window" :title="maximized ? 'Restore' : 'Maximize'" :aria-label="maximized ? 'Restore' : 'Maximize'" @click="desktop.toggleMaximize()">
      <Copy v-if="maximized" :size="13" style="transform: scaleX(-1)" />
      <Square v-else :size="12" />
    </button>
    <button class="window close" title="Quit Your Brain" aria-label="Quit Your Brain" @click="$emit('quit')"><X :size="16" /></button>
  </header>
</template>

<style scoped>
header, .brand { display: flex; align-items: center; }
header {
  padding-left: 19px;
  background: #0c0e17;
  border-bottom: 1px solid #ffffff0f;
}
.brand {
  gap: 10px;
  pointer-events: none;
  flex: none;
  font-size: 14px;
  font-weight: 590;
  letter-spacing: -.35px;
}
img { width: 25px; filter: hue-rotate(var(--shift)); }
.drag { height: 100%; flex: 1; min-width: 12px; }
.today { flex:none; height:30px; padding:0 8px; color:#b7bbcd; font-size:12px; }
.today:hover,.today[aria-pressed=true] { color:var(--accent); background:#a6b7ff18; }
.window, .icon-button { flex-shrink: 0; }
.sync { font-size: 12px; font-weight: 450; color: #aab3cb; gap: 7px; }
@media(min-width: 1200px) {
  .sync { width: auto; padding: 0 10px; margin-right: 4px; }
}
@media(max-width: 1199px) { .sync span { display: none; } }
.divider { height: 16px; width: 1px; margin: 0 8px; background: #ffffff1c; }
.window {
  height: 100%;
  width: 45px;
  color: #d3d6e1;
  border-radius: 0;
  cursor: default;
}
.window:hover { background: #ffffff0f; }
.window.close:hover { color: white; background: #c42b3b; }
</style>
