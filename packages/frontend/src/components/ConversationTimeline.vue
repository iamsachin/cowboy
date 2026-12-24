<template>
  <div class="px-4 py-2">
    <div class="relative">
      <!-- Vertical line connector -->
      <div class="timeline-connector absolute left-[14px] top-2 bottom-2 w-px bg-base-content/20"></div>
      <!-- Event items -->
      <button
        v-for="(event, idx) in events"
        :key="event.key"
        :data-timeline-key="event.key"
        class="relative w-full flex items-start gap-2 py-1.5 px-1 rounded text-left cursor-pointer hover:bg-base-200 transition-colors"
        :class="{ 'bg-primary/10': event.key === activeKey }"
        :aria-current="event.key === activeKey ? 'location' : undefined"
        :title="event.detail ? `${event.label}\n${event.detail}` : event.label"
        @click="$emit('navigate', event.key, event.turnIndex, event.parentKey)"
      >
        <!-- Icon -->
        <div class="relative z-10 mt-0.5 w-[20px] h-[20px] shrink-0 flex items-center justify-center bg-base-100 rounded-full">
          <component
            :is="iconConfig(event).icon"
            :size="14"
            :class="[
              iconConfig(event).colorClass,
              (event.type === 'subagent' && event.status === 'running') || (isActive && idx === events.length - 1)
                ? 'pulse-icon' : '',
            ]"
          />
        </div>
        <!-- Label -->
        <span class="min-w-0 flex-1">
          <span v-if="event.model" class="block text-xs truncate leading-5 font-mono text-base-content/70">{{ event.model }}</span>
          <!-- Two lines for what the user wrote and for sub-agents: these are what people look for -->
          <span class="text-xs leading-5 break-words" :class="[labelClass(event), event.type === 'assistant-group' ? 'block truncate' : 'line-clamp-2']">{{ event.label }}</span>
          <span v-if="event.detail" class="text-xs leading-5 line-clamp-2 text-base-content/70">{{ event.detail }}</span>
          <time v-if="event.type !== 'assistant-group'" class="block text-[11px] leading-4 text-base-content/70 tabular-nums">{{ formatTime(event.at) }}</time>
        </span>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import {
  User, Bot, Minimize2, Workflow,
  CheckCircle2, XCircle, AlertTriangle, HelpCircle, CirclePause,
} from 'lucide-vue-next';
import { formatTime } from '../utils/content-parser';
import type { TimelineEvent } from '../composables/useTimeline';

defineProps<{
  events: TimelineEvent[];
  activeKey: string | null;
  isActive: boolean;
}>();

defineEmits<{
  navigate: [key: string, turnIndex: number, parentKey?: string];
}>();

function iconConfig(event: TimelineEvent) {
  switch (event.type) {
    case 'user':
      return { icon: User, colorClass: 'text-primary' };
    case 'assistant-group':
      return { icon: Bot, colorClass: 'text-secondary' };
    case 'compaction':
      return { icon: Minimize2, colorClass: 'text-base-content/70' };
    case 'subagent':
      switch (event.status) {
        case 'success':
          return { icon: CheckCircle2, colorClass: 'text-success' };
        case 'error':
          return { icon: XCircle, colorClass: 'text-error' };
        case 'interrupted':
          return { icon: CirclePause, colorClass: 'text-warning' };
        case 'missing':
          return { icon: AlertTriangle, colorClass: 'text-warning' };
        case 'unmatched':
          return { icon: HelpCircle, colorClass: 'text-base-content/70' };
        case 'running':
        default:
          // 'running' OR legacy undefined (defensive: older event shapes)
          return { icon: Workflow, colorClass: 'text-info' };
      }
    case 'subagent-batch':
      return { icon: Workflow, colorClass: 'text-info' };
  }
}

function labelClass(event: TimelineEvent): string {
  switch (event.type) {
    case 'user':
      return 'text-base-content font-medium';
    case 'assistant-group':
      return 'text-base-content/70';
    case 'subagent':
    case 'subagent-batch':
      return 'text-info';
    case 'compaction':
      return 'text-base-content/70 italic';
  }
}
</script>

<style scoped>
.pulse-icon {
  animation: pulse-fade 1.5s ease-in-out infinite;
}

@keyframes pulse-fade {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}

.row-highlight {
  animation: row-enter 2s ease-out;
}

@keyframes row-enter {
  0% { background-color: oklch(0.85 0.1 142 / 0.3); }
  100% { background-color: transparent; }
}
</style>
