import { computed } from 'vue';
import { autoGranularity } from '../types';
import type { OverviewStats, TimeSeriesPoint, ModelDistributionEntry } from '../types';
import { useDateRange } from './useDateRange';
import { useLiveFetch } from './useLiveFetch';

/** The three data sets of the Overview page, each loading and failing on its own. */
export function useAnalytics() {
  const { dateRange } = useDateRange();
  const range = computed(() => `from=${dateRange.value.from}&to=${dateRange.value.to}`);
  const granularity = computed(() => autoGranularity(dateRange.value.from, dateRange.value.to));

  return {
    granularity,
    overview: useLiveFetch<OverviewStats>(() => `/api/analytics/overview?${range.value}`),
    timeseries: useLiveFetch<TimeSeriesPoint[]>(() => `/api/analytics/timeseries?${range.value}&granularity=${granularity.value}`),
    models: useLiveFetch<ModelDistributionEntry[]>(() => `/api/analytics/model-distribution?${range.value}`),
  };
}
