<template>
  <div v-if="files.length > 0 || costly.length > 0" class="mb-4 grid gap-2 lg:grid-cols-2 items-start">
    <details v-if="files.length > 0" class="bg-base-200 rounded-lg" @toggle="filesOpen = ($event.target as HTMLDetailsElement).open">
      <summary class="px-4 py-2 text-sm cursor-pointer">Files changed · {{ files.length }}</summary>
      <ul v-if="filesOpen" class="px-2 pb-2 max-h-72 overflow-y-auto">
        <li v-for="file in fileRows" :key="file.path">
          <button
            class="w-full flex items-center gap-2 min-h-7 px-2 rounded text-left text-xs cursor-pointer hover:bg-base-300"
            :title="file.edits.length > 1 ? `${file.path}\nClick again for the next of ${file.edits.length} edits` : file.path"
            @click="openFile(file)"
          >
            <span class="truncate flex-1"><span class="text-base-content/70">{{ file.dir }}</span>{{ file.name }}</span>
            <span v-if="file.edits.length > 1" class="shrink-0 text-base-content/70">{{ file.edits.length }} edits</span>
            <span class="shrink-0 tabular-nums">
              <span class="text-success">+{{ file.added }}</span>
              <span class="text-error ml-1">−{{ file.removed }}</span>
            </span>
          </button>
        </li>
      </ul>
    </details>

    <details v-if="costly.length > 0" class="bg-base-200 rounded-lg">
      <summary class="px-4 py-2 text-sm cursor-pointer">Most expensive turns</summary>
      <ul class="px-2 pb-2">
        <li v-for="turn in costly" :key="turn.key">
          <button
            class="w-full flex items-center gap-2 min-h-7 px-2 rounded text-left text-xs cursor-pointer hover:bg-base-300"
            @click="$emit('goTo', turn.key)"
          >
            <span class="truncate flex-1">{{ turn.label }}</span>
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
import { computed, ref } from 'vue';
import type { ConversationDetailResponse } from '../types';
import type { GroupedTurn } from '../composables/useGroupedTurns';
import { changedFiles, costliestTurns, editStats, type ChangedFile } from '../utils/turn-helpers';
import { formatCost } from '../utils/format-tokens';

const props = defineProps<{
  turns: GroupedTurn[];
  detail: ConversationDetailResponse;
}>();

const emit = defineEmits<{
  goTo: [turnKey: string, toolCallId?: string];
}>();

const files = computed(() => changedFiles(props.turns));
const filesOpen = ref(false);

// Counting lines compares every edit, so only when the list is open
const fileRows = computed(() =>
  files.value.map((file) => {
    const slash = file.path.lastIndexOf('/') + 1;
    const stats = file.edits.map((e) => editStats(e.toolCall));
    return {
      ...file,
      dir: file.path.slice(0, slash).replace(/^\/(Users|home)\/[^/]+\//, '~/'),
      name: file.path.slice(slash),
      added: stats.reduce((n, s) => n + (s?.added ?? 0), 0),
      removed: stats.reduce((n, s) => n + (s?.removed ?? 0), 0),
    };
  }),
);

const nextEdit = new Map<string, number>();

/** Goes to the file's first edit, and on every further click to the one after it. */
function openFile(file: ChangedFile) {
  const index = (nextEdit.get(file.path) ?? 0) % file.edits.length;
  nextEdit.set(file.path, index + 1);
  const edit = file.edits[index];
  emit('goTo', edit.turnKey, edit.toolCall.id);
}

const costly = computed(() => costliestTurns(props.turns, props.detail.tokenUsageByMessage));
const ownCost = computed(() => props.detail.tokenSummary.cost ?? 0);
const subagentCost = computed(() => Object.values(props.detail.subagentCosts ?? {}).reduce((a, b) => a + b, 0));
const subagentShare = computed(() => Math.round((subagentCost.value / (ownCost.value + subagentCost.value)) * 100));
</script>
