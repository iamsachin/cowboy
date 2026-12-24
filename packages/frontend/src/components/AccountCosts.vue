<template>
  <section class="card bg-base-200 p-4">
    <h2 class="font-semibold text-sm mb-3">Cost by account</h2>
    <LoadError v-if="error" what="costs" @retry="reload" />
    <ul v-else class="space-y-2.5 text-sm">
      <li v-for="row in rows" :key="row.id" class="grid grid-cols-[8rem_1fr_5rem] items-center gap-3">
        <AccountMark :id="row.id" named />
        <span class="h-2 rounded-full bg-base-300" aria-hidden="true">
          <span class="block h-full rounded-full" :style="{ width: `${row.share}%`, background: accountColor(row.id) }"></span>
        </span>
        <span class="text-right tabular-nums">{{ formatCost(row.cost) }}</span>
      </li>
    </ul>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { accountColor, useAccounts } from '../composables/useAccounts';
import { useDateRange } from '../composables/useDateRange';
import { useLiveFetch } from '../composables/useLiveFetch';
import { formatCost } from '../utils/format-tokens';
import AccountMark from './AccountMark.vue';
import LoadError from './LoadError.vue';

const { views } = useAccounts();
const { dateRange } = useDateRange();
const { data, error, reload } = useLiveFetch<{ account: string; cost: number }[]>(
  () => `/api/analytics/account-costs?from=${dateRange.value.from}&to=${dateRange.value.to}`,
);
const rows = computed(() => {
  const costs = new Map((data.value ?? []).map((c) => [c.account, c.cost]));
  const most = Math.max(0.01, ...costs.values());
  return views.value.filter((v) => v.id !== 'all').map(({ id }) => {
    const cost = costs.get(id) ?? 0;
    return { id, cost, share: (cost / most) * 100 };
  });
});
</script>
