<template>
  <div class="bg-base-200 border border-base-300 rounded-lg">
    <!-- Clickable summary header -->
    <div
      class="cursor-pointer select-none py-1.5 px-4 rounded-t-lg"
      :class="{ 'sticky top-[var(--bar-h,0px)] z-10 bg-base-200 border-b border-base-300': expanded }"
      @click="$emit('toggle')"
    >
      <div class="flex flex-wrap items-center gap-x-2 text-xs whitespace-nowrap">
        <!-- The button's click bubbles to the header, which does the toggling -->
        <button class="flex items-center gap-2 min-h-6 cursor-pointer" :aria-expanded="expanded">
          <ChevronRight
            class="w-4 h-4 shrink-0 transition-transform"
            :class="{ 'rotate-90': expanded }"
            aria-hidden="true"
          />
          <span
            v-if="modelBadge.label"
            class="badge badge-sm"
            :class="modelBadge.cssClass"
          >{{ modelBadge.label }}</span>
          <span v-if="group.toolCallCount > 0" class="text-base-content/70">
            {{ group.toolCallCount }} tool call{{ group.toolCallCount === 1 ? '' : 's' }}
          </span>
          <span class="text-base-content/70">
            {{ group.messageCount }} message{{ group.messageCount === 1 ? '' : 's' }}
          </span>
          <span v-if="failedCount > 0" class="badge badge-sm badge-error">{{ failedCount }} failed</span>
        </button>
        <span
          v-if="duration"
          class="text-base-content/70"
          :title="withWaiting ? 'From the first to the last step, including at least one break of over 15 minutes' : undefined"
        >{{ duration }}<template v-if="withWaiting">, with waiting</template></span>
        <TokenBreakdownPopover
          v-if="groupTokens"
          :input-tokens="groupTokens.inputTokens"
          :output-tokens="groupTokens.outputTokens"
          :cache-read-tokens="groupTokens.cacheReadTokens"
          :cache-creation-tokens="groupTokens.cacheCreationTokens"
          :cost="groupTokens.cost"
          :context-tokens="groupTokens.contextTokens"
        >
          <span class="text-base-content/70">
            {{ formatTokenCount(groupTokens.contextTokens) }} ctx / {{ formatTokenCount(groupTokens.outputTokens) }} out
          </span>
        </TokenBreakdownPopover>
        <span v-if="groupTokens?.cost != null" class="text-success">
          {{ formatCost(groupTokens.cost) }}
        </span>
        <span class="text-base-content/70 ml-auto">{{ formatTime(group.firstTimestamp) }}</span>
        <!-- The header's click closes it; the button above already says so to assistive technology -->
        <span v-if="expanded" class="text-info" aria-hidden="true">Close</span>
      </div>

      <!-- File names row -->
      <div v-if="displayedFilenames" class="text-xs text-base-content/70 pl-6 truncate">
        {{ displayedFilenames }}
      </div>
    </div>

    <!-- Expanded: show process (thinking + tools) for each turn -->
    <div v-if="expanded" class="px-4 pb-2 pt-1 space-y-3">
      <div
        v-for="turn in group.turns"
        :key="turn.message.id"
        :data-message-id="turn.message.id"
        class="pl-3 below-header"
      >
        <!-- Thinking section (animated toggle) -->
        <div v-if="turn.message.thinking" class="bg-purple-500/10 rounded-lg mb-2 px-3 py-1">
          <BaseExpandableItem
            :expanded="openItems.get(turn.message.id) ?? false"
            :icon="Brain"
            icon-class="text-purple-400"
            label="Thinking"
            @toggle="openItems.set(turn.message.id, !openItems.get(turn.message.id))"
          >
            <template #header-extra>
              <span v-if="!openItems.get(turn.message.id)" class="min-w-0 flex-1 truncate text-xs text-base-content/70">{{ plainStart(turn.message.thinking) }}</span>
            </template>
            <div class="text-xs pl-2 pb-2 pr-3 text-base-content/70 thinking-content" v-html="renderMarkdown(turn.message.thinking!)"></div>
          </BaseExpandableItem>
        </div>

        <!-- Turn text content -->
        <div v-if="getTurnContent(turn).length > 0">
          <template v-for="(block, idx) in getTurnContent(turn)" :key="idx">
            <div
              v-if="block.type === 'text'"
              class="relative group/copy"
            >
              <button
                class="btn btn-xs btn-ghost absolute top-1 right-1 opacity-0 group-hover/copy:opacity-100 focus-visible:opacity-100 transition-opacity"
                @click.stop="copyContent(block.content, `${turn.message.id}-${idx}`)"
              >
                <Check v-if="copiedBlockKey === `${turn.message.id}-${idx}`" class="w-3 h-3 text-success" />
                <Copy v-else class="w-3 h-3" />
                <span class="ml-1">{{ copiedBlockKey === `${turn.message.id}-${idx}` ? 'Copied!' : 'Copy' }}</span>
              </button>
              <div
                class="thinking-content answer text-sm"
                v-html="renderMarkdown(block.content)"
              ></div>
            </div>
            <CodeBlock
              v-else
              :code="block.content"
              :language="block.language"
            />
          </template>
        </div>

        <!--
          Tool calls for this turn.
          IMPR-8: Contiguous runs of 2+ Task/Agent calls collapse into a single
          SubagentBatch wrapper (parallel sub-agent visual grouping). Single
          Task/Agent calls and non-subagent tool calls render via the existing
          ToolCallRow path unchanged.
        -->
        <div v-if="turn.toolCalls.length > 0" class="mt-1 space-y-1">
          <template
            v-for="(slot, slotIdx) in renderSlotsByTurn.get(turn.message.id) ?? []"
            :key="slotIdx"
          >
            <!-- Batch slot: wrap 2+ parallel sub-agents in SubagentBatch -->
            <SubagentBatch
              v-if="slot.kind === 'batch'"
              :toolCalls="slot.toolCalls"
              :isActive="isActive"
            />
            <!-- Single slot: unchanged rendering path -->
            <div
              v-else
              :data-tool-call-id="slot.toolCall.id"
              class="below-header"
            >
              <ToolCallRowComponent
                :toolCall="slot.toolCall"
                :autoExpand="slot.toolCall.id === autoExpandToolCallId"
                :tokenInfo="isLastSlot(turn, slotIdx) ? formatTurnTokenInfo(turn) : undefined"
                :expensive="isLastSlot(turn, slotIdx) ? expensiveNote(turn) : undefined"
                :isActive="isActive"
              />
            </div>
          </template>
        </div>

        <!-- A step without tool calls has no row to say this in; the totals are in the header -->
        <p v-if="turn.toolCalls.length === 0 && expensiveNote(turn)" class="text-xs text-warning mt-1">{{ expensiveNote(turn) }}</p>
      </div>

      <!-- Skill definition system messages (attached to this group) -->
      <SystemMessageIndicator
        v-if="skillDefGroup"
        :group="skillDefGroup"
      />
    </div>

    <!-- Last text output: visible only when collapsed (when expanded, content is shown inline) -->
    <div v-if="!expanded && lastOutputHtml" class="px-4 pb-3 pl-10">
      <div class="thinking-content answer text-sm" v-html="lastOutputHtml"></div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Brain, ChevronRight, Copy, Check } from 'lucide-vue-next';
