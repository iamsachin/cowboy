<template>
  <div v-if="files.length > 0 || costly.length > 0" class="mb-4 grid gap-2 lg:grid-cols-2 items-start">
    <details v-if="files.length > 0" class="bg-base-200 rounded-lg" @toggle="filesOpen = ($event.target as HTMLDetailsElement).open">
      <summary class="px-4 py-2 text-sm cursor-pointer">Files changed · {{ ownFiles.length || files.length }}</summary>
      <div v-if="filesOpen" class="px-2 pb-2">
        <ChangedFileRow v-for="file in shownFiles" :key="file.path" :file="file" :project="detail.conversation.project" @go-to="(key, id) => $emit('goTo', key, id)" />
        <button v-if="ownFiles.length > FIRST_FILES" class="btn btn-ghost btn-xs mt-1" @click="allFiles = !allFiles">
          {{ allFiles ? 'Show less' : `Show all ${ownFiles.length} files` }}
        </button>
        <details v-if="temporaryFiles.length > 0" class="mt-1" @toggle="temporaryOpen = ($event.target as HTMLDetailsElement).open">
          <summary class="px-2 py-1 text-xs text-base-content/70 cursor-pointer">{{ temporaryFiles.length }} temporary file{{ temporaryFiles.length === 1 ? '' : 's' }}</summary>
          <template v-if="temporaryOpen">
            <ChangedFileRow v-for="file in temporaryFiles" :key="file.path" :file="file" :project="detail.conversation.project" @go-to="(key, id) => $emit('goTo', key, id)" />
          </template>
        </details>
      </div>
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
import { changedFiles, costliestTurns, isTemporaryFile } from '../utils/turn-helpers';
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

const costly = computed(() => costliestTurns(props.turns, props.detail.tokenUsageByMessage));
const ownCost = computed(() => props.detail.tokenSummary.cost ?? 0);
const subagentCost = computed(() => Object.values(props.detail.subagentCosts ?? {}).reduce((a, b) => a + b, 0));
const subagentShare = computed(() => Math.round((subagentCost.value / (ownCost.value + subagentCost.value)) * 100));
</script>
