<template>
  <div class="bg-base-200 rounded-lg p-4">
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-lg font-semibold">Top Sub-agent-heavy Conversations</h2>
    </div>

    <LoadError v-if="error" what="sub-agent activity" @retry="reload" />

    <div v-else-if="loading && rows.length === 0" class="flex justify-center py-6">
      <span class="loading loading-spinner loading-md"></span>
    </div>

    <div v-else-if="rows.length === 0" class="text-center py-6 text-base-content/70">
      No sub-agent activity in this period
    </div>

    <div v-else class="overflow-x-auto">
      <table class="table table-zebra table-sm">
        <thead>
          <tr>
            <th class="w-12"><span class="sr-only">Rank</span></th>
            <th>Title</th>
            <th class="text-right">Sub-agents</th>
            <th>Outcomes</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(row, index) in rows"
            :key="row.conversationId"
            class="cursor-pointer hover"
            @click="router.push({ name: 'conversation-detail', params: { id: row.conversationId } })"
          >
            <td>
              <span class="badge badge-sm badge-ghost font-bold">{{ index + 1 }}</span>
            </td>
            <td class="w-full max-w-0">
              <router-link :to="`/conversations/${row.conversationId}`" class="block truncate hover:underline" @click.stop>
                {{ cleanTitle(row.title ?? '') || 'Untitled' }}
              </router-link>
            </td>
            <td class="text-right tabular-nums">{{ row.subagentCount }}</td>
            <td class="whitespace-nowrap text-xs">
              <span v-if="row.successCount > 0" class="text-success mr-2">{{ row.successCount }} ✓</span>
              <span v-if="row.errorCount > 0" class="text-error mr-2">{{ row.errorCount }} ✗</span>
              <span v-if="row.interruptedCount > 0" class="text-warning inline-flex items-center gap-1">{{ row.interruptedCount }} <CirclePause class="w-3 h-3" aria-label="interrupted" /></span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { CirclePause } from 'lucide-vue-next';
import { useDateRange } from '../composables/useDateRange';
import { useLiveFetch } from '../composables/useLiveFetch';
import type { TopSubagentConversationRow } from '../types/api';
import { cleanTitle } from '../utils/content-sanitizer';
import LoadError from './LoadError.vue';

const router = useRouter();
const { dateRange } = useDateRange();

const { data, loading, error, reload } = useLiveFetch<TopSubagentConversationRow[]>(
  () => `/api/analytics/subagents/top-conversations?limit=5&from=${dateRange.value.from}&to=${dateRange.value.to}`,
);
const rows = computed(() => data.value ?? []);
</script>
