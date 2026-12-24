<template>
  <div class="px-4 pt-2 pb-4 space-y-4">
    <!-- Header row: title left, date filter right -->
    <div class="flex items-center justify-between flex-wrap gap-2" data-tauri-drag-region="deep">
      <h1 class="text-2xl font-bold">Overview</h1>
      <DateRangeFilter />
    </div>

    <div v-if="stats?.unpricedModels.length" role="alert" class="alert alert-warning text-sm">
      <TriangleAlert class="w-4 h-4" aria-hidden="true" />
      <span>Estimated cost is too low: Cowboy has no price for {{ stats.unpricedModels.join(', ') }}. Updating Cowboy may fix this.</span>
    </div>

    <div v-if="overview.error.value" class="card bg-base-200 px-4">
      <LoadError what="the totals" @retry="overview.reload" />
    </div>

    <!-- KPI cards -->
    <div v-else-if="!isEmpty" class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4 lg:max-xl:*:px-4 lg:max-xl:[&_.stat-value]:text-2xl">
      <KpiCard
        title="Total Tokens"
        value="--"
        :raw-value="stats?.totalTokens"
        :formatter="formatTokenCount"
        :full-value="stats ? `${stats.totalTokens.toLocaleString('en-US')} tokens` : undefined"
        :description="dateRangeLabel"
        :icon="Coins"
        :trend="stats?.trends.tokensTrend"
        :trend-label="trendLabel"
      />
      <KpiCard
        title="Estimated Cost"
        value="--"
        :raw-value="stats?.estimatedCost"
        :formatter="formatCost"
        :round-animation="false"
        :description="dateRangeLabel"
        :icon="DollarSign"
        :trend="stats?.trends.costTrend"
        :trend-label="trendLabel"
        lower-is-better
      />
      <KpiCard
        title="Conversations"
        value="--"
        :raw-value="stats?.conversationCount"
        :formatter="formatCount"
        :description="dateRangeLabel"
        :icon="MessageSquare"
        :trend="stats?.trends.conversationsTrend"
        :trend-label="trendLabel"
      />
      <KpiCard
        title="Active Days"
        value="--"
        :raw-value="stats?.activeDays"
        :formatter="formatCount"
        :description="dateRangeLabel"
        :icon="CalendarDays"
        :trend="stats?.trends.activeDaysTrend"
        :trend-label="trendLabel"
      />
    </div>

    <p v-if="stats && !isEmpty" class="text-xs text-base-content/70">
      Tokens and costs are counted on the day they were used, conversations on the day they started.
    </p>

    <!-- Not about the chosen dates, so it stays when they are empty -->
    <UsageWindowCard />
    <AccountCosts v-if="isCombined && !isEmpty" />

    <div v-if="isEmpty" class="card bg-base-200">
      <div class="card-body items-center text-center py-16">
        <template v-if="preset === 'all' && !isCustom">
          <MessageSquare class="w-12 h-12 opacity-30 mb-2" aria-hidden="true" />
          <h2 class="card-title">No conversations yet</h2>
          <p class="text-base-content/70">Start a coding session with Claude Code to see your analytics here.</p>
        </template>
        <template v-else>
          <CalendarDays class="w-12 h-12 opacity-30 mb-2" aria-hidden="true" />
          <h2 class="card-title">No data in this range</h2>
          <button class="btn btn-sm" @click="setPreset('all')">Show all time</button>
        </template>
      </div>
    </div>

    <template v-else>
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <TokenChart v-bind="series" @retry="timeseries.reload" />
        <PeriodBarChart
          v-bind="series"
          :title="`Cost ${per}`"
          what="costs"
          field="cost"
          color="rgba(52, 211, 153, 0.8)"
          :format="formatCost"
          @retry="timeseries.reload"
        />
        <PeriodBarChart
          v-bind="series"
          :title="`Conversations ${per}`"
          what="conversations"
          field="conversationCount"
          color="rgba(96, 165, 250, 0.8)"
          :format="formatCount"
          @retry="timeseries.reload"
        />
        <ModelDistributionChart
          :data="models.data.value"
          :loading="models.loading.value"
          :error="models.error.value"
          @retry="models.reload"
        />
      </div>

      <TopConversationsWidget />
      <TopSubagentConversationsWidget />
      <RecentConversations />
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Coins, DollarSign, MessageSquare, CalendarDays, TriangleAlert } from '@lucide/vue';
import AccountCosts from '../components/AccountCosts.vue';
import UsageWindowCard from '../components/UsageWindowCard.vue';
import KpiCard from '../components/KpiCard.vue';
import DateRangeFilter from '../components/DateRangeFilter.vue';
import TokenChart from '../components/TokenChart.vue';
import PeriodBarChart from '../components/PeriodBarChart.vue';
import ModelDistributionChart from '../components/ModelDistributionChart.vue';
import TopConversationsWidget from '../components/TopConversationsWidget.vue';
import TopSubagentConversationsWidget from '../components/TopSubagentConversationsWidget.vue';
import RecentConversations from '../components/RecentConversations.vue';
import LoadError from '../components/LoadError.vue';
import { useAccounts } from '../composables/useAccounts';
import { useDateRange } from '../composables/useDateRange';
import { useAnalytics } from '../composables/useAnalytics';
import { formatDayRange, periodsBetween } from '../utils/dates';
import { formatCost, formatTokenCount } from '../utils/format-tokens';

const { preset, isCustom, customFrom, customTo, setPreset } = useDateRange();
const { overview, timeseries, models, granularity } = useAnalytics();

const { isCombined } = useAccounts();
const stats = overview.data;
const isEmpty = computed(() => stats.value?.conversationCount === 0 && stats.value.totalTokens === 0);
// Weeks without any use have no row, but belong in the charts
const points = computed(() => {
  const used = timeseries.data.value;
  if (!used?.length) return used;
  const byPeriod = new Map(used.map((p) => [p.period, p]));
  return periodsBetween(used[0].period, used[used.length - 1].period, granularity.value).map((period) =>
    byPeriod.get(period) ?? { period, inputTokens: 0, outputTokens: 0, cacheReadTokens: 0, cacheCreationTokens: 0, cost: 0, conversationCount: 0 });
});

const series = computed(() => ({
  data: points.value,
  granularity: granularity.value,
  loading: timeseries.loading.value,
  error: timeseries.error.value,
}));
const per = computed(() => ({ daily: 'per day', weekly: 'per week', monthly: 'per month' })[granularity.value]);

const formatCount = (n: number) => Math.round(n).toLocaleString('en-US');

const dateRangeLabel = computed(() => {
  if (isCustom.value) return formatDayRange(customFrom.value!, customTo.value!);
  return { today: 'Today', '7d': 'Last 7 days', '30d': 'Last 30 days', all: 'All time' }[preset.value];
});

const trendLabel = computed(() => {
  if (isCustom.value) return 'vs prior period';
  return { today: 'vs yesterday', '7d': 'vs prior 7d', '30d': 'vs prior 30d', all: '' }[preset.value];
});
</script>
