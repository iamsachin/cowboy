<template>
  <div v-if="subagents.length > 0" class="mb-4" data-testid="subagent-overview-strip">
   <div class="flex items-center gap-2 flex-wrap">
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

    <!-- Failed ones are always named; the table has them all -->
    <button
      v-for="entry in showAll ? [] : failed"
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
    <button class="btn btn-ghost btn-xs" :aria-expanded="showAll" @click="showAll = !showAll">
      {{ showAll ? 'Hide list' : 'Show all' }}
    </button>
   </div>

    <div v-if="showAll" class="mt-2 bg-base-200 rounded-lg p-2">
      <table class="table table-xs">
        <thead>
          <tr>
            <th>Sub-agent</th>
            <th>Result</th>
            <th class="text-right">Time</th>
            <th class="text-right">Cost</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="entry in sorted" :key="entry.toolCallId" class="cursor-pointer hover:bg-base-300" @click="$emit('jump-to', entry.toolCallId)">
            <td class="break-words"><button class="text-left cursor-pointer hover:underline">{{ entry.description }}</button></td>
            <td class="whitespace-nowrap">
              <span class="inline-flex items-center gap-1" :class="chipLook(entry).text">
                <component :is="chipLook(entry).icon" class="w-3 h-3 shrink-0" :class="{ 'animate-spin': chipLook(entry).spin }" aria-hidden="true" />
                {{ chipLook(entry).label }}
              </span>
            </td>
            <td class="text-right whitespace-nowrap tabular-nums">{{ entry.durationMs == null ? '–' : formatMs(entry.durationMs) }}</td>
            <td class="text-right whitespace-nowrap tabular-nums">{{ costOf(entry) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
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
import { formatCost } from '../utils/format-tokens';
import { formatMs } from '../utils/turn-helpers';
import type {
  SubagentListEntry,
  SubagentListAggregate,
} from '../composables/useSubagentList';

interface Props {
  subagents: SubagentListEntry[];
  aggregate: SubagentListAggregate;
  /** By the sub-agent's conversation id. */
  costs?: Record<string, number>;
}
const props = defineProps<Props>();

const showAll = ref(false);
const failed = computed(() => props.subagents.filter((s) => s.summaryStatus === 'error'));
// Failed first, then interrupted; the others keep their order
const rank = (s: SubagentListEntry) => (s.summaryStatus === 'error' ? 0 : s.summaryStatus === 'interrupted' ? 1 : 2);
const sorted = computed(() => [...props.subagents].sort((a, b) => rank(a) - rank(b)));

function costOf(entry: SubagentListEntry): string {
  const cost = entry.conversationId ? props.costs?.[entry.conversationId] : undefined;
  return cost == null ? '–' : formatCost(cost);
}

defineEmits<{
  (e: 'jump-to', toolCallId: string): void;
}>();

interface ChipLook {
  class: string;
  /** Result in the table: colour and word. */
  text: string;
  label: string;
  icon: Component;
  spin?: boolean;
}

function chipLook(entry: SubagentListEntry): ChipLook {
  switch (entry.ghostState) {
    case 'summary':
      if (entry.summaryStatus === 'success') {
        return { class: 'badge-soft badge-success', text: 'text-success', label: 'Done', icon: CheckCircle2 };
      }
      if (entry.summaryStatus === 'interrupted') {
        return { class: 'badge-soft badge-warning', text: 'text-warning', label: 'Interrupted', icon: CirclePause };
      }
      return { class: 'badge-soft badge-error', text: 'text-error', label: 'Failed', icon: XCircle };
    case 'running':
      return { class: 'badge-soft badge-info', text: 'text-info', label: 'Running', icon: Loader2, spin: true };
    case 'unmatched':
      return { class: 'badge-ghost', text: 'text-base-content/70', label: 'Not found', icon: HelpCircle };
    case 'missing':
      return { class: 'badge-soft badge-warning', text: 'text-warning', label: 'Log missing', icon: AlertTriangle };
  }
}

function chipAriaLabel(entry: SubagentListEntry): string {
  const statusPart = entry.summaryStatus ? ` ${entry.summaryStatus}` : '';
  return `Jump to sub-agent: ${entry.description} (${entry.ghostState}${statusPart})`;
}
</script>
