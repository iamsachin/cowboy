<template>
  <div
    v-if="subagents.length > 0"
    class="flex items-center gap-2 flex-wrap mb-4"
    data-testid="subagent-overview-strip"
  >
    <!-- Aggregate header: "N sub-agent(s) · 2 ✓ 1 ✗ …" -->
    <span class="text-sm text-base-content/70 flex items-center gap-2">
      <span>{{ aggregate.total }} sub-agent{{ aggregate.total === 1 ? '' : 's' }}</span>
      <template v-if="aggregate.success > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-success">
          <CheckCircle2 class="w-3 h-3" aria-hidden="true" />
          {{ aggregate.success }}
        </span>
      </template>
      <template v-if="aggregate.error > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-error">
          <XCircle class="w-3 h-3" aria-hidden="true" />
          {{ aggregate.error }}
        </span>
      </template>
      <template v-if="aggregate.interrupted > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-warning">
          <CirclePause class="w-3 h-3" aria-hidden="true" />
          {{ aggregate.interrupted }}
        </span>
      </template>
      <template v-if="aggregate.running > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-info">
          <Loader2 class="w-3 h-3 animate-spin" aria-hidden="true" />
          {{ aggregate.running }}
        </span>
      </template>
      <template v-if="aggregate.unmatched > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-base-content/70">
          <HelpCircle class="w-3 h-3" aria-hidden="true" />
          {{ aggregate.unmatched }}
        </span>
      </template>
      <template v-if="aggregate.missing > 0">
        <span class="text-base-content/70">·</span>
        <span class="flex items-center gap-1 text-warning">
          <AlertTriangle class="w-3 h-3" aria-hidden="true" />
          {{ aggregate.missing }}
        </span>
      </template>
    </span>

    <!-- Failed ones first; the rest on request -->
    <button
      v-for="entry in showAll ? subagents : failed"
      :key="entry.toolCallId"
      type="button"
      class="badge h-6 gap-1 text-xs cursor-pointer border"
      :class="chipLook(entry).class"
      :title="entry.description"
      :aria-label="chipAriaLabel(entry)"
      @click="$emit('jump-to', entry.toolCallId)"
    >
      <component
        :is="chipLook(entry).icon"
        class="w-3 h-3 shrink-0"
        :class="{ 'animate-spin': chipLook(entry).spin }"
        aria-hidden="true"
      />
      <span class="truncate max-w-[24ch]">{{ entry.description }}</span>
    </button>
    <button v-if="failed.length < subagents.length" class="btn btn-ghost btn-xs" :aria-expanded="showAll" @click="showAll = !showAll">
      {{ showAll ? 'Show less' : 'Show all' }}
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, type Component } from 'vue';
import {
  CheckCircle2,
  XCircle,
  HelpCircle,
  AlertTriangle,
  Loader2,
  CirclePause,
} from 'lucide-vue-next';
import type {
  SubagentListEntry,
  SubagentListAggregate,
} from '../composables/useSubagentList';

interface Props {
  subagents: SubagentListEntry[];
  aggregate: SubagentListAggregate;
}
const props = defineProps<Props>();

const showAll = ref(false);
const failed = computed(() => props.subagents.filter((s) => s.summaryStatus === 'error'));

defineEmits<{
  (e: 'jump-to', toolCallId: string): void;
}>();

interface ChipLook {
  class: string;
  icon: Component;
  spin?: boolean;
}

function chipLook(entry: SubagentListEntry): ChipLook {
  switch (entry.ghostState) {
    case 'summary':
      if (entry.summaryStatus === 'success') {
        return { class: 'badge-soft badge-success', icon: CheckCircle2 };
      }
      if (entry.summaryStatus === 'interrupted') {
        return { class: 'badge-soft badge-warning', icon: CirclePause };
      }
      return { class: 'badge-soft badge-error', icon: XCircle };
    case 'running':
      return { class: 'badge-soft badge-info', icon: Loader2, spin: true };
    case 'unmatched':
      return { class: 'badge-ghost', icon: HelpCircle };
    case 'missing':
      return { class: 'badge-soft badge-warning', icon: AlertTriangle };
  }
}

function chipAriaLabel(entry: SubagentListEntry): string {
  const statusPart = entry.summaryStatus ? ` ${entry.summaryStatus}` : '';
  return `Jump to sub-agent: ${entry.description} (${entry.ghostState}${statusPart})`;
}
</script>
