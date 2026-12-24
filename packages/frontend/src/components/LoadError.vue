<template>
  <div role="alert" class="flex flex-wrap items-center gap-x-3 gap-y-1 py-3 text-sm">
    <TriangleAlert class="w-4 h-4 text-error shrink-0" aria-hidden="true" />
    <span>Couldn't load {{ what }}.</span>
    <button class="btn btn-xs" @click="$emit('retry')">Try again</button>
  </div>
</template>

<script setup lang="ts">
import { TriangleAlert } from 'lucide-vue-next';

defineProps<{ what: string }>();
defineEmits<{ retry: [] }>();
</script>
