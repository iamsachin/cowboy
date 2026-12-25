<template>
  <div>
    <div class="flex items-center gap-1">
      <button
        class="flex-1 min-w-0 flex items-center gap-2 min-h-7 px-2 rounded text-left text-xs cursor-pointer hover:bg-base-300"
        :title="file.path"
        :aria-expanded="open"
        @click="open = !open"
      >
        <ChevronRight class="w-3 h-3 shrink-0 transition-transform" :class="{ 'rotate-90': open }" aria-hidden="true" />
        <span class="font-medium truncate shrink-0 max-w-[60%]">{{ name }}</span>
        <span class="truncate flex-1 text-base-content/70">{{ folder }}</span>
        <span v-if="file.edits.length > 1" class="shrink-0 text-base-content/70">{{ file.edits.length }} edits</span>
        <span class="shrink-0 tabular-nums">
          <span class="text-success">+{{ added }}</span>
          <span class="text-error ml-1">−{{ removed }}</span>
        </span>
      </button>
      <router-link
        v-if="others"
        to="/conversations"
        class="btn btn-ghost btn-xs shrink-0"
        :title="`${others} other conversation${others === 1 ? '' : 's'} changed this file`"
        :aria-label="`${others} other conversation${others === 1 ? '' : 's'} changed ${name}`"
        @click="filterByFile(file.path)"
      >Also in {{ others }}</router-link>
    </div>
    <ol v-if="open" class="ml-5 mb-1">
      <li v-for="(edit, i) in file.edits" :key="edit.toolCall.id">
        <div class="flex items-center gap-2 text-xs">
          <button
            class="flex-1 min-w-0 flex items-center gap-2 min-h-7 px-2 rounded text-left cursor-pointer hover:bg-base-300"
            :aria-expanded="openEdits.has(edit.toolCall.id)"
            @click="toggleEdit(edit.toolCall.id)"
          >
            <time class="shrink-0 text-base-content/70 tabular-nums">{{ formatTime(edit.toolCall.createdAt) }}</time>
            <span class="truncate flex-1 font-mono text-base-content/70">{{ firstChange(edit.toolCall) }}</span>
            <span v-if="stats[i]" class="shrink-0 tabular-nums">
              <span class="text-success">+{{ stats[i]!.added }}</span>
              <span class="text-error ml-1">−{{ stats[i]!.removed }}</span>
            </span>
          </button>
          <button class="btn btn-ghost btn-xs shrink-0" @click="$emit('goTo', edit.turnKey, edit.toolCall.id)">Go to</button>
        </div>
        <div v-if="openEdits.has(edit.toolCall.id)" class="mx-2 my-1 text-xs">
          <DiffViewer v-if="edit.toolCall.name === 'Edit'" :input="edit.toolCall.input" :output="null" />
          <CodeViewer v-else-if="edit.toolCall.name === 'Write'" :input="edit.toolCall.input" :output="null" toolName="Write" />
          <JsonFallbackViewer v-else :input="edit.toolCall.input" :output="null" />
        </div>
      </li>
    </ol>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { ChevronRight } from '@lucide/vue';
import { filterByFile } from '../composables/useConversationBrowser';
import type { ToolCallRow } from '../types';
import { formatTime } from '../utils/content-parser';
import { editStats, shortFolder, type ChangedFile } from '../utils/turn-helpers';
import CodeViewer from './tool-viewers/CodeViewer.vue';
import DiffViewer from './tool-viewers/DiffViewer.vue';
import JsonFallbackViewer from './tool-viewers/JsonFallbackViewer.vue';

const props = defineProps<{
  file: ChangedFile;
  project: string | null;
  /** How many other conversations changed it */
  others?: number;
}>();

defineEmits<{
  goTo: [turnKey: string, toolCallId: string];
}>();

const open = ref(false);
const openEdits = reactive(new Set<string>());
function toggleEdit(id: string) {
  if (!openEdits.delete(id)) openEdits.add(id);
}

const name = computed(() => props.file.path.slice(props.file.path.lastIndexOf('/') + 1));
const folder = computed(() => shortFolder(props.file.path, props.project));
const stats = computed(() => props.file.edits.map((e) => editStats(e.toolCall)));
const added = computed(() => stats.value.reduce((n, s) => n + (s?.added ?? 0), 0));
const removed = computed(() => stats.value.reduce((n, s) => n + (s?.removed ?? 0), 0));

/** The first line an edit wrote that was not there before. */
function firstChange(tc: ToolCallRow): string {
  if (tc.name === 'Write') return 'Whole file written';
  const input = tc.input as Record<string, unknown> | null;
  const before = new Set(String(input?.old_string ?? '').split('\n').map((l) => l.trim()));
  const after = String(input?.new_string ?? '').split('\n').map((l) => l.trim());
  return after.find((l) => l && !before.has(l)) ?? (after.join('').length < [...before].join('').length ? 'Lines removed' : tc.name);
}
</script>
