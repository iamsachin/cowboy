<template>
  <div v-if="!url">
    <JsonFallbackViewer :input="input" :output="output" />
  </div>
  <div v-else class="space-y-2">
    <div class="bg-base-300 rounded-lg p-3 space-y-1">
      <div class="font-mono break-all text-info select-all">{{ url }}</div>
      <div v-if="prompt" class="text-base-content/70 whitespace-pre-wrap break-words">{{ prompt }}</div>
    </div>
    <div v-if="result.trim()">
      <div class="thinking-content bg-base-300 rounded-lg p-3" v-html="renderMarkdown(all ? result : preview.text)"></div>
      <button v-if="preview.cut || all" class="btn btn-xs btn-ghost mt-1" @click.stop="all = !all">{{ showAllLabel(all, preview.lines) }}</button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { renderMarkdown } from '../../utils/render-markdown';
import { outputText, previewText, showAllLabel } from '../../utils/turn-helpers';
import { useShowAll } from '../../composables/useOpenItem';
import JsonFallbackViewer from './JsonFallbackViewer.vue';

const props = defineProps<{ input: unknown; output: unknown }>();

const inp = computed(() => (props.input ?? {}) as Record<string, unknown>);
const url = computed(() => (typeof inp.value.url === 'string' ? inp.value.url : ''));
const prompt = computed(() => (typeof inp.value.prompt === 'string' ? inp.value.prompt : ''));
const result = computed(() => outputText(props.output));
const preview = computed(() => previewText(result.value));
const all = useShowAll();
</script>

<style>
@import '../../styles/markdown-content.css';
</style>
