<template>
  <th :aria-sort="active ? (order === 'asc' ? 'ascending' : 'descending') : undefined" :class="right ? 'text-right' : ''">
    <button class="inline-flex items-center gap-1 min-h-6 hover:underline" @click="$emit('sort')">
      {{ label }}
      <span v-if="active" class="text-xs" aria-hidden="true">{{ order === 'asc' ? '▲' : '▼' }}</span>
    </button>
  </th>
</template>

<script setup lang="ts">
defineProps<{ label: string; active: boolean; order: 'asc' | 'desc'; right?: boolean }>();
defineEmits<{ sort: [] }>();
</script>
