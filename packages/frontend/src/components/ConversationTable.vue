<template>
  <div>
    <div class="overflow-x-auto relative">
      <!-- Loading overlay for subsequent fetches -->
      <div
        v-if="loading && data"
        class="absolute inset-0 bg-base-200/60 z-10 flex items-center justify-center"
      >
        <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
      </div>

      <LoadError v-if="error" what="conversations" @retry="$emit('retry')" />
      <!-- Fixed widths: the title takes everything the other columns leave -->
      <table v-else class="table table-zebra table-pin-rows table-sm table-fixed min-w-[50rem]">
        <colgroup>
          <col class="w-10" />
          <col />
          <col class="w-24" />
          <col v-if="showAgent" class="w-32" />
          <col v-if="isCombined" class="w-32" />
          <col class="w-36" />
          <col class="w-36" />
          <col class="w-24" />
          <col class="w-32" />
        </colgroup>
        <thead>
          <tr>
            <th><span class="sr-only">Star</span></th>
            <template v-for="col in columns" :key="col.field">
            <th v-if="col.field === 'account'">Account</th>
            <SortHeader
              v-else
              :label="col.label"
              :right="col.right"
              :active="sortField === col.field"
              :order="sortOrder"
              @sort="$emit('sort', col.field)"
            />
            </template>
          </tr>
        </thead>
        <tbody :class="{ 'opacity-50 pointer-events-none': loading && data }">
          <!-- Loading state (first load) -->
          <tr v-if="loading && !data">
            <td :colspan="columns.length + 1" class="text-center py-8">
              <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
            </td>
          </tr>

          <!-- Empty state -->
          <tr v-else-if="!data || data.rows.length === 0">
            <td :colspan="columns.length + 1" class="text-center py-8 text-base-content/70">
              {{ searchQuery ? `No results for '${searchQuery}'` : 'No conversations found' }}
            </td>
          </tr>

          <!-- Data rows -->
          <template v-else v-for="row in displayRows" :key="row.id">
            <tr
              class="cursor-pointer hover"
              :class="{ 'row-highlight': newIds.has(row.id), 'sub-row': row._isChild }"
              @click="router.push(`/conversations/${row.id}`)"
            >
              <td class="pr-0">
                <StarButton v-if="!row._isChild" :id="row.id" :starred="row.starred ?? false" />
              </td>
              <td :class="{ 'pl-8': row._isChild }">
                <div class="flex items-center gap-1.5">
                  <span v-if="row.isActive" class="pulse-dot shrink-0" role="img" aria-label="Running" title="Running"></span>
                  <BotIcon v-if="row._isChild" class="w-3.5 h-3.5 shrink-0" aria-label="Sub-agent" />
                  <router-link :to="`/conversations/${row.id}`" class="truncate hover:underline" :title="cleanTitle(row.title ?? '')" @click.stop>
                    {{ cleanTitle(row.title ?? '') || 'Untitled' }}
                  </router-link>
                  <Scissors v-if="row.hasCompaction" class="w-3 h-3 shrink-0 text-base-content/70" aria-label="Context was compacted" />
                </div>
                <div
                  v-if="searchQuery && 'snippet' in row && row.snippet"
                  class="text-xs text-base-content/70 truncate mt-0.5"
                  v-html="sanitizeSnippet(row.snippet as string)"
                ></div>
                <template v-if="'files' in row">
                  <div v-for="f in (row.files as FileChange[]).slice(0, 2)" :key="f.path" class="flex items-center gap-1 text-xs mt-0.5" :title="`Changed ${f.path}`">
                    <Pencil class="w-3 h-3 shrink-0 text-base-content/70" aria-label="Changed" />
                    <span class="truncate font-medium">{{ f.path.split('/').pop() }}</span>
                    <span class="shrink-0 text-base-content/70">{{ f.edits }} edit{{ f.edits === 1 ? '' : 's' }}</span>
                    <span class="shrink-0 tabular-nums"><span class="text-success">+{{ f.added }}</span> <span class="text-error">−{{ f.removed }}</span></span>
                    <!-- Only gets the room that is left -->
                    <span class="flex-1 min-w-0 truncate text-base-content/70">{{ shortFolder(f.path, row.project) }}</span>
                  </div>
                  <div v-if="(row.files as FileChange[]).length > 2" class="text-xs text-base-content/70 mt-0.5">and {{ (row.files as FileChange[]).length - 2 }} more</div>
                </template>
                <button
                  v-if="row.children?.length"
                  class="flex items-center gap-1 min-h-6 text-xs text-base-content/70 hover:underline"
                  :aria-expanded="expandedRows.has(row.id)"
                  @click.stop="toggleChildren(row.id)"
                >
                  <ChevronRight class="w-3 h-3 transition-transform" :class="{ 'rotate-90': expandedRows.has(row.id) }" aria-hidden="true" />
                  {{ row.children.length }} sub-agent{{ row.children.length === 1 ? '' : 's' }}
                </button>
              </td>
              <td class="whitespace-nowrap">{{ formatDay(row.date) }}</td>
              <td v-if="showAgent"><AgentBadge v-if="!row._isChild" :agent="row.agent" /></td>
              <td v-if="isCombined"><AccountMark v-if="!row._isChild" :id="row.account" named class="max-w-full" /></td>
              <td class="truncate"><ProjectLink v-if="!row._isChild" :name="row.project" /></td>
              <td class="truncate" :title="row.model ?? ''">{{ row.model ?? 'Unknown' }}</td>
              <td class="text-right tabular-nums" :title="`${(row.inputTokens + row.outputTokens).toLocaleString('en-US')} tokens`">
                {{ formatTokenCount(row.inputTokens + row.outputTokens) }}
                <span v-if="row._childrenTokens" class="block text-base-content/70 text-xs" title="Used by its sub-agents">+{{ formatTokenCount(row._childrenTokens) }}</span>
              </td>
              <td class="text-right tabular-nums whitespace-nowrap">
                <template v-if="row.cost !== null">
                  {{ formatCost(row.cost) }}
                  <span v-if="row.savings !== null && row.savings > 0" class="block text-success text-xs">
                    saved {{ formatCost(row.savings) }}
                  </span>
                </template>
                <span v-else class="text-base-content/70" title="Unknown model">N/A</span>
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
      <nav v-if="totalPages > 1" class="join" aria-label="Pages">
        <button class="join-item btn btn-sm" :disabled="page <= 1" aria-label="Previous page" @click="$emit('page', page - 1)">&laquo;</button>
        <button
          v-for="p in visiblePages"
          :key="p"
          class="join-item btn btn-sm"
          :class="{ 'btn-primary': p === page }"
          :aria-current="p === page ? 'page' : undefined"
          :aria-label="`Page ${p}`"
          @click="$emit('page', p)"
        >
          {{ p }}
        </button>
        <button class="join-item btn btn-sm" :disabled="page >= totalPages" aria-label="Next page" @click="$emit('page', page + 1)">&raquo;</button>
      </nav>
      <span class="text-base-content/70">
        Showing {{ rangeStart }}–{{ rangeEnd }} of {{ data.total.toLocaleString('en-US') }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import DOMPurify from 'dompurify';
import { ChevronRight, Pencil, Scissors, Bot as BotIcon } from '@lucide/vue';
import AccountMark from './AccountMark.vue';
import AgentBadge from './AgentBadge.vue';
import LoadError from './LoadError.vue';
import ProjectLink from './ProjectLink.vue';
import SortHeader from './SortHeader.vue';
import StarButton from './StarButton.vue';
import { useAccounts } from '../composables/useAccounts';
import { formatDay } from '../utils/dates';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import { cleanTitle } from '../utils/content-sanitizer';
import { shortFolder } from '../utils/turn-helpers';
import type { ConversationRow, FileChange } from '../types';
import type { BrowserResponse } from '../composables/useConversationBrowser';

const props = defineProps<{
  data: BrowserResponse | null;
  loading: boolean;
  error: string | null;
  page: number;
  sortField: string;
  sortOrder: 'asc' | 'desc';
  newIds: Set<string>;
  searchQuery?: string;
  showAgent: boolean;
  /** Ids of the rows whose sub-agents are shown. */
  expandedRows: Set<string>;
}>();

defineEmits<{
  sort: [field: string];
  page: [page: number];
  retry: [];
}>();

const router = useRouter();
const { isCombined } = useAccounts();

const displayRows = computed(() => {
  if (!props.data) return [];
  const result: Array<ConversationRow & { _isChild?: boolean; _childrenTokens?: number }> = [];
  for (const row of props.data.rows) {
    const childrenTokens = row.children
      ? row.children.reduce((sum, c) => sum + c.inputTokens + c.outputTokens, 0)
      : 0;
    result.push({ ...row, _childrenTokens: childrenTokens || undefined });
    if (row.children && props.expandedRows.has(row.id)) {
      for (const child of row.children) {
        result.push({ ...child, _isChild: true });
      }
    }
  }
  return result;
});

function toggleChildren(id: string): void {
  if (!props.expandedRows.delete(id)) props.expandedRows.add(id);
}

const columns = computed(() => [
  { field: 'title', label: 'Title' },
  { field: 'date', label: 'Date' },
  ...(props.showAgent ? [{ field: 'agent', label: 'Agent' }] : []),
  ...(isCombined.value ? [{ field: 'account', label: 'Account' }] : []),
  { field: 'project', label: 'Project' },
  { field: 'model', label: 'Model' },
  { field: 'inputTokens', label: 'Tokens', right: true },
  { field: 'cost', label: 'Cost', right: true },
] as { field: string; label: string; right?: boolean }[]);

function sanitizeSnippet(html: string): string {
  return DOMPurify.sanitize(html, { ALLOWED_TAGS: ['mark'] });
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
