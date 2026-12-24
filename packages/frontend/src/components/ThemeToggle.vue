<template>
  <div class="join" :class="vertical ? 'join-vertical' : ''" role="group" aria-label="Theme">
    <button
      v-for="option in THEMES"
      :key="option.value"
      class="join-item btn btn-xs"
      :class="[preference === option.value ? 'btn-active' : 'btn-ghost', labels ? '' : 'btn-square']"
      :aria-pressed="preference === option.value"
      :aria-label="`${option.label} theme`"
      :title="`${option.label} theme`"
      @click="setTheme(option.value)"
    >
      <component :is="option.icon" class="w-3.5 h-3.5" aria-hidden="true" />
      <span v-if="labels">{{ option.label }}</span>
    </button>
  </div>
</template>

<script setup lang="ts">
import { Monitor, Moon, Sun } from 'lucide-vue-next';
import { useTheme } from '../composables/useTheme';

defineProps<{
  vertical?: boolean;
  labels?: boolean;
}>();

const { preference, setTheme } = useTheme();

const THEMES = [
  { value: 'system', label: 'System', icon: Monitor },
  { value: 'light', label: 'Light', icon: Sun },
  { value: 'dark', label: 'Dark', icon: Moon },
] as const;
</script>
