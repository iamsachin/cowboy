<template>
  <!-- Subagent card for Task/Agent tool calls -->
  <SubagentSummaryCard v-if="isSubagentCall" :toolCall="toolCall" :isActive="isActive" />

  <!-- Standard tool call display: the whole row opens and closes it -->
  <div v-else class="text-xs">
    <button
      class="w-full flex items-center gap-2 min-h-7 py-1.5 px-2 rounded-lg text-left cursor-pointer hover:brightness-110"
      :class="isSuccess ? 'hover:bg-base-content/5' : isError ? 'bg-error/10' : 'bg-amber-500/10'"
      :aria-expanded="open"
      @click="open = !open"
    >
      <ChevronRight class="w-3.5 h-3.5 shrink-0 transition-transform" :class="{ 'rotate-90': open }" aria-hidden="true" />
      <component :is="toolIcon.icon" class="w-3.5 h-3.5 shrink-0" :class="toolIcon.colorClass" aria-hidden="true" />
      <span v-if="!inWords" class="shrink-0 max-w-[50%] truncate">{{ displayName }}</span>
      <span class="truncate flex-1" :class="{ 'font-mono text-base-content/70': !inWords }" :title="fullTarget">{{ target }}</span>
      <span v-if="edits" class="shrink-0 tabular-nums">
        <span class="text-success">+{{ edits.added }}</span>
        <span class="text-error ml-1">−{{ edits.removed }}</span>
      </span>
      <span v-if="!isSuccess" class="badge badge-xs shrink-0" :class="isError ? 'badge-error' : 'badge-warning'">
        {{ isError ? 'failed' : toolCall.status }}
      </span>
      <span v-if="toolCall.duration != null" class="shrink-0 text-base-content/70">{{ formatMs(toolCall.duration) }}</span>
      <span v-if="expensive" class="shrink-0 text-warning">{{ expensive }}</span>
    </button>

    <div v-if="open" class="ml-6 mt-2 mb-3">
      <JsonFallbackViewer v-if="isError && toolCall.name === 'Read'" :input="toolCall.input" :output="toolCall.output" failed />
      <DiffViewer v-else-if="toolCall.name === 'Edit'" :input="toolCall.input" :output="toolCall.output" />
      <CodeViewer v-else-if="toolCall.name === 'Read' || toolCall.name === 'Write'" :input="toolCall.input" :output="toolCall.output" :toolName="toolCall.name" />
      <BashViewer v-else-if="toolCall.name === 'Bash'" :input="toolCall.input" :output="toolCall.output" :failed="isError" />
      <SearchViewer v-else-if="toolCall.name === 'Grep' || toolCall.name === 'Glob'" :input="toolCall.input" :output="toolCall.output" :toolName="toolCall.name" :failed="isError" />
      <WebFetchViewer v-else-if="toolCall.name === 'WebFetch'" :input="toolCall.input" :output="toolCall.output" />
      <AskUserQuestionViewer v-else-if="toolCall.name === 'AskUserQuestion'" :input="toolCall.input" :output="toolCall.output" />
      <JsonFallbackViewer v-else :input="displayInput" :output="toolCall.output" :failed="isError" />
      <!-- These viewers show what was written, so the error needs its own place -->
      <LongText
        v-if="isError && ['Edit', 'Write'].includes(toolCall.name) && outputText(toolCall.output)"
        class="mt-2"
        :text="outputText(toolCall.output)"
        from-end
      />
      <p v-if="tokenInfo" class="mt-2 text-base-content/70">{{ tokenInfo }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ChevronRight } from 'lucide-vue-next';
import type { ToolCallRow } from '../types';
import { getToolIcon } from '../utils/tool-icons';
import { editStats, formatMs, outputText, toolTarget } from '../utils/turn-helpers';
import { provideToolCallId, useOpenItem } from '../composables/useOpenItem';
import DiffViewer from './tool-viewers/DiffViewer.vue';
import CodeViewer from './tool-viewers/CodeViewer.vue';
import BashViewer from './tool-viewers/BashViewer.vue';
import SearchViewer from './tool-viewers/SearchViewer.vue';
import WebFetchViewer from './tool-viewers/WebFetchViewer.vue';
import AskUserQuestionViewer from './tool-viewers/AskUserQuestionViewer.vue';
import JsonFallbackViewer from './tool-viewers/JsonFallbackViewer.vue';
import LongText from './LongText.vue';
import SubagentSummaryCard from './SubagentSummaryCard.vue';

const props = defineProps<{
  toolCall: ToolCallRow;
  autoExpand?: boolean;
  /** Tokens and cost of this step, shown inside the open row. */
  tokenInfo?: string;
  /** Set only when the step cost far more than usual. */
  expensive?: string;
  isActive: boolean;
}>();

provideToolCallId(() => props.toolCall.id);

const toolIcon = computed(() => getToolIcon(props.toolCall.name));
const isSuccess = computed(() =>
  props.toolCall.status === 'completed' ||
  props.toolCall.status === 'success' ||
  !props.toolCall.status
);
const isError = computed(() => props.toolCall.status === 'error');
// A failed call is open until it is closed by hand
const open = useOpenItem(() => props.toolCall.id, () => isError.value || !!props.autoExpand);
const target = computed(() => (props.toolCall.name === 'Skill' ? '' : toolTarget(props.toolCall)));
/** A command described by the agent reads as a sentence, so it needs no tool name or code lettering. */
const inWords = computed(() => {
  const input = props.toolCall.input as Record<string, unknown> | null;
  return props.toolCall.name === 'Bash' && typeof input?.description === 'string' && !!input.description.trim();
});
const fullTarget = computed(() => {
  const input = props.toolCall.input as Record<string, unknown> | null;
  return props.toolCall.name === 'Bash' && typeof input?.command === 'string' ? input.command : target.value;
});
const edits = computed(() => editStats(props.toolCall));
const isSubagentCall = computed(() =>
  props.toolCall.name === 'Task' || props.toolCall.name === 'Agent'
);

const displayName = computed(() => {
  if (props.toolCall.name === 'Skill' && props.toolCall.input && typeof props.toolCall.input === 'object') {
    const inp = props.toolCall.input as Record<string, unknown>;
    if (inp.skill) return `Skill: ${inp.skill}`;
  }
  return props.toolCall.name;
});

const displayInput = computed(() => {
  if (props.toolCall.name === 'Skill' && props.toolCall.input && typeof props.toolCall.input === 'object') {
    const inp = props.toolCall.input as Record<string, unknown>;
    if (inp.args) return inp.args;
  }
  return props.toolCall.input;
});
</script>
