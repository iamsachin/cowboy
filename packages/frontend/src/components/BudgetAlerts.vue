<template></template>

<script setup lang="ts">
import { watch } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { dueBudgetAlert, useBudget, useUsageWindow } from '../composables/useUsageWindow';
import { formatCost } from '../utils/format-tokens';
import { localDay } from '../utils/dates';

const STORAGE_KEY = 'budget-alert-sent';
const { usage } = useUsageWindow();
const budget = useBudget();

watch([usage, budget], async () => {
  if (!usage.value || !isTauri()) return;
  const month = localDay(new Date()).slice(0, 7);
  const cost = usage.value.monthCost;
  const previous = localStorage.getItem(STORAGE_KEY);
  const level = dueBudgetAlert(cost, budget.value, month, previous);
  if (!level) return;
  localStorage.setItem(STORAGE_KEY, `${month}:${level}`); // before sending, so a second update can't send it twice
  try {
    await invoke('notify', {
      title: level === 100 ? 'Monthly budget reached' : '80% of your monthly budget used',
      body: `${formatCost(cost)} of ${formatCost(budget.value)} this month`,
    });
  } catch {
    localStorage.setItem(STORAGE_KEY, previous ?? '');
  }
});
</script>
