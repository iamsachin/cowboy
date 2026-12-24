<template>
  <div class="pb-3.5">
    <button class="block w-full text-left px-4 pt-3 pb-1.5 hover:bg-base-200 transition-colors" @click="$emit('open')">
      <span class="flex items-baseline justify-between gap-2 text-[13px]">
        <span class="flex items-center gap-1.5 min-w-0">
          <AccountMark v-if="isCombined" :id="chat.account" class="shrink-0" />
          <span class="font-semibold truncate">{{ title }}</span>
        </span>
        <span v-if="chat.cost !== null" class="tabular-nums">{{ formatCost(chat.cost) }}</span>
      </span>
      <span class="block mt-0.5 text-xs text-base-content/70 truncate">{{ [chat.project, formatSpan(now - Date.parse(chat.date))].filter(Boolean).join(' · ') }}</span>
    </button>
    <ul class="px-4 text-[12.5px]">
      <li v-for="(line, i) in lines" :key="i" class="flex items-center gap-2 py-1">
        <span class="w-2 shrink-0 grid place-items-center" aria-hidden="true">
          <span v-if="i === 0" class="w-2 h-2 rounded-full" :class="line.waiting ? 'bg-warning' : 'bg-success animate-pulse'"></span>
          <span v-else class="w-1 h-1 rounded-full bg-base-content/50"></span>
        </span>
        <span class="flex-1 min-w-0 flex gap-1.5" :class="{ 'text-base-content/70': i > 0 }">
          <span class="truncate" :title="line.text">{{ line.text }}</span>
          <span v-if="line.failed" class="shrink-0 font-semibold text-error">✕ failed</span>
        </span>
        <span v-if="line.at" class="text-xs text-base-content/70 tabular-nums">{{ age(line.at) }}</span>
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ConversationRow, RunningChat } from '../types/api';
import { useAccounts } from '../composables/useAccounts';
import { formatSpan } from '../utils/dates';
import { formatCost } from '../utils/format-tokens';
import { chatLines } from '../utils/today';
import AccountMark from './AccountMark.vue';

const { isCombined } = useAccounts();
const props = defineProps<{ chat: ConversationRow; title: string; activity?: RunningChat; now: number }>();
defineEmits<{ open: [] }>();

const lines = computed(() => (props.activity ? chatLines(props.activity, props.now) : []));

function age(at: string): string {
  const ms = props.now - Date.parse(at);
  return ms < 60_000 ? 'now' : formatSpan(ms);
}
</script>
