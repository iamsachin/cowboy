<template>
  <!-- Subagent card for Task/Agent tool calls -->
  <SubagentSummaryCard v-if="isSubagentCall" :toolCall="toolCall" :isActive="isActive" />

  <!-- Standard tool call display: the whole row opens and closes it -->
  <div v-else class="text-xs">
    <button
      class="w-full flex items-center gap-2 min-h-7 py-1.5 px-2 rounded border-l-2 text-left cursor-pointer hover:brightness-110"
      :class="isSuccess ? 'bg-success/5 border-success' : isError ? 'bg-error/10 border-error' : 'bg-amber-500/5 border-warning'"
      :aria-expanded="open"
      @click="open = !open"
    >
      <ChevronRight class="w-3.5 h-3.5 shrink-0 transition-transform" :class="{ 'rotate-90': open }" aria-hidden="true" />
      <component :is="toolIcon.icon" class="w-3.5 h-3.5 shrink-0" :class="toolIcon.colorClass" aria-hidden="true" />
      <span class="shrink-0 max-w-[50%] truncate">{{ displayName }}</span>
      <span class="font-mono truncate flex-1 text-base-content/70" :title="target">{{ target }}</span>
      <span v-if="edits" class="shrink-0 tabular-nums">
        <span class="text-success">+{{ edits.added }}</span>
        <span class="text-error ml-1">−{{ edits.removed }}</span>
      </span>
      <CircleCheck v-if="isSuccess" class="w-3.5 h-3.5 text-success shrink-0" aria-label="Succeeded" />
      <span v-else class="badge badge-xs shrink-0" :class="isError ? 'badge-error' : 'badge-warning'">
        {{ isError ? 'failed' : toolCall.status }}
      </span>
      <span v-if="toolCall.duration != null" class="shrink-0 text-base-content/70">{{ formatMs(toolCall.duration) }}</span>
      <span v-if="tokenInfo" class="shrink-0 text-base-content/70">{{ tokenInfo }}</span>
    </button>

    <div v-if="open" class="ml-6 mt-2 mb-3">
      <DiffViewer v-if="toolCall.name === 'Edit'" :input="toolCall.input" :output="toolCall.output" />
      <CodeViewer v-else-if="toolCall.name === 'Read' || toolCall.name === 'Write'" :input="toolCall.input" :output="toolCall.output" :toolName="toolCall.name" />
      <BashViewer v-else-if="toolCall.name === 'Bash'" :input="toolCall.input" :output="toolCall.output" />
      <SearchViewer v-else-if="toolCall.name === 'Grep' || toolCall.name === 'Glob'" :input="toolCall.input" :output="toolCall.output" :toolName="toolCall.name" />
      <WebFetchViewer v-else-if="toolCall.name === 'WebFetch'" :input="toolCall.input" :output="toolCall.output" />
      <AskUserQuestionViewer v-else-if="toolCall.name === 'AskUserQuestion'" :input="toolCall.input" :output="toolCall.output" />
      <JsonFallbackViewer v-else :input="displayInput" :output="toolCall.output" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ChevronRight, CircleCheck } from 'lucide-vue-next';
import type { ToolCallRow } from '../types';
import { getToolIcon } from '../utils/tool-icons';
import { editStats, formatMs, toolTarget } from '../utils/turn-helpers';
import { useOpenItem } from '../composables/useOpenItem';
import DiffViewer from './tool-viewers/DiffViewer.vue';
import CodeViewer from './tool-viewers/CodeViewer.vue';
import BashViewer from './tool-viewers/BashViewer.vue';
import SearchViewer from './tool-viewers/SearchViewer.vue';
import WebFetchViewer from './tool-viewers/WebFetchViewer.vue';
import AskUserQuestionViewer from './tool-viewers/AskUserQuestionViewer.vue';
import JsonFallbackViewer from './tool-viewers/JsonFallbackViewer.vue';
import SubagentSummaryCard from './SubagentSummaryCard.vue';

const props = defineProps<{
  toolCall: ToolCallRow;
  autoExpand?: boolean;
  tokenInfo?: string;
  isActive: boolean;
}>();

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
