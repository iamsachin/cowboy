<template>
  <div class="px-4 pt-2 pb-4 space-y-4">
    <div class="flex items-center justify-between flex-wrap gap-2" data-tauri-drag-region="deep">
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

    <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <ProjectCostChart
        :title="`Cost per ${PERIOD[granularity]}, by project`"
        :costs="costs"
        :granularity="granularity"
        :loading="projectCosts.loading.value"
        :error="projectCosts.error.value"
        @retry="projectCosts.reload"
      />
      <HourGrid :data="hours.data.value" :loading="hours.loading.value" :error="hours.error.value" @retry="hours.reload" />
    </div>

    <section class="card bg-base-200 rounded-box">
      <div class="card-body">
        <h2 class="card-title text-sm">Projects</h2>
        <ProjectTable
          :data="listedProjects"
          :costs="costs"
          :granularity="granularity"
          :loading="projectStats.loading.value"
          :error="projectStats.error.value"
          @retry="projectStats.reload"
        />
      </div>
    </section>

    <div class="grid grid-cols-1 lg:grid-cols-2 gap-4 items-start">
      <section class="card bg-base-200 rounded-box min-w-0">
        <div class="card-body">
          <h2 class="card-title text-sm">Tools</h2>
          <ToolStatsTable :data="toolStats.data.value" :loading="toolStats.loading.value" :error="toolStats.error.value" @retry="toolStats.reload" />
        </div>
      </section>

      <div class="grid grid-cols-1 gap-4 min-w-0">
        <section class="card bg-base-200 rounded-box min-w-0">
          <div class="card-body">
            <h2 class="card-title text-sm">Activity in the last six months</h2>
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
        <div class="grid grid-cols-2 gap-4">
          <template v-if="busiest?.date">
            <KpiCard title="Busiest day" :value="formatDay(busiest.date)" :description="`${plural(busiest.count, 'conversation')}, in six months`" :icon="CalendarDays" />
            <KpiCard title="Days with work" :value="String(heatmap.data.value!.length)" description="in the last six months" :icon="CalendarDays" />
          </template>
          <template v-if="topTool">
            <KpiCard title="Most used tool" :value="topTool.name" :full-value="topTool.name" :description="plural(topTool.total, 'call')" :icon="Wrench" />
            <KpiCard title="Failed calls" :value="failed.share" :description="`${failed.count.toLocaleString('en-US')} of ${failed.total.toLocaleString('en-US')}`" :icon="Wrench" />
          </template>
          <KpiCard
            v-if="breaks.data.value"
            class="col-span-2"
            title="Extra cost of long breaks"
            :value="formatCost(breaks.data.value.extra)"
            :description="breaks.data.value.count ? `${plural(breaks.data.value.count, 'time')}, Claude had to read a large conversation again` : 'Claude never had to read a large conversation again'"
            :icon="Hourglass"
          />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { CalendarDays, Download, Hourglass, Wrench } from '@lucide/vue';
import DateRangeFilter from '../components/DateRangeFilter.vue';
import ActivityHeatmap from '../components/ActivityHeatmap.vue';
import HourGrid from '../components/HourGrid.vue';
import KpiCard from '../components/KpiCard.vue';
import ProjectCostChart from '../components/ProjectCostChart.vue';
import ToolStatsTable from '../components/ToolStatsTable.vue';
import ProjectTable from '../components/ProjectTable.vue';
import { useAdvancedAnalytics } from '../composables/useAdvancedAnalytics';
import { useDateRange } from '../composables/useDateRange';
import { useHiddenProjects } from '../composables/useHiddenProjects';
import { withAccount } from '../composables/useAccounts';
import { useLiveFetch } from '../composables/useLiveFetch';
import { useNow } from '../composables/useNow';
import { useToast } from '../composables/useToast';
import type { ConversationListResponse } from '../types';
import { AGENT_LABELS } from '../utils/agent-constants';
import { API_BASE } from '../utils/api-base';
import { downloadFile } from '../utils/conversation-exporter';
import { conversationsCsv } from '../utils/csv';
import { formatDay, relativeDate } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import { groupProjectCosts } from '../utils/project-costs';
import { groupTools } from '../utils/tool-groups';

const { breaks, toolStats, heatmap, hours, projectStats, projectCosts, granularity, selectedAgent, query } = useAdvancedAnalytics();
const { preset, customFrom, customTo, dateRange, setPreset, setCustomRange } = useDateRange();
const now = useNow();
const toast = useToast();

const { data: filters } = useLiveFetch<{ agents: string[] }>(() => '/api/analytics/filters?from=2020-01-01');
const agents = computed(() => filters.value?.agents ?? []);

const { hidden } = useHiddenProjects();
const listedProjects = computed(() => projectStats.data.value?.filter((p) => !hidden.value.includes(p.project)) ?? null);

const PERIOD = { daily: 'day', weekly: 'week', monthly: 'month' };
const costs = computed(() => groupProjectCosts(projectCosts.data.value ?? [], granularity.value, hidden.value, 3));

const plural = (n: number, word: string) => `${n.toLocaleString('en-US')} ${word}${n === 1 ? '' : 's'}`;
const busiest = computed(() => heatmap.data.value?.reduce((a, b) => (b.count >= a.count ? b : a), { date: '', count: 0 }));
const topTool = computed(() => groupTools(toolStats.data.value ?? []).sort((a, b) => b.total - a.total)[0]);
const failed = computed(() => {
  const rows = toolStats.data.value ?? [];
  const count = rows.reduce((n, t) => n + t.failure, 0);
  const total = rows.reduce((n, t) => n + t.total, 0);
  const pct = (count / total) * 100;
  return { count, total, share: pct > 0 && pct < 1 ? '<1%' : `${Math.round(pct)}%` };
});

const selectedDay = computed(() => (customFrom.value && customFrom.value === customTo.value ? customFrom.value : null));

function onDrillDown(date: string) {
  if (date === selectedDay.value) setPreset(preset.value); // a second click goes back to the dates before
  else setCustomRange(date, date);
}

const exporting = ref(false);

async function exportCsv() {
  exporting.value = true;
  try {
    const res = await fetch(API_BASE + withAccount(`/api/analytics/conversations?${query.value}&kind=all&limit=1000000&sort=date&order=desc`));
    if (!res.ok) throw new Error();
    const { rows }: ConversationListResponse = await res.json();
    await downloadFile(conversationsCsv(rows), `cowboy-${dateRange.value.from}-to-${dateRange.value.to}.csv`);
  } catch {
    toast.error("Couldn't export the CSV file", 'No file was saved.', { label: 'Try again', run: exportCsv });
  } finally {
    exporting.value = false;
  }
}
</script>
