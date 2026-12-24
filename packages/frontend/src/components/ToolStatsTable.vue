<template>
  <LoadError v-if="error" what="tools" @retry="$emit('retry')" />
  <div v-else-if="loading || !data" class="flex justify-center items-center h-48">
    <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
  </div>
  <p v-else-if="data.length === 0" class="py-12 text-center text-base-content/70 text-sm">No tool calls in this period</p>
  <div v-else>
    <div class="overflow-x-auto">
      <table class="table table-sm">
        <thead>
          <tr>
            <SortHeader label="Tool" :active="sortBy === 'name'" :order="sortOrder" @sort="toggleSort('name')" />
            <SortHeader label="Calls" :active="sortBy === 'total'" :order="sortOrder" @sort="toggleSort('total')" />
            <SortHeader label="Failed" right :active="sortBy === 'failure'" :order="sortOrder" @sort="toggleSort('failure')" />
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in visibleRows" :key="row.key">
            <td class="min-w-48 max-w-48" :class="{ 'pl-9': row.child }">
              <button
                v-if="row.tool.tools.length > 0"
                class="flex items-center gap-1 min-h-6 cursor-pointer max-w-full"
                :aria-expanded="open.has(row.tool.name)"
                @click="toggleGroup(row.tool.name)"
              >
                <ChevronRight class="w-3.5 h-3.5 shrink-0 transition-transform" :class="{ 'rotate-90': open.has(row.tool.name) }" aria-hidden="true" />
                <span class="truncate" :title="row.tool.name">{{ row.tool.name }}</span>
                <span class="shrink-0 text-xs text-base-content/70">{{ row.tool.tools.length }} tool{{ row.tool.tools.length === 1 ? '' : 's' }}</span>
              </button>
              <span v-else class="block truncate" :class="{ 'pl-[1.125rem]': !row.child }" :title="row.tool.name">{{ row.tool.name }}</span>
            </td>
            <td class="w-full">
              <div class="flex items-center gap-3">
                <span class="w-12 text-right tabular-nums">{{ row.tool.total.toLocaleString('en-US') }}</span>
                <div class="flex-1 min-w-10" aria-hidden="true">
                  <div class="h-2 rounded-full bg-primary" :style="{ width: `max(2px, ${(row.tool.total / largest) * 100}%)` }"></div>
                </div>
              </div>
            </td>
            <td class="text-right tabular-nums whitespace-nowrap">
              <span v-if="row.tool.failure > 0" :class="oftenFails(row.tool) ? 'badge badge-sm badge-soft badge-error' : 'text-base-content/70'">{{ row.tool.failure.toLocaleString('en-US') }} ({{ failedShare(row.tool) }})</span>
              <span v-else class="text-base-content/70">0</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <button v-if="groups.length > TOP" class="btn btn-sm btn-ghost mt-2" :aria-expanded="showAll" @click="showAll = !showAll">
      {{ showAll ? `Show the top ${TOP}` : `Show all ${groups.length} tools` }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { ChevronRight } from 'lucide-vue-next';
import type { ToolStatsRow } from '../types';
import { groupTools, type ToolGroup } from '../utils/tool-groups';
import LoadError from './LoadError.vue';
import SortHeader from './SortHeader.vue';

const props = defineProps<{
  data: ToolStatsRow[] | null;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const TOP = 10;
type SortKey = 'name' | 'total' | 'failure';

const showAll = ref(false);
const open = reactive(new Set<string>());
const sortBy = ref<SortKey>('total');
const sortOrder = ref<'asc' | 'desc'>('desc');

function toggleSort(key: SortKey) {
  if (sortBy.value === key) {
    sortOrder.value = sortOrder.value === 'asc' ? 'desc' : 'asc';
  } else {
    sortBy.value = key;
    sortOrder.value = key === 'name' ? 'asc' : 'desc';
  }
}

function toggleGroup(name: string) {
  if (!open.delete(name)) open.add(name);
}

const groups = computed(() => groupTools(props.data ?? []));
const largest = computed(() => Math.max(1, ...groups.value.map((g) => g.total)));

const visibleRows = computed(() => {
  const key = sortBy.value;
  const dir = sortOrder.value === 'asc' ? 1 : -1;
  // The ten most used, then sorted as asked
  const byUse = [...groups.value].sort((a, b) => b.total - a.total);
  const shown = (showAll.value ? byUse : byUse.slice(0, TOP)).sort((a, b) =>
    dir * (key === 'name' ? a.name.localeCompare(b.name) : a[key] - b[key]));
  return shown.flatMap((tool) => [
    { key: tool.name, tool, child: false },
    ...(open.has(tool.name) ? tool.tools.map((t) => ({ key: `${tool.name}/${t.name}`, tool: t, child: true })) : []),
  ]);
});

// Every tool fails now and then; only these stand out
const oftenFails = (tool: ToolGroup) => tool.failure / tool.total >= 0.05;

function failedShare(tool: ToolGroup): string {
  const pct = (tool.failure / tool.total) * 100;
  return pct < 1 ? '<1%' : `${Math.round(pct)}%`;
}
</script>