import type { MessageTokenUsage, ToolCallRow } from '../types';
import type { AssistantGroup, AssistantTurn, SystemGroup, SystemMessageCategory } from '../composables/useGroupedTurns';
import { classifySystemMessage } from '../composables/useGroupedTurns';
import SystemMessageIndicator from './SystemMessageIndicator.vue';
import { parseContent, formatTime } from '../utils/content-parser';
import { stripXmlTags } from '../utils/content-sanitizer';
import { costReason, extractFilenames, formatMs, getLastTextContent, hasLongWait, isFailedCall, plainStart } from '../utils/turn-helpers';
import { useOpenItems } from '../composables/useOpenItem';
import { formatTokenCount, formatCost } from '../utils/format-tokens';
import { getModelBadge } from '../utils/model-labels';
import { renderMarkdown } from '../utils/render-markdown';
import CodeBlock from './CodeBlock.vue';
import ToolCallRowComponent from './ToolCallRow.vue';
import TokenBreakdownPopover from './TokenBreakdownPopover.vue';
import BaseExpandableItem from './BaseExpandableItem.vue';
import SubagentBatch from './SubagentBatch.vue';

const props = defineProps<{
  group: AssistantGroup;
  expanded: boolean;
  tokenUsageByMessage?: Record<string, MessageTokenUsage>;
  isActive: boolean;
  /** Steps that cost at least this much are pointed out. */
  expensiveFrom?: number;
}>();

