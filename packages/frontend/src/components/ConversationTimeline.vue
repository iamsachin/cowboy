<template>
  <div class="py-2.5 pr-2.5 pl-1">
    <div class="relative">
      <!-- The rail, behind the middle of the dots -->
      <div class="absolute left-[50px] top-3 bottom-3 w-px bg-base-content/20" aria-hidden="true"></div>
      <button
        v-for="(event, idx) in events"
        :key="event.key"
        :data-timeline-key="event.key"
        class="relative w-full grid grid-cols-[36px_15px_minmax(0,1fr)_auto] gap-x-1.5 py-1 pr-1.5 rounded-lg text-left text-xs leading-[18px] cursor-pointer hover:bg-base-200 transition-colors"
        :class="{ 'bg-primary/15': event.key === activeKey, 'mt-2.5': event.type === 'user' && idx > 0 }"
        :aria-current="event.key === activeKey ? 'location' : undefined"
        :title="tooltip(event)"
        @click="$emit('navigate', event.key, event.turnIndex, event.parentKey)"
      >
        <time v-if="event.type === 'user'" :datetime="event.at" class="col-start-1 text-right text-[11px] text-base-content/70 tabular-nums whitespace-nowrap">{{ shortTime(event.at) }}</time>
        <span class="col-start-2 h-[18px] flex items-center justify-center">
          <span class="rounded-full bg-base-100 p-0.5" :class="{ 'pulse-icon': event.status === 'running' || (isActive && idx === events.length - 1) }">
            <component :is="icon(event)!.is" v-if="icon(event)" :size="13" :class="icon(event)!.color" aria-hidden="true" />
            <span v-else class="block rounded-full" :class="event.type === 'user' ? 'size-[9px] bg-primary' : 'size-[5px] bg-base-content/60'"></span>
          </span>
        </span>
        <span class="col-start-3 min-w-0">
          <span v-if="event.type === 'user'" class="sr-only">You: </span>
          <span v-if="event.model" class="block truncate font-mono text-[11px] text-base-content/70">{{ event.model }}</span>
          <span
            class="break-words"
            :class="[
              event.type === 'user' ? 'font-semibold' : 'text-base-content/70',
              event.type === 'assistant-group' || event.type === 'subagent' ? 'block truncate' : 'line-clamp-2',
            ]"
          >{{ event.label }}</span>
        </span>
        <span v-if="event.failed" class="col-start-4 self-end h-[18px] flex items-center">
          <span class="rounded-full bg-error/15 px-1.5 text-[11px] leading-4 text-error whitespace-nowrap">{{ event.failed }} failed</span>
        </span>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { Minimize2, Workflow, CheckCircle2, XCircle, AlertTriangle, HelpCircle, CirclePause } from 'lucide-vue-next';
import type { TimelineEvent } from '../composables/useTimeline';
import { shortTime } from '../utils/dates';

defineProps<{
  events: TimelineEvent[];
  activeKey: string | null;
  isActive: boolean;
}>();

defineEmits<{
  navigate: [key: string, turnIndex: number, parentKey?: string];
}>();

const STATUS_ICONS = {
  success: { is: CheckCircle2, color: 'text-success' },
  error: { is: XCircle, color: 'text-error' },
  interrupted: { is: CirclePause, color: 'text-warning' },
  missing: { is: AlertTriangle, color: 'text-warning' },
  unmatched: { is: HelpCircle, color: 'text-base-content/70' },
  running: { is: Workflow, color: 'text-info' },
};

/** Messages and answers are plain dots; only sub-agents and compactions need an icon. */
function icon(event: TimelineEvent) {
  if (event.type === 'compaction') return { is: Minimize2, color: 'text-base-content/70' };
  if (event.type === 'subagent' || event.type === 'subagent-batch') return STATUS_ICONS[event.status ?? 'running'];
  return null;
}

const tooltip = (event: TimelineEvent) =>
  [event.label, event.detail, new Date(event.at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })].filter(Boolean).join('\n');
</script>

<style scoped>
.pulse-icon {
  animation: pulse-fade 1.5s ease-in-out infinite;
}

@keyframes pulse-fade {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}
</style>
