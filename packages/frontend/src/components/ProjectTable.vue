<template>
  <div>
    <LoadError v-if="error" what="projects" @retry="$emit('retry')" />
    <div v-else-if="loading || !data" class="flex justify-center items-center h-48">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading"></span>
    </div>
    <p v-else-if="data.length === 0" class="py-12 text-center text-base-content/70 text-sm">No projects in this period</p>
    <div v-else class="overflow-x-auto">
      <table class="table table-sm">
        <thead>
          <tr>
            <th class="w-8"><span class="sr-only">Details</span></th>
            <SortHeader
              v-for="col in columns.slice(0, 1)"
              :key="col.key"
              :label="col.label"
              :right="col.right"
              :active="sortBy === col.key"
              :order="sortOrder"
              @sort="toggleSort(col.key)"
            />
            <th>{{ PERIOD_LABELS[granularity] }}</th>
            <th>Share of cost</th>
            <SortHeader
              v-for="col in columns.slice(1)"
              :key="col.key"
              :label="col.label"
              :right="col.right"
              :active="sortBy === col.key"
              :order="sortOrder"
              @sort="toggleSort(col.key)"
            />
          </tr>
        </thead>
        <tbody>
          <template v-for="row in sortedData" :key="row.project">
            <!-- Main row -->
            <tr
              class="cursor-pointer hover"
              @click="toggleExpand(row.project)"
            >
              <td>
                <button
                  class="btn btn-ghost btn-xs btn-square"
                  :aria-expanded="expanded.has(row.project)"
                  :aria-label="`Details of ${row.project}`"
                  @click.stop="toggleExpand(row.project)"
                >
                  <ChevronRight
                    class="w-4 h-4 transition-transform"
                    :class="expanded.has(row.project) ? 'rotate-90' : ''"
                    aria-hidden="true"
                  />
                </button>
              </td>
              <td class="font-medium"><ProjectLink :name="row.project" /></td>
              <td class="w-24">
                <div class="flex items-end gap-px h-5" aria-hidden="true">
                  <span
                    v-for="(cost, i) in costs.byProject[row.project]"
                    :key="i"
                    class="flex-1 max-w-2 min-h-px rounded-t-xs bg-primary"
                    :style="{ height: `${(cost / Math.max(...costs.byProject[row.project])) * 100 || 0}%` }"
                    :title="`${formatPeriod(costs.periods[i], granularity)}: ${formatCost(cost)}`"
                  ></span>
                </div>
              </td>
              <td class="min-w-28">
                <div class="flex items-center gap-2">
                  <div class="flex-1" aria-hidden="true">
                    <div class="h-2 rounded-full bg-primary" :style="{ width: `max(2px, ${(row.totalCost / largest) * 100}%)` }"></div>
                  </div>
                  <span class="w-9 text-right tabular-nums text-xs text-base-content/70">{{ share(row.totalCost) }}</span>
                </div>
              </td>
              <td class="text-right tabular-nums">{{ formatCost(row.totalCost) }}</td>
              <td class="text-right tabular-nums">{{ row.conversationCount.toLocaleString('en-US') }}</td>
              <td class="text-right tabular-nums" :title="`${row.totalTokens.toLocaleString('en-US')} tokens`">{{ formatTokenCount(row.totalTokens) }}</td>
              <td class="text-right whitespace-nowrap">{{ relativeDate(row.lastActive) }}</td>
            </tr>
            <!-- Expanded detail row -->
            <tr v-if="expanded.has(row.project)">
              <td :colspan="columns.length + 3" class="bg-base-300 p-4">
                <div class="grid grid-cols-1 lg:grid-cols-5 gap-4">
                  <!-- Token breakdown KPIs (4 cols) -->
                  <div class="lg:col-span-4 grid grid-cols-2 md:grid-cols-4 gap-3">
                    <KpiCard
                      title="Input Tokens"
                      :value="formatTokenCount(row.totalInput)"
                      description="Total input tokens"
                      :icon="ArrowDownRight"
                    />
                    <KpiCard
                      title="Output Tokens"
                      :value="formatTokenCount(row.totalOutput)"
                      description="Total output tokens"
                      :icon="ArrowUpRight"
                    />
                    <KpiCard
                      title="Cache Read"
                      :value="formatTokenCount(row.totalCacheRead)"
                      description="Cache read tokens"
                      :icon="Database"
                    />
                    <KpiCard
                      title="Cache Creation"
                      :value="formatTokenCount(row.totalCacheCreation)"
                      description="Cache creation tokens"
                      :icon="HardDrive"
                    />
                  </div>
                  <!-- Model distribution (1 col) -->
                  <div class="lg:col-span-1">
                    <h3 class="text-xs font-semibold uppercase tracking-wide text-base-content/70 mb-2">
                      Models
                    </h3>
                    <div v-if="row.topModels && row.topModels.length > 0" class="flex flex-wrap gap-1">
                      <span
                        v-for="m in row.topModels"
                        :key="m.model"
                        class="badge badge-sm badge-ghost"
                      >
                        {{ m.model }} ({{ m.count }})
                      </span>
                    </div>
                    <span v-else class="text-sm text-base-content/70">No model data</span>
                  </div>
                </div>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import type { Granularity, ProjectStatsRow } from '../types';