defineEmits<{
  toggle: [];
}>();

// IMPR-8: Render-slot bucketing for parallel sub-agent visual grouping.
// Contiguous runs of 2+ Task/Agent tool_calls inside one turn collapse into a
// single `batch` slot; everything else is a `single` slot.
interface SingleSlot { kind: 'single'; toolCall: ToolCallRow; }
interface BatchSlot { kind: 'batch'; toolCalls: ToolCallRow[]; }
type RenderSlot = SingleSlot | BatchSlot;

function isSubagentCall(tc: ToolCallRow): boolean {
  return tc.name === 'Task' || tc.name === 'Agent';
}

/**
 * Bucket a turn's tool_calls into render slots. Contiguous runs of 2+
 * Task/Agent calls collapse into one BatchSlot; everything else becomes a
 * SingleSlot. Within one turn, all tool_calls share messageId (groupTurns
 * invariant, useGroupedTurns.ts:150), so a run of adjacent Task/Agent calls
 * IS a parallel batch.
 */
function buildRenderSlots(toolCalls: ToolCallRow[]): RenderSlot[] {
  const slots: RenderSlot[] = [];
  let i = 0;
  while (i < toolCalls.length) {
    if (isSubagentCall(toolCalls[i])) {
      let j = i;
      while (j < toolCalls.length && isSubagentCall(toolCalls[j])) j++;
      const run = toolCalls.slice(i, j);
      if (run.length >= 2) {
        slots.push({ kind: 'batch', toolCalls: run });
      } else {
        slots.push({ kind: 'single', toolCall: run[0] });
      }
      i = j;
    } else {
      slots.push({ kind: 'single', toolCall: toolCalls[i] });
      i++;
    }
  }
  return slots;
}

/** Memoized map keyed by turn.message.id to avoid recomputing per template eval. */
const renderSlotsByTurn = computed(() => {
  const map = new Map<string, RenderSlot[]>();
  for (const t of props.group.turns) {
    map.set(t.message.id, buildRenderSlots(t.toolCalls));
  }
  return map;
});

const modelBadge = computed(() => getModelBadge(props.group.model));

const failedCount = computed(() => props.group.turns.reduce((n, t) => n + t.toolCalls.filter(isFailedCall).length, 0));

const lastTextContent = computed(() => getLastTextContent(props.group));

/** Full rendered last text output -- always visible below header */
const lastOutputHtml = computed(() => {
  if (lastTextContent.value) {
    return renderMarkdown(lastTextContent.value);
  }
  return null;
});

const displayedFilenames = computed(() => {
  const files = extractFilenames(props.group);
  if (files.length === 0) return null;
  if (files.length <= 3) return files.join(', ');
  return files.slice(0, 3).join(', ') + ` +${files.length - 3} more`;
});

const duration = computed(() => {
  const start = new Date(props.group.firstTimestamp).getTime();
  const end = new Date(props.group.lastTimestamp).getTime();
  const ms = end - start;
  if (ms <= 0) return null;
  return formatMs(ms);
});

const withWaiting = computed(() => hasLongWait(props.group));

function isLastSlot(turn: AssistantTurn, index: number): boolean {
  return index === (renderSlotsByTurn.value.get(turn.message.id) ?? []).length - 1;
}

