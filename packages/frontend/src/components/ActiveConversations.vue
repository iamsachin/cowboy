<template>
  <div v-if="!collapsed && (active.length > 0 || error)" class="px-4 py-3 border-t border-base-300">
    <h2 class="text-xs text-base-content/70 font-medium mb-2 flex items-center gap-1.5">
      <span v-if="active.length > 0" class="pulse-dot shrink-0" aria-hidden="true"></span>Running now
    </h2>
    <LoadError v-if="error && active.length === 0" what="running conversations" @retry="reload" />
    <div class="space-y-0.5">
      <router-link
        v-for="conv in active.slice(0, 5)"
        :key="conv.id"
        :to="`/conversations/${conv.id}`"
        class="block text-xs py-1 px-2 rounded hover:bg-base-300 transition-colors"
      >
        <span class="flex items-center gap-1.5">
          <AccountMark v-if="isCombined" :id="conv.account" class="shrink-0" />
          <span class="truncate">{{ cleanTitle(conv.title ?? '') || 'Untitled' }}</span>
        </span>
        <span class="block truncate text-base-content/70">
          {{ [conv.project, formatSpan(now - Date.parse(conv.date))].filter(Boolean).join(' · ') }}
        </span>
      </router-link>
      <div v-if="active.length > 5" class="text-xs text-base-content/70 px-2 pt-1">
        +{{ active.length - 5 }} more
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useAccounts } from '../composables/useAccounts';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useNow } from '../composables/useNow';
import type { ConversationListResponse } from '../types';
import { cleanTitle } from '../utils/content-sanitizer';
import { formatSpan } from '../utils/dates';
import AccountMark from './AccountMark.vue';
import LoadError from './LoadError.vue';

defineProps<{
  collapsed: boolean;
}>();

const now = useNow();
const { isCombined } = useAccounts();
const { data, error, reload } = useLiveFetch<ConversationListResponse>(
  () => '/api/analytics/conversations?from=2020-01-01&limit=50&sort=updated&order=desc',
);
const active = computed(() => (data.value?.rows ?? []).filter((r) => r.isActive));
</script>

<style scoped>
.pulse-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background-color: oklch(0.72 0.19 142);
  animation: pulse-fade 1.5s ease-in-out infinite;
}

@keyframes pulse-fade {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}
</style>
