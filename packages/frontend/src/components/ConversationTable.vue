<template>
  <div>
    <!-- Table -->
    <div class="overflow-x-auto relative">
      <!-- Loading overlay for subsequent fetches -->
      <div
        v-if="loading && data"
        class="absolute inset-0 bg-base-200/60 z-10 flex items-center justify-center"
      >
        <span class="loading loading-spinner loading-md"></span>
      </div>

      <table class="table table-zebra table-pin-rows table-sm">
        <thead>
          <tr>
            <th
              v-for="col in columns"
              :key="col.field"
              class="cursor-pointer select-none hover:bg-base-300"
              @click="$emit('sort', col.field)"
            >
              <div class="flex items-center gap-1">
                <span>{{ col.label }}</span>
                <span v-if="sortField === col.field" class="text-xs opacity-70">
                  {{ sortOrder === 'asc' ? '\u25B2' : '\u25BC' }}
                </span>
              </div>
            </th>
          </tr>
        </thead>
        <tbody :class="{ 'opacity-50 pointer-events-none': loading && data }">
          <!-- Loading state (first load) -->
          <tr v-if="loading && !data">
            <td :colspan="columns.length" class="text-center py-8">
              <span class="loading loading-spinner loading-md"></span>
            </td>
          </tr>

          <!-- Empty state -->
          <tr v-else-if="!data || data.rows.length === 0">
            <td :colspan="columns.length" class="text-center py-8 text-base-content/50">
              <template v-if="searchQuery">
                No results for '{{ searchQuery }}'
              </template>
              <template v-else>
                No conversations found
              </template>
            </td>
          </tr>

          <!-- Data rows -->
          <template v-else v-for="row in displayRows" :key="row.id">
            <tr
              class="cursor-pointer hover"
              :class="{
                'row-highlight': newIds.has(row.id),
                'sub-row': row._isChild,
              }"
              @click="navigateToDetail(row.id)"
            >
              <td :class="row._isChild ? 'pl-8' : 'pl-4'">
                <div class="max-w-[11rem] 2xl:max-w-[16rem] flex items-center gap-1.5">
                  <span
                    v-if="('isActive' in row) && row.isActive"
                    class="pulse-dot shrink-0"
                    title="Running"
                  ></span>
                  <BotIcon
                    v-if="row._isChild"
                    class="w-3.5 h-3.5 text-base-content/30 shrink-0"
                    title="Subagent"
                  />
                  <div class="min-w-0">
                    <div class="truncate">{{ cleanTitle(row.title ?? '') || '--' }}</div>
                    <div
                      v-if="searchQuery && 'snippet' in row && row.snippet"
                      class="text-xs text-base-content/60 truncate mt-0.5"
                      v-html="sanitizeSnippet(row.snippet as string)"
                    ></div>
                  </div>
                  <div
                    v-if="row.hasCompaction"
                    class="tooltip tooltip-top shrink-0"
                    data-tip="Context was compacted"
                  >
                    <Scissors class="w-3 h-3 text-amber-400" />
                  </div>
                </div>
              </td>
              <td class="whitespace-nowrap">
                {{ formatDate(row.date) }}
              </td>
              <td>
                <AgentBadge v-if="!row._isChild" :agent="row.agent" />
              </td>
              <td>
                <div v-if="!row._isChild" class="max-w-[6rem] 2xl:max-w-[12rem] truncate" :title="row.project ?? ''">
                  {{ row.project ?? '--' }}
                </div>
              </td>
              <td>
                <div class="max-w-[7rem] 2xl:max-w-[12rem] truncate" :title="row.model ?? ''">
                  {{ row.model ?? '--' }}
                </div>
              </td>
              <td class="text-right font-mono">
                {{ formatTokens(row.inputTokens + row.outputTokens) }}
                <span v-if="row._childrenTokens" class="block text-base-content/40 text-xs">(+{{ formatTokens(row._childrenTokens) }})</span>
              </td>
              <td class="whitespace-nowrap">
                <template v-if="row.cost !== null">
                  <span class="text-primary font-mono">{{ formatCost(row.cost) }}</span>
                  <span v-if="row.savings !== null && row.savings > 0" class="block text-success text-xs">
                    saved {{ formatCost(row.savings) }}
                  </span>
                </template>
                <span v-else class="text-base-content/40" title="Unknown model">N/A</span>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>

    <!-- Pagination footer -->
    <div
      v-if="data && data.total > 0"
      class="flex items-center gap-4 mt-3 text-sm flex-wrap"
    >
      <div class="join">
        <button
          class="join-item btn btn-sm"
          :disabled="page <= 1"
          @click="$emit('page', page - 1)"
        >
          &laquo;
        </button>
        <button
          v-for="p in visiblePages"
          :key="p"
          class="join-item btn btn-sm"
          :class="{ 'btn-active': p === page }"
          @click="$emit('page', p)"
        >
          {{ p }}
        </button>
        <button
          class="join-item btn btn-sm"
          :disabled="page >= totalPages"
          @click="$emit('page', page + 1)"
        >
          &raquo;
        </button>
      </div>
      <span class="text-base-content/60">
        Showing {{ rangeStart }}-{{ rangeEnd }} of {{ data.total }} conversations
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import DOMPurify from 'dompurify';
import { Scissors, Bot as BotIcon } from 'lucide-vue-next';
import AgentBadge from './AgentBadge.vue';
import { formatCost } from '../utils/format-tokens';
import { cleanTitle } from '../utils/content-sanitizer';
import type { ConversationRow } from '../types';
import type { BrowserResponse } from '../composables/useConversationBrowser';

