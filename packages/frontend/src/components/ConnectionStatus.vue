<template>
  <!-- Only when something is wrong. The first retry is quick, so a short break is not shown -->
  <div
    v-if="reconnectAttempt > 1"
    class="flex items-center gap-2 py-2 border-t border-base-300"
    :class="collapsed ? 'justify-center' : 'px-4'"
    role="status"
    title="Numbers may be out of date until Cowboy is connected again"
  >
    <span class="w-2 h-2 rounded-full shrink-0 bg-warning animate-pulse"></span>
    <span class="text-xs text-warning" :class="{ 'sr-only': collapsed }">Reconnecting…</span>
  </div>
</template>

<script setup lang="ts">
import { useWebSocket } from '../composables/useWebSocket';

defineProps<{ collapsed: boolean }>();

const { reconnectAttempt } = useWebSocket();
</script>
