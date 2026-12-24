<template>
  <section>
    <UsageLimits v-if="limits.length" :limits="limits" :updatedAt="updatedAt" :now="now">
      <AccountMark :id="account" named />
    </UsageLimits>
    <template v-else-if="usage && checked">
      <h3 class="font-semibold"><AccountMark :id="account" named /></h3>
      <p class="mt-1.5 text-base-content/70">
        <template v-if="open"><span class="font-semibold text-base-content">{{ formatCost(open.cost) }}</span> in this 5-hour window, {{ formatSpan(Date.parse(open.end) - now) }} left (estimate)</template>
        <template v-else>No usage in the last 5 hours</template>
      </p>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useLimits } from '../composables/useLimits';
import { useUsageWindow } from '../composables/useUsageWindow';
import { formatSpan } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import AccountMark from './AccountMark.vue';
import UsageLimits from './UsageLimits.vue';

/** One of several accounts that are shown together. */
const props = defineProps<{ account: string }>();

const { limits, updatedAt, checked } = useLimits(props.account);
const { usage, now } = useUsageWindow(props.account);
const open = computed(() => {
  const window = usage.value?.current;
  return window && Date.parse(window.end) > now.value ? window : null;
});
</script>
