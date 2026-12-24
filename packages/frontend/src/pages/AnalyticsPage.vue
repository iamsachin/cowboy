<template>
  <div class="px-4 pt-2 pb-4 space-y-4">
    <div class="flex items-center justify-between flex-wrap gap-2">
      <div class="flex items-baseline gap-3">
        <h1 class="text-2xl font-bold">Analytics</h1>
        <span v-if="toolStats.updatedAt.value" class="text-xs text-base-content/70">Updated {{ relativeDate(toolStats.updatedAt.value, now) }}</span>
      </div>
      <div class="flex items-center flex-wrap gap-2">
        <select v-if="agents.length > 1 || selectedAgent" v-model="selectedAgent" class="select select-sm w-36" aria-label="Agent">
          <option value="">All agents</option>
          <option v-for="agent in agents" :key="agent" :value="agent">{{ AGENT_LABELS[agent] ?? agent }}</option>
        </select>
        <DateRangeFilter />
        <button class="btn btn-sm" :disabled="exporting" title="One line per conversation, for the dates and agent chosen here" @click="exportCsv">
          <span v-if="exporting" class="loading loading-spinner loading-xs"></span>
          <Download v-else class="w-4 h-4" aria-hidden="true" />
          Export CSV
        </button>
      </div>
    </div>

    <section class="card bg-base-200 rounded-box">
      <div class="card-body">
        <h2 class="card-title text-sm"><Activity class="w-4 h-4" aria-hidden="true" /> Activity in the last six months</h2>
        <ActivityHeatmap
          :data="heatmap.data.value"
          :loading="heatmap.loading.value"
          :error="heatmap.error.value"
          :selected="selectedDay"
          @drill-down="onDrillDown"
          @retry="heatmap.reload"
        />
      </div>
    </section>

    <section class="card bg-base-200 rounded-box">
      <div class="card-body">
        <h2 class="card-title text-sm"><Wrench class="w-4 h-4" aria-hidden="true" /> Tools</h2>
        <ToolStatsTable :data="toolStats.data.value" :loading="toolStats.loading.value" :error="toolStats.error.value" @retry="toolStats.reload" />
      </div>
    </section>

    <section class="card bg-base-200 rounded-box">
      <div class="card-body">
        <h2 class="card-title text-sm"><FolderOpen class="w-4 h-4" aria-hidden="true" /> Projects</h2>
        <ProjectTable :data="listedProjects" :loading="projectStats.loading.value" :error="projectStats.error.value" @retry="projectStats.reload" />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Activity, Download, Wrench, FolderOpen } from 'lucide-vue-next';
import DateRangeFilter from '../components/DateRangeFilter.vue';
import ActivityHeatmap from '../components/ActivityHeatmap.vue';
import ToolStatsTable from '../components/ToolStatsTable.vue';
import ProjectTable from '../components/ProjectTable.vue';
import { useAdvancedAnalytics } from '../composables/useAdvancedAnalytics';
import { useDateRange } from '../composables/useDateRange';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useNow } from '../composables/useNow';
import { useToast } from '../composables/useToast';
import type { ConversationListResponse } from '../types';
import { AGENT_LABELS } from '../utils/agent-constants';
import { API_BASE } from '../utils/api-base';
import { downloadFile } from '../utils/conversation-exporter';
import { conversationsCsv } from '../utils/csv';
import { relativeDate } from '../utils/dates';

const { toolStats, heatmap, projectStats, selectedAgent, query } = useAdvancedAnalytics();
const { preset, customFrom, customTo, dateRange, setPreset, setCustomRange } = useDateRange();
const now = useNow();
const toast = useToast();

const { data: filters } = useLiveFetch<{ agents: string[] }>(() => '/api/analytics/filters?from=2020-01-01');
const agents = computed(() => filters.value?.agents ?? []);

const { hidden } = useHiddenProjects();
const listedProjects = computed(() => projectStats.data.value?.filter((p) => !hidden.value.includes(p.project)) ?? null);

const selectedDay = computed(() => (customFrom.value && customFrom.value === customTo.value ? customFrom.value : null));

function onDrillDown(date: string) {
  if (date === selectedDay.value) setPreset(preset.value); // a second click goes back to the dates before
  else setCustomRange(date, date);
}

const exporting = ref(false);

async function exportCsv() {
  exporting.value = true;
  try {
    const res = await fetch(`${API_BASE}/api/analytics/conversations?${query.value}&kind=all&limit=1000000&sort=date&order=desc`);
    if (!res.ok) throw new Error();
    const { rows }: ConversationListResponse = await res.json();
    await downloadFile(conversationsCsv(rows), `cowboy-${dateRange.value.from}-to-${dateRange.value.to}.csv`);
  } catch {
    toast.error("Couldn't export the CSV file", { label: 'Try again', run: exportCsv });
  } finally {
    exporting.value = false;
  }
}
</script>
