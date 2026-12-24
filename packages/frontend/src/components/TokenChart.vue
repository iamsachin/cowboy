<template>
  <ChartCard title="Token Usage Over Time" what="tokens" :loading="loading" :error="error" :empty="!data?.length" @retry="$emit('retry')">
    <!-- Two scales: cached tokens are often a hundred times the rest and would flatten it -->
    <div v-for="chart in charts" :key="chart.title">
      <h3 class="text-xs text-base-content/70">{{ chart.title }} · up to {{ formatTokenCount(chart.max) }} {{ PER[granularity] }}</h3>
      <div class="h-36">
        <Line :data="chart.data" :options="options" :aria-label="chart.title" />
      </div>
    </div>
  </ChartCard>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Line } from 'vue-chartjs';
import {
  Chart as ChartJS,
  CategoryScale,
  LinearScale,
  PointElement,
  LineElement,
  Filler,
  Tooltip,
  Legend,
} from 'chart.js';
import type { Granularity, TimeSeriesPoint } from '../types';
import { getChartThemeColors } from '../utils/chart-theme';
import { formatPeriod } from '../utils/dates';
import { formatTokenCount } from '../utils/format-tokens';
import ChartCard from './ChartCard.vue';

ChartJS.register(CategoryScale, LinearScale, PointElement, LineElement, Filler, Tooltip, Legend);

const props = defineProps<{
  data: TimeSeriesPoint[] | null;
  granularity: Granularity;
  loading: boolean;
  error: string | null;
}>();
defineEmits<{ retry: [] }>();

const PER: Record<Granularity, string> = { daily: 'a day', weekly: 'a week', monthly: 'a month' };

type Series = { label: string; key: 'inputTokens' | 'outputTokens' | 'cacheReadTokens' | 'cacheCreationTokens'; border: string; fill: string };

function build(title: string, series: Series[]) {
  const points = props.data ?? [];
  return {
    title,
    max: Math.max(0, ...points.map((p) => series.reduce((sum, s) => sum + p[s.key], 0))),
    data: {
      labels: points.map((p) => formatPeriod(p.period, props.granularity)),
      datasets: series.map((s) => ({
        label: s.label,
        data: points.map((p) => p[s.key]),
        borderColor: s.border,
        backgroundColor: s.fill,
        borderWidth: 1.5,
        fill: true,
        cubicInterpolationMode: 'monotone' as const, // never below zero beside an empty period
        pointRadius: 2,
      })),
    },
  };
}

const charts = computed(() => {
  const c = getChartThemeColors();
  return [
    build('Input and output', [
      { label: 'Input', key: 'inputTokens', border: c.inputBorder, fill: c.inputFill },
      { label: 'Output', key: 'outputTokens', border: c.outputBorder, fill: c.outputFill },
    ]),
    build('Cached', [
      { label: 'Cache read', key: 'cacheReadTokens', border: 'rgba(52, 211, 153, 0.8)', fill: 'rgba(52, 211, 153, 0.3)' },
      { label: 'Cache write', key: 'cacheCreationTokens', border: 'rgba(251, 191, 36, 0.8)', fill: 'rgba(251, 191, 36, 0.3)' },
    ]),
  ];
});

const options = computed(() => {
  const c = getChartThemeColors();
  return {
    responsive: true,
    animation: false as const,
    maintainAspectRatio: false,
    interaction: { mode: 'index' as const, intersect: false },
    scales: {
      x: { grid: { color: c.grid }, ticks: { color: c.text, maxRotation: 0, font: { size: 10 } } },
      y: {
        stacked: true,
        grid: { color: c.grid },
        ticks: { color: c.text, maxTicksLimit: 4, callback: (v: number | string) => formatTokenCount(Number(v)) },
      },
    },
    plugins: {
      legend: { labels: { color: c.text, boxWidth: 12, font: { size: 11 }, usePointStyle: true, pointStyle: 'circle' } },
      tooltip: {
        usePointStyle: true,
        callbacks: {
          label: (ctx: { dataset: { label?: string }; parsed: { y: number | null } }) =>
            `${ctx.dataset.label}: ${(ctx.parsed.y ?? 0).toLocaleString('en-US')}`,
        },
      },
    },
  };
});
</script>