import KpiCard from './KpiCard.vue';
import {
  ChevronRight,
  ArrowDownRight,
  ArrowUpRight,
  Database,
  HardDrive,
} from 'lucide-vue-next';
import LoadError from './LoadError.vue';
import ProjectLink from './ProjectLink.vue';
import SortHeader from './SortHeader.vue';
import { formatPeriod, relativeDate } from '../utils/dates';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import type { ProjectCosts } from '../utils/project-costs';

const props = defineProps<{
  data: ProjectStatsRow[] | null;
  costs: ProjectCosts;
  granularity: Granularity;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const columns: { key: string; label: string; right?: boolean }[] = [
  { key: 'project', label: 'Project' },
  { key: 'totalCost', label: 'Cost', right: true },
  { key: 'conversationCount', label: 'Conversations', right: true },
  { key: 'totalTokens', label: 'Total Tokens', right: true },
  { key: 'lastActive', label: 'Last Active', right: true },
];

const PERIOD_LABELS = { daily: 'By day', weekly: 'By week', monthly: 'By month' };

const largest = computed(() => Math.max(1e-9, ...(props.data ?? []).map((p) => p.totalCost)));
// Of everything that was used, hidden projects too
const total = computed(() => Object.values(props.costs.byProject).flat().reduce((a, b) => a + b, 0));

function share(cost: number): string {
  const pct = (cost / total.value) * 100 || 0;
  return pct > 0 && pct < 1 ? '<1%' : `${Math.round(pct)}%`;
}

const expanded = ref<Set<string>>(new Set());
const sortBy = ref<string>('totalCost');
const sortOrder = ref<'asc' | 'desc'>('desc');

function toggleExpand(project: string) {
  const next = new Set(expanded.value);
  if (next.has(project)) {
    next.delete(project);
  } else {
    next.add(project);
  }
  expanded.value = next;
}

function toggleSort(key: string) {
  if (sortBy.value === key) {
    sortOrder.value = sortOrder.value === 'asc' ? 'desc' : 'asc';
  } else {
    sortBy.value = key;
    sortOrder.value = 'desc';
  }
}

const sortedData = computed(() => {
  const arr = [...(props.data ?? [])];
  const dir = sortOrder.value === 'asc' ? 1 : -1;
  const key = sortBy.value;

  arr.sort((a, b) => {
    let va: number | string;
    let vb: number | string;

    if (key === 'project') {
      va = a.project.toLowerCase();
      vb = b.project.toLowerCase();
    } else if (key === 'lastActive') {
      va = a.lastActive;
      vb = b.lastActive;
    } else {
      va = (a as unknown as Record<string, number>)[key] ?? 0;
      vb = (b as unknown as Record<string, number>)[key] ?? 0;
    }

    if (va < vb) return -1 * dir;
    if (va > vb) return 1 * dir;
    return 0;
  });

  return arr;
});

</script>
