<template>
  <div v-if="open">
    <button class="btn btn-ghost btn-sm -ml-2 mb-2" @click="$emit('open', null)"><ArrowLeft class="w-4 h-4" aria-hidden="true" />All skills</button>
    <div class="text-xs text-base-content/70 font-mono break-all">{{ open.path }}</div>
    <h2 class="mt-3 text-lg font-bold wrap-anywhere">{{ open.name }}</h2>
    <p class="mt-1 text-sm">{{ open.description }}</p>
    <dl class="flex flex-wrap gap-x-6 gap-y-2 my-4 text-xs text-base-content/70 [&_dd]:text-base [&_dd]:font-semibold [&_dd]:text-base-content">
      <div class="flex flex-col-reverse"><dt>used</dt><dd>{{ usesText(open) }}</dd></div>
      <div v-if="open.lastUsed" class="flex flex-col-reverse"><dt>last used</dt><dd>{{ relativeDate(open.lastUsed) }}</dd></div>
      <div class="flex flex-col-reverse"><dt>from</dt><dd>{{ open.source }}</dd></div>
      <div class="flex flex-col-reverse"><dt>started by</dt><dd>{{ open.manual ? 'You only' : 'You or Claude' }}</dd></div>
    </dl>
    <div class="thinking-content memory-content pt-3 border-t border-base-content/10" v-html="html" @click.prevent></div>
  </div>

  <div v-else>
    <h2 class="text-base font-bold">Skills in {{ project }}</h2>
    <p class="mb-2 text-xs text-base-content/70">How often each was used counts every project.</p>
    <table class="table table-sm">
      <thead>
        <tr><th>Skill</th><th class="hidden @md:table-cell">From</th><th class="text-right">Used</th><th class="hidden @lg:table-cell">Last used</th></tr>
      </thead>
      <tbody>
        <tr v-for="s in sorted" :key="s.name" class="hover:bg-base-300 cursor-pointer" @click="$emit('open', s.name)">
          <td class="max-w-0 w-full">
            <button class="block max-w-full truncate font-medium text-left hover:underline" :title="s.name" @click.stop="$emit('open', s.name)">{{ s.name }}</button>
            <span class="block truncate text-xs text-base-content/70" :title="s.description">{{ s.description }}</span>
          </td>
          <td class="hidden @md:table-cell whitespace-nowrap">{{ s.source }}</td>
          <td class="text-right tabular-nums" :class="{ 'text-base-content/70': !s.uses }">{{ s.uses || 'never' }}</td>
          <td class="hidden @lg:table-cell whitespace-nowrap text-base-content/70">{{ s.lastUsed ? relativeDate(s.lastUsed) : '–' }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ArrowLeft } from '@lucide/vue';
import { relativeDate } from '../utils/dates';
import { parseFrontmatter } from '../utils/memory';
import { renderMarkdown } from '../utils/render-markdown';
import type { Skill } from '../utils/context';

const props = defineProps<{
  skills: Skill[];
  project: string;
  /** The name of the open skill, or null for the list */
  selected: string | null;
}>();
defineEmits<{ open: [name: string | null] }>();

const sorted = computed(() => [...props.skills].sort((a, b) => b.uses - a.uses || a.name.localeCompare(b.name)));
const open = computed(() => props.skills.find((s) => s.name === props.selected));
const html = computed(() => renderMarkdown(parseFrontmatter(open.value?.content ?? '').body, true));

const usesText = (s: Skill) => (s.uses === 0 ? 'Never' : s.uses === 1 ? 'Once' : `${s.uses} times`);
</script>
