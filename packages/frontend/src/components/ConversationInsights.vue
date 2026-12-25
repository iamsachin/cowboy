<template>
  <div v-if="files.length > 0 || costly.length > 0" class="mb-4 grid gap-2 lg:grid-cols-2 items-start">
    <details v-if="files.length > 0" class="bg-base-200 rounded-lg" @toggle="filesOpen = ($event.target as HTMLDetailsElement).open">
      <summary class="px-4 py-2 text-sm cursor-pointer">Files changed · {{ ownFiles.length || files.length }}</summary>
      <div v-if="filesOpen" class="px-2 pb-2">
        <ChangedFileRow v-for="file in shownFiles" :key="file.path" :file="file" :project="detail.conversation.project" :others="others[file.path]" @go-to="(key, id) => $emit('goTo', key, id)" />
        <button v-if="ownFiles.length > FIRST_FILES" class="btn btn-ghost btn-xs mt-1" @click="allFiles = !allFiles">
          {{ allFiles ? 'Show less' : `Show all ${ownFiles.length} files` }}
        </button>
        <details v-if="temporaryFiles.length > 0" class="mt-1" @toggle="temporaryOpen = ($event.target as HTMLDetailsElement).open">
          <summary class="px-2 py-1 text-xs text-base-content/70 cursor-pointer">{{ temporaryFiles.length }} temporary file{{ temporaryFiles.length === 1 ? '' : 's' }}</summary>
          <template v-if="temporaryOpen">
            <ChangedFileRow v-for="file in temporaryFiles" :key="file.path" :file="file" :project="detail.conversation.project" @go-to="(key, id) => $emit('goTo', key, id)" />
          </template>
        </details>
        <p class="px-2 pt-2 pb-1 text-xs text-base-content/70">Files changed by commands aren't listed.</p>
      </div>
    </details>

    <details v-if="costly.length > 0" class="bg-base-200 rounded-lg">
      <summary class="px-4 py-2 text-sm cursor-pointer">Most expensive turns</summary>
      <ul class="px-2 pb-2">
        <li v-for="turn in costly" :key="turn.key">
          <button
            class="w-full flex items-start gap-2 px-2 py-1 rounded text-left text-xs cursor-pointer hover:bg-base-300"
            @click="$emit('goTo', turn.line ?? turn.key)"
          >
            <span class="flex-1 min-w-0">
              <span class="block truncate">{{ turn.label }}</span>
              <span class="block text-base-content/70">{{ turn.reason }}</span>
            </span>
            <span class="shrink-0 tabular-nums">{{ formatCost(turn.cost) }}</span>
          </button>
        </li>
      </ul>
      <p v-if="subagentCost > 0" class="px-4 pb-3 text-xs text-base-content/70">
        Sub-agents cost another {{ formatCost(subagentCost) }}, {{ subagentShare }}% of the {{ formatCost(ownCost + subagentCost) }} in all.
      </p>
    </details>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { ConversationDetailResponse } from '../types';
import { withAccount } from '../composables/useAccounts';
import type { AssistantGroup, GroupedTurn } from '../composables/useGroupedTurns';
import { API_BASE } from '../utils/api-base';
import { breakLines, changedFiles, costliestTurns, isTemporaryFile } from '../utils/turn-helpers';
import { formatCost } from '../utils/format-tokens';
import ChangedFileRow from './ChangedFileRow.vue';

const props = defineProps<{
  turns: GroupedTurn[];
  detail: ConversationDetailResponse;
}>();

defineEmits<{
  goTo: [turnKey: string, toolCallId?: string];
}>();

const files = computed(() => changedFiles(props.turns));
const filesOpen = ref(false);

const FIRST_FILES = 10;
const allFiles = ref(false);
const temporaryOpen = ref(false);
const ownFiles = computed(() => files.value.filter((f) => !isTemporaryFile(f.path)));
const temporaryFiles = computed(() => files.value.filter((f) => isTemporaryFile(f.path)));
const shownFiles = computed(() => (allFiles.value ? ownFiles.value : ownFiles.value.slice(0, FIRST_FILES)));

/** How many other conversations changed a file, by its path. Without an answer the links are just missing. */
const others = ref<Record<string, number>>({});
watch([filesOpen, () => props.detail.conversation.id], async ([open, id]) => {
  others.value = {};
  if (!open) return;
  try {
    const res = await fetch(API_BASE + withAccount(`/api/analytics/conversations/${id}/shared-files`));
    const counts = res.ok ? await res.json() : {};
    if (id === props.detail.conversation.id) others.value = counts;
  } catch { /* see above */ }
});

const costly = computed(() => {
  const rereads = props.detail.rereads ?? [];
  // A turn that a break made expensive opens at the line that explains it
  const lineOf = new Map([...breakLines(props.turns, rereads)].flatMap(([key, lines]) => lines.map((l) => [l.messageId, key])));
  return costliestTurns(props.turns, props.detail.tokenUsageByMessage, rereads).map((turn) => {
    const group = props.turns.find((t) => t.type === 'assistant-group' && t.turns[0].message.id === turn.key) as AssistantGroup;
    return { ...turn, line: group.turns.map((t) => lineOf.get(t.message.id)).find((key) => key) };
  });
});
const ownCost = computed(() => props.detail.tokenSummary.cost ?? 0);
const subagentCost = computed(() => Object.values(props.detail.subagentCosts ?? {}).reduce((a, b) => a + b, 0));
const subagentShare = computed(() => Math.round((subagentCost.value / (ownCost.value + subagentCost.value)) * 100));
</script>
