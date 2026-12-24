<template>
  <!-- IMPR-7: Three-state ghost card for missing/unmatched/running -->
  <!-- 'missing': link exists but child JSONL/summary is gone -->
  <div
    v-if="ghostState === 'missing'"
    class="border border-dashed border-warning/60 rounded-lg p-3"
  >
    <div class="flex items-center gap-2 text-xs text-warning">
      <AlertTriangle class="w-4 h-4 shrink-0" />
      <span class="flex-1">Subagent file missing on disk</span>
    </div>
    <router-link
      v-if="toolCall.subagentConversationId"
      :to="'/conversations/' + toolCall.subagentConversationId"
      class="flex items-center gap-1 text-xs text-info hover:underline mt-2 pl-6"
    >
      Open sub-agent conversation
      <ExternalLink class="w-3 h-3" />
    </router-link>
  </div>

  <!-- 'unmatched': linker ran, found nothing -->
  <div
    v-else-if="ghostState === 'unmatched'"
    class="border border-dashed border-base-300 rounded-lg p-3"
  >
    <div class="flex items-center gap-2 text-xs text-base-content/70">
      <HelpCircle class="w-4 h-4 shrink-0" />
      <span class="flex-1">Unmatched sub-agent</span>
    </div>
    <div class="text-xs text-base-content/70 pl-6 mt-1 italic">
      No agentId in output and no matching description
    </div>
  </div>

  <!-- 'running': linker has not yet visited this tool_call -->
  <div
    v-else-if="ghostState === 'running'"
    class="border border-dashed border-info/40 rounded-lg p-3"
  >
    <div class="flex items-center gap-2 text-xs text-info">
      <Loader2
        class="w-4 h-4 shrink-0"
        :class="{ 'animate-spin': isActive }"
      />
      <span class="flex-1">{{ runningLabel }}</span>
      <span v-if="runningElapsed" class="text-base-content/70">{{ runningElapsed }}</span>
    </div>
  </div>

  <!-- 'summary': rich card (existing template unchanged) -->
  <div
    v-else
    class="border rounded-lg overflow-hidden"
    :class="statusLook.card"
  >
    <!-- Collapsed: always visible summary -->
    <div
      class="cursor-pointer select-none p-3 space-y-1"
      role="button"
      tabindex="0"
      :aria-expanded="expanded"
      @click="expanded = !expanded"
      @keydown.enter.prevent="expanded = !expanded"
      @keydown.space.prevent="expanded = !expanded"
    >
      <div class="flex items-start gap-2 text-xs">
        <ChevronRight
          class="w-3.5 h-3.5 mt-px shrink-0 transition-transform"
          :class="{ 'rotate-90': expanded }"
        />
        <Bot class="w-4 h-4 shrink-0 text-info" />
        <span class="font-medium flex-1 min-w-0 break-words">{{ cardTitle }}</span>
        <span
          v-if="confidenceDotClass"
          class="inline-block w-2 h-2 mt-1 rounded-full shrink-0"
          :class="confidenceDotClass"
          :title="`Match confidence: ${summary?.matchConfidence}`"
        ></span>
      </div>
      <div class="flex flex-wrap items-center gap-x-2 text-xs text-base-content/70 pl-[22px]">
        <span class="flex items-center gap-1" :class="statusLook.text">
          <component :is="statusLook.icon" class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
          {{ statusLook.label }}
        </span>
        <span v-if="formattedDuration">{{ formattedDuration }}</span>
        <span v-if="formattedCost">{{ formattedCost }}</span>
        <!-- Succeeded all the same, so this is not an error -->
        <span v-if="summary?.lastError && !isError">A step failed on the way</span>
      </div>

      <!-- Row 2: Tool breakdown -->
      <div v-if="toolBreakdownText" class="text-xs text-base-content/70 pl-6">
        {{ toolBreakdownText }}
      </div>

      <!-- Row 3: Error (conditional) -->
      <div
        v-if="summary?.lastError && isError"
        class="text-xs text-error pl-6 truncate"
        :title="summary?.lastError ?? ''"
      >
        {{ summary?.lastError }}
      </div>

      <!-- Row 4: Confidence hint (conditional) -->
      <div v-if="confidenceHint" class="text-xs text-base-content/70 pl-6 italic">
        {{ confidenceHint }}
      </div>
    </div>

    <!-- Level 1 Expanded: Dashboard + Execution Trace -->
    <div v-if="expanded" class="border-t border-base-300 px-3 pb-3 pt-2 space-y-3">

      <!-- Dashboard: metadata grid -->
      <div class="grid grid-cols-2 gap-x-4 gap-y-1 text-xs p-3 bg-base-100/50 rounded-lg">
        <span class="text-base-content/70">Type</span>
        <span>
          <span class="badge badge-xs" :class="typeBadgeClass">{{ subagentType }}</span>
        </span>

        <span class="text-base-content/70">Model</span>
        <span>{{ subagentModel }}</span>

        <span class="text-base-content/70">Duration</span>
        <span>{{ formattedDuration }}</span>

        <span class="text-base-content/70">Status</span>
        <span>
          <span class="badge badge-xs" :class="statusLook.badge">{{ summary?.status }}</span>
        </span>

        <span class="text-base-content/70">Input tokens</span>
        <span>{{ formatTokenCount(summary?.inputTokens ?? 0) }}</span>

        <span class="text-base-content/70">Output tokens</span>
        <span>{{ formatTokenCount(summary?.outputTokens ?? 0) }}</span>

        <template v-if="summary?.lastError && !isError">
          <span class="text-base-content/70">Last failed step</span>
          <span class="break-words line-clamp-4">{{ summary.lastError }}</span>
        </template>

        <template v-if="(summary?.filesTouched.length ?? 0) > 0">
          <span class="text-base-content/70">Files touched</span>
          <span class="badge badge-xs badge-ghost">{{ summary?.filesTouched.length ?? 0 }}</span>
          <span class="col-span-2 text-base-content/70 break-all whitespace-pre-line">{{ filesTouchedText }}</span>
        </template>
      </div>

      <!-- Level 2: Execution Trace toggle -->
      <BaseExpandableItem
        :expanded="showTrace"
        :icon="ListIcon"
        icon-class="text-info"
        label="Execution Trace"
        @toggle="showTrace = !showTrace"
      >
        <div class="pt-2 pl-2">
          <!-- Loading state -->
          <div v-if="loadingDetail" class="flex justify-center py-4">
            <span class="loading loading-spinner loading-sm"></span>
          </div>

          <!-- Tool call list -->
          <div v-else-if="subagentToolCalls.length > 0" class="space-y-1">
            <div
              v-for="(tc, idx) in subagentToolCalls"
              :key="tc.id"
              class="flex items-center gap-2 text-xs py-0.5 px-1 rounded"
              :class="{ 'bg-error/10': isLastErroredCall(tc, idx) }"
            >
              <component
                :is="getToolIcon(tc.name).icon"
                class="w-3 h-3 shrink-0"
                :class="getToolIcon(tc.name).colorClass"
              />
              <span class="font-mono">{{ tc.name }}</span>
              <span class="text-base-content/70 truncate flex-1">{{ toolTarget(tc) }}</span>
              <CheckCircle2
                v-if="tc.status === 'completed'"
                class="w-3 h-3 shrink-0 text-success"
              />
              <XCircle
                v-else-if="tc.status === 'error'"
                class="w-3 h-3 shrink-0 text-error"
              />
              <span
                v-else-if="tc.status"
                class="badge badge-xs badge-ghost"
              >{{ tc.status }}</span>
            </div>
          </div>

          <!-- Fallback: show tool breakdown as list -->
          <div v-else class="space-y-1">
            <div
              v-for="[name, count] in toolBreakdownEntries"
              :key="name"
              class="flex items-center gap-2 text-xs py-0.5"
            >
              <component
                :is="getToolIcon(name).icon"
                class="w-3 h-3 shrink-0"
                :class="getToolIcon(name).colorClass"
              />
              <span class="font-mono">{{ name }}</span>
              <span class="text-base-content/70">x{{ count }}</span>
            </div>
          </div>
        </div>
      </BaseExpandableItem>

      <!-- Open full conversation link -->
      <router-link
        v-if="toolCall.subagentConversationId"
        :to="'/conversations/' + toolCall.subagentConversationId"
        class="flex items-center gap-1 text-xs text-info hover:underline mt-3 pt-2 border-t border-base-300"
      >
        Open full conversation
        <ExternalLink class="w-3 h-3" />
      </router-link>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, inject, watch } from 'vue';
