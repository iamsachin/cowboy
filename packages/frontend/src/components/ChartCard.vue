<template>
  <section class="card bg-base-200 rounded-box">
    <div class="card-body">
      <h2 class="card-title text-sm">{{ title }}</h2>
      <div v-if="loading" class="flex justify-center items-center h-48">
        <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
      </div>
      <LoadError v-else-if="error" :what="what" @retry="$emit('retry')" />
      <div v-else-if="empty" class="flex justify-center items-center h-48">
        <span class="text-base-content/70 text-sm">No data in this period</span>
      </div>
      <slot v-else />
    </div>
  </section>
</template>

<script setup lang="ts">
import LoadError from './LoadError.vue';

defineProps<{
  title: string;
  /** Completes "Couldn't load …" */
  what: string;
  loading: boolean;
  error: string | null;
  empty: boolean;
}>();
defineEmits<{ retry: [] }>();
</script>
