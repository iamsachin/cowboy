<template>
  <div class="bg-base-200 rounded-lg p-4">
    <div class="flex items-center justify-between mb-3">
      <h2 class="text-lg font-semibold">Top Conversations by {{ sortMode === 'cost' ? 'Cost' : 'Tokens' }}</h2>
      <div class="join">
        <button
          class="join-item btn btn-xs"
          :class="sortMode === 'cost' ? 'btn-primary' : 'btn-ghost'"
          :aria-pressed="sortMode === 'cost'"
          @click="setSortMode('cost')"
        >Cost</button>
        <button
          class="join-item btn btn-xs"
          :class="sortMode === 'tokens' ? 'btn-primary' : 'btn-ghost'"
          :aria-pressed="sortMode === 'tokens'"
          @click="setSortMode('tokens')"
        >Tokens</button>
      </div>
    </div>

    <LoadError v-if="error" what="conversations" @retry="reload" />

    <!-- Loading state -->
    <div v-else-if="loading && rows.length === 0" class="flex justify-center py-6">
      <span class="loading loading-spinner loading-md"></span>
    </div>

    <!-- Empty state -->
    <div v-else-if="rows.length === 0" class="text-center py-6 text-base-content/70">
      No conversations in this period
    </div>

    <!-- Data table -->
    <div v-else class="overflow-x-auto">
      <table class="table table-zebra table-sm">
        <thead>
          <tr>
            <th class="w-12"><span class="sr-only">Rank</span></th>
            <th>Title</th>
            <th>Project</th>
            <th class="text-right">Tokens</th>
            <th class="text-right">Cost</th>
            <th>Date</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(row, index) in rows"
            :key="row.id"
            class="cursor-pointer hover"
            @click="router.push({ name: 'conversation-detail', params: { id: row.id } })"
          >
            <td>
              <span class="badge badge-sm badge-ghost font-bold">
                {{ index + 1 }}
              </span>
            </td>
            <td class="w-full max-w-0">
              <span class="flex items-center gap-2">
                <AccountMark v-if="isCombined" :id="row.account" class="shrink-0" />
                <router-link :to="`/conversations/${row.id}`" class="block truncate hover:underline" @click.stop>
                  {{ cleanTitle(row.title ?? '') || 'Untitled' }}
                </router-link>
              </span>
            </td>
            <td class="whitespace-nowrap"><ProjectLink :name="row.project" /></td>
            <td class="text-right tabular-nums">
              {{ formatTokenCount(row.inputTokens + row.outputTokens) }}
            </td>
            <td class="text-right tabular-nums whitespace-nowrap">{{ row.cost === null ? 'N/A' : formatCost(row.cost) }}</td>
            <td class="whitespace-nowrap">
              {{ formatDay(row.date) }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useAccounts } from '../composables/useAccounts';
import { useDateRange } from '../composables/useDateRange';
import { useLiveFetch } from '../composables/useLiveFetch';
import type { ConversationListResponse } from '../types';
import { cleanTitle } from '../utils/content-sanitizer';
import { formatDay } from '../utils/dates';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import AccountMark from './AccountMark.vue';
import LoadError from './LoadError.vue';
import ProjectLink from './ProjectLink.vue';

type SortMode = 'cost' | 'tokens';
const STORAGE_KEY = 'topConversations:sortMode';

const router = useRouter();
const { isCombined } = useAccounts();
const { dateRange } = useDateRange();

const sortMode = ref<SortMode>((localStorage.getItem(STORAGE_KEY) as SortMode) || 'cost');

function setSortMode(mode: SortMode) {
  sortMode.value = mode;
  localStorage.setItem(STORAGE_KEY, mode);
}

const { data, loading, error, reload } = useLiveFetch<ConversationListResponse>(() => {
  const { from, to } = dateRange.value;
  const sort = sortMode.value === 'tokens' ? 'inputTokens' : 'cost';
  return `/api/analytics/conversations?sort=${sort}&order=desc&limit=3&from=${from}&to=${to}`;
});
const rows = computed(() => data.value?.rows ?? []);
</script>
