import { computed, ref } from 'vue';
import { autoGranularity } from '../types';
import type { ToolStatsRow, HeatmapDay, HourCount, ProjectCostPoint, ProjectStatsRow } from '../types';
import { addDays, localDay } from '../utils/dates';
import { useDateRange } from './useDateRange';
import { useLiveFetch } from './useLiveFetch';
import { useNow } from './useNow';

/** Weeks shown by the activity heatmap: the last six months, whatever dates are chosen. */
export const HEATMAP_WEEKS = 26;

const selectedAgent = ref(''); // module-level: kept while visiting other pages

export function useAdvancedAnalytics() {
  const { dateRange } = useDateRange();
  const now = useNow();
  const agent = computed(() => (selectedAgent.value ? `&agent=${encodeURIComponent(selectedAgent.value)}` : ''));
  const query = computed(() => `from=${dateRange.value.from}&to=${dateRange.value.to}${agent.value}`);
  const granularity = computed(() => autoGranularity(dateRange.value.from, dateRange.value.to));
  const today = computed(() => localDay(new Date(now.value)));

  return {
    selectedAgent,
    query,
    granularity,
    toolStats: useLiveFetch<ToolStatsRow[]>(() => `/api/analytics/tool-stats?${query.value}`),
    projectStats: useLiveFetch<ProjectStatsRow[]>(() => `/api/analytics/project-stats?${query.value}`),
    projectCosts: useLiveFetch<ProjectCostPoint[]>(() => `/api/analytics/project-costs?${query.value}&granularity=${granularity.value}`),
    breaks: useLiveFetch<{ count: number; extra: number }>(() => `/api/analytics/breaks?${query.value}`),
    hours: useLiveFetch<HourCount[]>(() => `/api/analytics/hours?${query.value}`),
    heatmap: useLiveFetch<HeatmapDay[]>(() => {
      const from = localDay(addDays(new Date(`${today.value}T00:00:00`), -HEATMAP_WEEKS * 7));
      return `/api/analytics/heatmap?from=${from}&to=${today.value}${agent.value}`;
    }),
  };
}
