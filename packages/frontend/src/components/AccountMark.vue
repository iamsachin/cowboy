<template>
  <span v-if="account" class="inline-flex items-center gap-1.5 min-w-0" :title="named ? undefined : account.name">
    <span
      class="w-[18px] h-[18px] shrink-0 grid place-items-center rounded-md text-[10px] font-bold"
      :class="combined ? 'bg-base-300 text-base-content border border-base-content/40' : 'text-white'"
      :style="combined ? undefined : { background: accountColor(account.id) }"
      :role="named ? undefined : 'img'"
      :aria-label="named ? undefined : account.name"
      :aria-hidden="named"
    >{{ combined ? '∑' : [...account.name][0].toUpperCase() }}</span>
    <span v-if="named" class="truncate">{{ account.name }}</span>
  </span>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { accountColor, useAccounts } from '../composables/useAccounts';

const props = defineProps<{ id: string | null | undefined; named?: boolean }>();

const { list } = useAccounts();
const account = computed(() => list.value.find((v) => v.id === props.id));
const combined = computed(() => props.id === 'all');
</script>