const props = defineProps<{
  data: BrowserResponse | null;
  loading: boolean;
  page: number;
  sortField: string;
  sortOrder: 'asc' | 'desc';
  newIds: Set<string>;
  searchQuery?: string;
}>();

defineEmits<{
  sort: [field: string];
  page: [page: number];
}>();

const router = useRouter();

const displayRows = computed(() => {
  if (!props.data) return [];
  const result: Array<ConversationRow & { _isChild?: boolean; _childrenTokens?: number }> = [];
  for (const row of props.data.rows) {
    const childrenTokens = row.children
      ? row.children.reduce((sum, c) => sum + c.inputTokens + c.outputTokens, 0)
      : 0;
    result.push({ ...row, _childrenTokens: childrenTokens || undefined });
    if (row.children) {
      for (const child of row.children) {
        result.push({ ...child, _isChild: true });
      }
    }
  }
  return result;
});

const columns = [
  { field: 'title', label: 'Title' },
  { field: 'date', label: 'Date' },
  { field: 'agent', label: 'Agent' },
  { field: 'project', label: 'Project' },
  { field: 'model', label: 'Model' },
  { field: 'inputTokens', label: 'Tokens' },
  { field: 'cost', label: 'Cost' },
];

const tokenFormatter = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });

function formatDate(dateStr: string): string {
  const d = new Date(dateStr);
  const year = d.getFullYear();
  const month = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}

function formatTokens(n: number): string {
  return tokenFormatter.format(n);
}

function sanitizeSnippet(html: string): string {
  return DOMPurify.sanitize(html, { ALLOWED_TAGS: ['mark'] });
}

function navigateToDetail(id: string): void {
  router.push({ name: 'conversation-detail', params: { id } });
}

const totalPages = computed(() => {
  if (!props.data) return 1;
  return Math.max(1, Math.ceil(props.data.total / props.data.limit));
});

const rangeStart = computed(() => {
  if (!props.data) return 0;
  return (props.data.page - 1) * props.data.limit + 1;
});

const rangeEnd = computed(() => {
  if (!props.data) return 0;
  return Math.min(props.data.page * props.data.limit, props.data.total);
});

const visiblePages = computed(() => {
  const total = totalPages.value;
  const current = props.page;
  const maxVisible = 5;

  if (total <= maxVisible) {
    return Array.from({ length: total }, (_, i) => i + 1);
  }

  // Center current page in window
  let start = Math.max(1, current - Math.floor(maxVisible / 2));
  let end = start + maxVisible - 1;

  if (end > total) {
    end = total;
    start = Math.max(1, end - maxVisible + 1);
  }

  return Array.from({ length: end - start + 1 }, (_, i) => start + i);
});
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

.row-highlight {
  animation: row-enter 2s ease-out;
}
@keyframes row-enter {
  0% { background-color: oklch(0.85 0.1 142 / 0.3); }
  100% { background-color: transparent; }
}
</style>
