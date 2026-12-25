<template>
  <div v-if="onlyFixes" class="flex gap-3 py-3">
    <span class="grid place-items-center w-8 h-8 shrink-0 rounded-full bg-success/15 text-success"><Check class="w-4 h-4" aria-hidden="true" /></span>
    <div>
      <h2 class="font-medium">{{ unreleased ? 'The next version' : `Cowboy ${latest.version}` }} has fixes only</h2>
      <ul class="mt-1 pl-4 list-disc space-y-1 text-[13px]"><li v-for="item in latest.fixed" :key="item">{{ item }}</li></ul>
    </div>
  </div>
  <div v-else class="flex items-center gap-3 py-3">
    <img src="/cowboy-icon.png" alt="" class="w-10 h-10 rounded-[10px]" />
    <div>
      <h2 class="text-[17px] font-bold leading-tight">What's new in {{ unreleased ? 'the next version' : `Cowboy ${latest.version}` }}</h2>
      <p class="text-xs text-base-content/70">{{ unreleased ? 'You have it already; it is not released yet.' : 'You have this version.' }}</p>
    </div>
  </div>

  <div v-if="featured && current" class="py-3">
    <h3 v-if="latest !== featured" class="mb-2 text-xs font-semibold text-base-content/70">Latest new features, from {{ featured.version }}</h3>
    <div :id="panelId" :role="several ? 'tabpanel' : undefined" :aria-label="several ? current.name : undefined">
      <img :src="pictureOf(current.name, isDark)" alt="" class="block w-full aspect-[950/534] object-cover rounded-xl border border-base-content/15" />
    </div>
    <div
      v-if="several"
      ref="tabs"
      class="grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] gap-1.5 mt-2.5"
      role="tablist"
      aria-label="New features"
      @keydown="onKey"
    >
      <button
        v-for="(feature, i) in featured.features"
        :key="feature.name"
        type="button"
        role="tab"
        :aria-selected="i === index"
        :aria-controls="panelId"
        :tabindex="i === index ? 0 : -1"
        class="px-2.5 py-2 rounded-xl text-left text-[12.5px] font-semibold leading-snug cursor-pointer"
        :class="i === index ? 'bg-primary/25 inset-ring-[1.5px] inset-ring-primary' : 'bg-base-content/6 hover:bg-base-content/12'"
        @click="index = i"
      >{{ feature.name }}</button>
    </div>
    <!-- Room for the longest text, so the lists below stay where they are -->
    <div class="grid px-0.5 pt-2.5 text-[13px]" aria-live="polite">
      <p v-for="(feature, i) in featured.features" :key="feature.name" class="col-start-1 row-start-1" :class="{ invisible: i !== index }">
        <b>{{ feature.title }}</b> <span class="text-base-content/70">{{ feature.text }}</span>
      </p>
    </div>
  </div>

  <div v-for="release in listed" :key="release.version" class="grid grid-cols-[repeat(auto-fit,minmax(min(14rem,100%),1fr))] gap-x-6 gap-y-3 py-3">
    <div v-for="[title, items] in lists(release)" :key="title">
      <h3 class="mb-1 text-xs font-semibold text-base-content/70">{{ title }}</h3>
      <ul class="pl-4 list-disc space-y-1 text-[13px]"><li v-for="item in items" :key="item">{{ item }}</li></ul>
    </div>
  </div>

  <details v-if="earlier.length">
    <summary class="py-2.5 text-[13px] font-medium cursor-pointer">Earlier versions</summary>
    <div v-for="release in earlier" :key="release.version" class="pb-3">
      <h3 class="text-[13px] font-semibold">{{ release.version }}</h3>
      <div class="thinking-content text-[13px] [&_ul]:list-disc [&_ul]:pl-4" v-html="renderMarkdown(release.body)"></div>
    </div>
  </details>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId } from 'vue';
import { Check } from '@lucide/vue';
import { useTheme } from '../composables/useTheme';
import { pictureOf, useWhatsNew } from '../composables/useWhatsNew';
import type { Release } from '../utils/changelog';
import { renderMarkdown } from '../utils/render-markdown';

const { isDark } = useTheme();
const { releases, latest, featured, markSeen } = useWhatsNew();
onMounted(markSeen);

const unreleased = latest.version === 'Unreleased';
const onlyFixes = latest.features.length + latest.added.length === 0 && latest.fixed.length > 0;
// The fixes of a release with nothing else are already at the top
const listed = [...new Set([latest, featured])].filter((r): r is Release => !!r && !(r === latest && onlyFixes) && lists(r).length > 0);
const earlier = releases.filter((r) => r !== latest && r !== featured);

function lists(release: Release): [string, string[]][] {
  const all: [string, string[]][] = [[release.features.length ? 'Also new' : 'New', release.added], ['Fixed', release.fixed]];
  return all.filter(([, items]) => items.length > 0);
}

const panelId = useId();
const tabs = ref<HTMLElement | null>(null);
const index = ref(0);
const current = computed(() => featured?.features[index.value]);
const count = featured?.features.length ?? 0;
const several = count > 1;

function onKey(e: KeyboardEvent) {
  const next = { ArrowRight: (index.value + 1) % count, ArrowLeft: (index.value + count - 1) % count, Home: 0, End: count - 1 }[e.key];
  if (next === undefined) return;
  e.preventDefault();
  index.value = next;
  nextTick(() => tabs.value?.querySelector<HTMLElement>('[aria-selected=true]')?.focus());
}
</script>
