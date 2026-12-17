<script setup lang="ts">
import { computed } from 'vue'
import { Bell, BellRing } from '@lucide/vue'
import { clock, settings, type Target } from '../preferences'
import { fullTime, remaining } from '../reminders'

const props = defineProps<{ item: Target; selected: boolean }>()
defineEmits<{ remind: [] }>()
const at = computed(() => settings.value[props.item.id]?.remindAt)
const ringing = computed(() => !!at.value && at.value <= clock.value)
const label = computed(() => {
  if (!at.value) return 'Set reminder for ' + props.item.title
  return (ringing.value ? 'Reminder now for ' : 'Edit reminder for ') + props.item.title + ' · ' + fullTime(at.value)
})
</script>
<template>
  <button class="reminder" :class="{ scheduled: at, ringing }" :aria-label="label"
    :title="label + ' (CTRL+T+M)'" :tabindex="selected ? 0 : -1" aria-haspopup="dialog"
    @click.stop="$emit('remind')" @dblclick.stop @dragstart.stop.prevent>
    <svg v-if="at && !ringing" class="ring" aria-hidden="true" viewBox="0 0 32 32">
      <circle cx="16" cy="16" r="13.5" opacity=".2" />
      <circle cx="16" cy="16" r="13.5" pathLength="1" :stroke-dasharray="remaining(at, clock) + ' 1'" />
    </svg>
    <BellRing v-if="ringing" :size="17" aria-hidden="true" />
    <Bell v-else :size="at ? 14 : 16" :fill="at ? 'currentColor' : 'none'" aria-hidden="true" />
  </button>
</template>
<style scoped>
.reminder {
  width: 34px; height: 34px; position: relative; flex: none; border-radius: 50%;
  color: #9099af; margin-right: -4px;
}
.reminder:hover, .reminder:focus-visible { color: var(--accent); background: #ffffff0e; }
.scheduled { color: var(--accent); background: color-mix(in srgb, currentColor 8%, transparent); }
.scheduled:hover { background: color-mix(in srgb, currentColor 18%, transparent); }
.ringing, .ringing:hover { color: #ffbe76; background: #ffad4221; }
.ring { position: absolute; inset: 1px; width: 32px; transform: rotate(-90deg); fill: none; stroke: currentColor; stroke-width: 1.75; stroke-linecap: round; }
</style>
