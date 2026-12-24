<template>
  <ul class="space-y-1">
    <li v-for="name in hidden" :key="name" class="flex items-center justify-between gap-3 text-sm">
      <ProjectLink :name="name" class="truncate" />
      <button class="btn btn-xs" :aria-label="`Show ${name} in lists again`" @click="$emit('show', name)">Show again</button>
    </li>
  </ul>
</template>

<script setup lang="ts">
import ProjectLink from './ProjectLink.vue';

defineProps<{ hidden: string[] }>();
defineEmits<{ show: [project: string] }>();
</script>
