<template>
  <div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 py-3">
    <div class="flex-1 min-w-48">
      <h3 class="text-sm font-medium">{{ title }}</h3>
      <div class="text-xs text-base-content/70"><slot name="description">{{ description }}</slot></div>
    </div>
    <slot />
  </div>
</template>

<script setup lang="ts">
defineProps<{ title: string; description?: string }>();
</script>
