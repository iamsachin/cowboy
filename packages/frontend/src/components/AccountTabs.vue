<template>
  <div
    v-if="views.length > 1"
    class="flex gap-0.5 p-[3px] rounded-lg bg-base-300"
    :class="collapsed ? 'flex-col mx-auto w-12' : 'mx-2'"
    role="group"
    aria-label="Account"
  >
    <button
      v-for="v in views"
      :key="v.id"
      class="flex-1 min-w-0 min-h-7 px-1 grid place-items-center rounded-md text-xs transition-colors"
      :class="v.id === current?.id ? 'bg-primary text-primary-content font-semibold' : 'hover:bg-base-content/10'"
      :aria-pressed="v.id === current?.id"
      :aria-label="v.name"
      :title="`${v.name} (⇧⌘A for the next)`"
      @click="show(v.id)"
    >
      <AccountMark v-if="short" :id="v.id" />
      <span v-else class="truncate max-w-full">{{ label(v) }}</span>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useAccounts, type AccountView } from '../composables/useAccounts';
import AccountMark from './AccountMark.vue';

const props = defineProps<{ collapsed: boolean }>();

const { views, current, show } = useAccounts();
const label = (v: AccountView) => (v.id === 'all' ? 'All' : v.name);
/** Letters only where the names don't fit */
const short = computed(() => props.collapsed || views.value.length > 3 || views.value.map(label).join('').length > 19);
</script>