import {
  Bot, ChevronRight, CheckCircle2, XCircle, AlertCircle, ExternalLink,
  List as ListIcon,
  AlertTriangle, HelpCircle, Loader2, CirclePause,
} from 'lucide-vue-next';
import type { ToolCallRow, SubagentSummary, ConversationDetailResponse } from '../types';
import { formatTokenCount, formatCost } from '../utils/format-tokens';
import { getToolIcon } from '../utils/tool-icons';
import { classifyGhostState } from '../utils/ghost-card-state';
import { formatMs, toolTarget } from '../utils/turn-helpers';
import { useOpenItem } from '../composables/useOpenItem';
import { SUBAGENT_COSTS } from '../composables/subagentCosts';
import BaseExpandableItem from './BaseExpandableItem.vue';
import { API_BASE } from '../utils/api-base';

const props = defineProps<{
  toolCall: ToolCallRow;
  isActive: boolean;
}>();

const expanded = useOpenItem(() => props.toolCall.id);
const showTrace = ref(false);
const loadingDetail = ref(false);
const subagentToolCalls = ref<ToolCallRow[]>([]);
let fetched = false;

const summary = computed(() => (props.toolCall.subagentSummary ?? null) as SubagentSummary | null);

const ghostState = computed(() => classifyGhostState({
  subagentSummary: props.toolCall.subagentSummary,
  subagentLinkAttempted: props.toolCall.subagentLinkAttempted,
  subagentConversationId: props.toolCall.subagentConversationId,
  isActive: props.isActive,
}));

