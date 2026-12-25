<template>
  <div>
    <p class="px-2 text-xs text-base-content/70">
      <strong class="block text-lg leading-tight font-bold text-base-content">~{{ formatTokenCount(total) }} tokens</strong>
      from these files, at the start of every conversation in {{ project }}
    </p>
    <div v-if="total > 0" class="flex gap-0.5 h-3 mx-2 my-3 rounded-full overflow-hidden" aria-hidden="true">
      <span v-for="step in steps.filter((s) => s.tokens > 0)" :key="step.id" class="min-w-0.5" :style="{ flex: step.tokens, background: COLORS[step.group] }"></span>
    </div>

    <ul>
      <li v-for="step in steps" :key="step.id">
        <button
          class="w-full grid grid-cols-[0.625rem_minmax(0,1fr)_auto] items-center gap-2 p-2 rounded-lg text-left text-sm transition-colors hover:bg-base-content/10"
          :class="{ 'bg-base-content/10': step.id === selected }"
          :aria-current="step.id === selected ? 'true' : undefined"
          :title="step.id === 'skills' ? undefined : step.id"
          @click="$emit('select', step.id)"
        >
          <span class="w-2.5 h-2.5 rounded-xs" :style="{ background: COLORS[step.group] }" aria-hidden="true"></span>
          <span>
            <span class="wrap-anywhere">{{ step.title }}</span>
            <span v-if="isUnsaved(step.id)" class="status status-warning ml-1.5" role="img" aria-label="Not saved yet" title="Not saved yet"></span>
            <span class="block text-xs text-base-content/70">{{ step.note }}</span>
          </span>
          <span class="text-xs text-base-content/70 tabular-nums">{{ step.tokens ? formatTokenCount(step.tokens) : '–' }}</span>
        </button>
        <slot v-if="step.group === 'memory'" name="memory" />
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { formatTokenCount } from '../utils/format-tokens';
import type { Step, StepGroup } from '../utils/context';

const props = defineProps<{
  steps: Step[];
  project: string;
  /** The id of the open step */
  selected: string | null;
  isUnsaved: (path: string) => boolean;
}>();
defineEmits<{ select: [id: string] }>();

const total = computed(() => props.steps.reduce((sum, s) => sum + s.tokens, 0));

const COLORS: Record<StepGroup, string> = {
  all: 'var(--chart-output-border)',
  project: 'var(--chart-input-border)',
  memory: 'var(--chart-project-3)',
  skills: 'var(--chart-project-2)',
};
</script>