/** Cost and reason of a step that cost far more than usual. */
function expensiveNote(turn: AssistantTurn): string | undefined {
  const tokens = getTurnTokens(turn);
  if (tokens?.cost == null || tokens.cost < (props.expensiveFrom ?? Infinity)) return undefined;
  return [formatCost(tokens.cost), costReason(tokens)].filter(Boolean).join(' · ');
}

function getTurnTokens(turn: AssistantTurn): MessageTokenUsage | null {
  return props.tokenUsageByMessage?.[turn.message.id] ?? null;
}

function formatTurnTokenInfo(turn: AssistantTurn): string | undefined {
  const tokens = getTurnTokens(turn);
  if (!tokens) return undefined;
  let info = `${formatTokenCount(tokens.inputTokens + tokens.cacheReadTokens)} in / ${formatTokenCount(tokens.outputTokens)} out`;
  if (tokens.cost != null) {
    info += ` \u00b7 ${formatCost(tokens.cost)}`;
  }
  return info;
}

const groupTokens = computed(() => {
  if (!props.tokenUsageByMessage) return null;
  let inputTokens = 0;
  let outputTokens = 0;
  let cacheReadTokens = 0;
  let cacheCreationTokens = 0;
  let cost: number | null = null;
  let found = false;

  for (const turn of props.group.turns) {
    const usage = props.tokenUsageByMessage[turn.message.id];
    if (usage) {
      found = true;
      inputTokens += usage.inputTokens;
      outputTokens += usage.outputTokens;
      cacheReadTokens += usage.cacheReadTokens;
      cacheCreationTokens += usage.cacheCreationTokens;
      if (usage.cost != null) {
        cost = (cost ?? 0) + usage.cost;
      }
    }
  }

  // Context tokens = last turn's (inputTokens + cacheReadTokens) -- actual context window size
  let contextTokens = 0;
  for (const turn of [...props.group.turns].reverse()) {
    const lastUsage = props.tokenUsageByMessage[turn.message.id];
    if (lastUsage) {
      contextTokens = lastUsage.inputTokens + lastUsage.cacheReadTokens;
      break;
    }
  }

  return found ? { inputTokens, outputTokens, cacheReadTokens, cacheCreationTokens, cost, contextTokens } : null;
});

const autoExpandToolCallId = computed(() => {
  const turns = props.group.turns;
  if (turns.length === 0) return null;
  const lastTurn = turns[turns.length - 1];
  // Only auto-expand if last turn has no text content
  if (getTurnContent(lastTurn).length > 0) return null;
  if (lastTurn.toolCalls.length === 0) return null;
  return lastTurn.toolCalls[lastTurn.toolCalls.length - 1].id;
});

const skillDefGroup = computed((): SystemGroup | null => {
  const defs = props.group.skillDefinitions;
  if (!defs || defs.length === 0) return null;
  return {
    type: 'system-group',
    messages: defs,
    categories: defs.map(m => classifySystemMessage(m.content || '')),
    count: defs.length,
  };
});

function getTurnContent(turn: AssistantTurn) {
  if (turn.message.content == null) return [];
  const cleaned = stripXmlTags(turn.message.content);
  if (!cleaned) return [];
  return parseContent(cleaned);
}

// -- Copy button state (from Task 1) --
const copiedBlockKey = ref<string | null>(null);

async function copyContent(content: string, blockKey: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(content);
    copiedBlockKey.value = blockKey;
    setTimeout(() => {
      copiedBlockKey.value = null;
    }, 2000);
  } catch {
    // Clipboard API not available
  }
}

const openItems = useOpenItems();
</script>

<style>
@import '../styles/markdown-content.css';

/* Lands below the bar and the open turn's header, which both stay at the top */
.below-header {
  scroll-margin-top: calc(var(--bar-h, 0px) + 3.5rem);
}

/* Animated thinking block expand/collapse */
.thinking-body {
  overflow: hidden;
  transition: max-height 0.3s ease, opacity 0.2s ease;
}
.thinking-body--collapsed {
  max-height: 0;
  opacity: 0;
}
.thinking-body--expanded {
  max-height: 2000px;
  opacity: 1;
}
</style>