const runningLabel = computed(() => {
  const input = props.toolCall.input as Record<string, unknown> | null;
  if (input?.description && typeof input.description === 'string') {
    return input.description;
  }
  return 'Subagent running...';
});

const runningElapsed = computed(() => {
  if (!props.isActive) return null;
  const startMs = new Date(props.toolCall.createdAt).getTime();
  if (!Number.isFinite(startMs)) return null;
  const elapsedMs = Date.now() - startMs;
  if (elapsedMs < 1000) return null;
  const totalSec = Math.floor(elapsedMs / 1000);
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  if (min > 0) return `${min}m ${sec}s`;
  return `${totalSec}s`;
});

const isError = computed(() =>
  summary.value?.status === 'error' || summary.value?.status === 'interrupted'
);

const statusLook = computed(() => {
  switch (summary.value?.status) {
    case 'error':
      return { icon: AlertCircle, text: 'text-error', label: 'Failed', badge: 'badge-error', card: 'border-error/30 bg-error/10' };
    case 'interrupted':
      return { icon: CirclePause, text: 'text-warning', label: 'Interrupted', badge: 'badge-warning', card: 'border-warning/30 bg-warning/5' };
    default:
      return { icon: CheckCircle2, text: 'text-success', label: 'Done', badge: 'badge-success', card: 'border-base-300 bg-info/5' };
  }
});

const subagentType = computed(() => {
  const name = props.toolCall.name;
  return name === 'Task' ? 'Task' : name === 'Agent' ? 'Agent' : name;
});

const typeBadgeClass = computed(() =>
  subagentType.value === 'Task' ? 'badge-info' : 'badge-warning'
);

const subagentModel = computed(() => {
  const input = props.toolCall.input as Record<string, unknown> | null;
  if (input?.model && typeof input.model === 'string') return input.model;
  return 'default';
});

const cardTitle = computed(() => {
  const input = props.toolCall.input as Record<string, unknown> | null;
  if (input?.description && typeof input.description === 'string') {
    return input.description;
  }
  if (input?.prompt && typeof input.prompt === 'string') {
    return input.prompt.slice(0, 80) + (input.prompt.length > 80 ? '...' : '');
  }
  return 'Subagent task';
});

const formattedDuration = computed(() => (summary.value?.durationMs == null ? null : formatMs(summary.value.durationMs)));

// The sub-agent's own cost, at its own model's prices and with cached tokens
const costs = inject(SUBAGENT_COSTS, null);
const formattedCost = computed<string | null>(() => {
  const cost = costs?.value[props.toolCall.subagentConversationId ?? ''];
  return cost == null ? null : formatCost(cost);
});

const toolBreakdownEntries = computed(() =>
  Object.entries(summary.value?.toolBreakdown ?? {}).sort((a, b) => b[1] - a[1])
);

const toolBreakdownText = computed(() => {
  if (toolBreakdownEntries.value.length === 0) return null;
  return toolBreakdownEntries.value
    .map(([name, count]) => `${name} x${count}`)
    .join(', ');
});

const filesTouchedText = computed(() => {
  const files = summary.value?.filesTouched ?? [];
  if (files.length <= 5) return files.join('\n');
  return files.slice(0, 5).join('\n') + `\n+${files.length - 5} more`;
});

const confidenceHint = computed(() => {
  const c = summary.value?.matchConfidence;
  if (c === 'medium') return 'matched by description';
  if (c === 'low') return 'matched by position -- may be inaccurate';
  return null;
});

const confidenceDotClass = computed<string | null>(() => {
  const c = summary.value?.matchConfidence;
  if (c === 'medium') return 'bg-warning';
  if (c === 'low') return 'bg-error';
  return null;   // high | null → no dot
});

// Collapse trace when card collapses
watch(expanded, (isExpanded) => {
  if (!isExpanded) {
    showTrace.value = false;
  }
});

// Lazy-load subagent tool calls on first expand
watch(expanded, async (isExpanded) => {
  if (!isExpanded || fetched || !props.toolCall.subagentConversationId) return;
  fetched = true;
  loadingDetail.value = true;
  try {
    const res = await fetch(
      `${API_BASE}/api/analytics/conversations/${props.toolCall.subagentConversationId}`
    );
    if (res.ok) {
      const detail: ConversationDetailResponse = await res.json();
      subagentToolCalls.value = detail.toolCalls;
    }
  } catch {
    // Silently fail -- fall back to breakdown view
  } finally {
    loadingDetail.value = false;
  }
}, { immediate: true });

function isLastErroredCall(tc: ToolCallRow, idx: number): boolean {
  if (!isError.value || tc.status !== 'error') return false;
  for (let i = idx + 1; i < subagentToolCalls.value.length; i++) {
    if (subagentToolCalls.value[i].status === 'error') return false;
  }
  return true;
}
</script>
