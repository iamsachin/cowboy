<template>
  <div class="card bg-base-200">
    <LoadError v-if="error && !usage" class="px-4" what="usage" @retry="reload" />
    <div v-else-if="!usage || !checked" class="flex justify-center py-10">
      <span class="loading loading-spinner loading-md" role="status" aria-label="Loading usage"></span>
    </div>
    <div v-else class="card-body p-4 grid grid-cols-1 lg:grid-cols-2 gap-6">
      <!-- Claude's own limits, or an estimate of the 5-hour window without them -->
      <div v-if="isCombined" class="space-y-4 text-sm">
        <h2 class="font-semibold">Limits</h2>
        <AccountUsage v-for="v in accountsShown" :key="v.id" :account="v.id" />
      </div>
      <div v-else-if="limits.length" class="space-y-3">
        <UsageLimits class="text-sm" :limits="limits" :updatedAt="updatedAt" :now="now" />
        <p class="text-xs text-base-content/70">
          <template v-if="usage.current">{{ formatCost(usage.current.cost) }} at API prices since {{ shortTime(usage.current.start) }}. </template>
          <template v-if="usage.peakCost">Highest 5 hours in the last 30 days: {{ formatCost(usage.peakCost) }}.</template>
        </p>
      </div>
      <section v-else class="space-y-2">
        <h2 class="font-semibold text-sm">Current 5-hour window</h2>
        <template v-if="usage.current">
          <p><span class="text-2xl font-bold">{{ formatCost(usage.current.cost) }}</span> so far</p>
          <progress
            class="progress progress-info w-full"
            aria-label="Time used in this window"
            :value="elapsedMs"
            :max="WINDOW_MS"
          ></progress>
          <p class="text-sm">{{ formatSpan(elapsedMs) }} used / {{ formatSpan(WINDOW_MS - elapsedMs) }} left</p>
          <p class="text-xs text-base-content/70">
            {{ formatTokenCount(usage.current.tokens) }} tokens.
            <template v-if="usage.peakCost">Highest in the last 30 days: {{ formatCost(usage.peakCost) }}.</template>
          </p>
        </template>
        <p v-else class="text-sm text-base-content/70">No usage in the last 5 hours.</p>
        <p class="text-xs text-base-content/70">Estimated from your logs at API prices. Claude's own limit may reset at a different time.</p>
      </section>

      <!-- Monthly budget -->
      <section class="space-y-2">
        <div class="flex items-center justify-between gap-2">
          <h2 class="font-semibold text-sm">This month<span v-if="views.length > 1" class="font-normal text-base-content/70">, all accounts</span></h2>
          <form v-if="editing" class="flex items-center gap-2 text-sm" @submit.prevent="saveBudget">
            <label for="monthly-budget">Budget $</label>
            <input
              id="monthly-budget"
              ref="inputRef"
              v-model="draft"
              type="number"
              min="0"
              step="any"
              class="input input-sm w-24"
              @keydown.escape="editing = false"
            />
            <button class="btn btn-sm btn-primary">Save</button>
          </form>
          <button v-else class="btn btn-sm" @click="editBudget">{{ budget > 0 ? 'Change budget' : 'Set a budget' }}</button>
        </div>
        <p>
          <span class="text-2xl font-bold">{{ formatCost(usage.monthCost) }}</span>
          <template v-if="budget > 0"> of {{ formatCost(budget) }}</template>
          <template v-else> so far</template>
        </p>
        <template v-if="budget > 0">
          <progress
            class="progress w-full"
            :class="over ? 'progress-error' : usage.monthCost >= budget * 0.8 ? 'progress-warning' : 'progress-success'"
            aria-label="Monthly budget used"
            :value="usage.monthCost"
            :max="budget"
          ></progress>
          <p class="text-sm" :class="over ? 'text-error' : ''">
            {{ over ? `${formatCost(usage.monthCost - budget)} over budget` : `${formatCost(budget - usage.monthCost)} left` }}
          </p>
          <p class="text-xs text-base-content/70">Cowboy notifies you at 80% and at 100%.</p>
        </template>
        <p v-if="pace !== null" class="text-sm">On pace for {{ formatCost(pace) }} this month.</p>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, nextTick } from 'vue';
import { monthPace, useBudget, useUsageWindow, WINDOW_MS } from '../composables/useUsageWindow';
import { formatCost, formatTokenCount } from '../utils/format-tokens';
import { formatSpan, shortTime } from '../utils/dates';
import { useAccounts } from '../composables/useAccounts';
import { useLimits } from '../composables/useLimits';
import AccountUsage from './AccountUsage.vue';
import LoadError from './LoadError.vue';
import UsageLimits from './UsageLimits.vue';

const { usage, error, reload, now } = useUsageWindow();
const { limits, updatedAt, checked } = useLimits();
const { views, isCombined } = useAccounts();
const accountsShown = computed(() => views.value.filter((v) => v.id !== 'all'));
const budget = useBudget();

const over = computed(() => budget.value > 0 && (usage.value?.monthCost ?? 0) > budget.value);
const pace = computed(() => (usage.value?.monthCost ? monthPace(usage.value.monthCost, new Date(now.value)) : null));
const elapsedMs = computed(() => {
  const start = usage.value?.current?.start;
  return start ? Math.min(WINDOW_MS, Math.max(0, now.value - Date.parse(start))) : 0;
});

const editing = ref(false);
const draft = ref<number | string>('');
const inputRef = ref<HTMLInputElement | null>(null);

async function editBudget() {
  draft.value = budget.value || '';
  editing.value = true;
  await nextTick();
  inputRef.value?.focus();
}

function saveBudget() {
  budget.value = Math.max(0, Number(draft.value) || 0); // empty removes the budget
  editing.value = false;
}
</script>
