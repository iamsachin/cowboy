<template>
  <div v-if="!filePath || !codeContent">
    <JsonFallbackViewer :input="input" :output="output" />
  </div>
  <div v-else>
    <!-- File path header with language badge -->
    <div class="flex items-center gap-2 mb-2">
      <span class="text-xs font-mono text-base-content/70 truncate">{{ filePath }}</span>
      <span v-if="language" class="badge badge-xs badge-ghost">{{ language }}</span>
    </div>

    <!-- Markdown preview toggle -->
    <div v-if="isMarkdownFile" class="flex gap-1 mb-2">
      <button class="btn btn-xs" :class="mode === 'code' ? 'btn-primary' : 'btn-ghost'" @click="mode = 'code'">Code</button>
      <button class="btn btn-xs" :class="mode === 'preview' ? 'btn-primary' : 'btn-ghost'" @click="mode = 'preview'">Preview</button>
    </div>

    <!-- Preview mode -->
    <div v-if="isMarkdownFile && mode === 'preview'" class="thinking-content" v-html="renderedMarkdown"></div>

    <!-- Code display using existing CodeBlock component -->
    <CodeBlock v-else :code="codeContent" :language="language" :first-line="fileLines?.first" short />
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { getLanguageFromPath } from '../../utils/file-lang-map';
import { outputText } from '../../utils/turn-helpers';
import { renderMarkdown } from '../../utils/render-markdown';
import CodeBlock from '../CodeBlock.vue';
import JsonFallbackViewer from './JsonFallbackViewer.vue';

const props = defineProps<{
  input: unknown;
  output: unknown;
  toolName: string;
}>();

const mode = ref<'code' | 'preview'>('code');

const typedInput = computed(() => props.input as Record<string, unknown> | null);

const filePath = computed<string | null>(() => {
  if (!props.input || typeof props.input !== 'object') return null;
  return (typedInput.value?.file_path as string) ?? null;
});

const language = computed<string | undefined>(() => {
  if (!filePath.value) return undefined;
  return getLanguageFromPath(filePath.value);
});

const isMarkdownFile = computed(() => {
  if (!filePath.value) return false;
  const lower = filePath.value.toLowerCase();
  return lower.endsWith('.md') || lower.endsWith('.mdx') || lower.endsWith('.markdown');
});

/** Read puts a number before every line; the code block shows its own. */
const fileLines = computed(() => {
  if (props.toolName !== 'Read' || typeof props.output !== 'string') return null;
  const lines = props.output.split('\n');
  const first = lines[0].match(/^ *(\d+)[\t→]/);
  if (!first) return null;
  return { first: Number(first[1]), text: lines.map((l) => l.replace(/^ *\d+[\t→]/, '')).join('\n') };
});

const codeContent = computed<string | null>(() => {
  if (props.toolName === 'Write') {
    // For Write: display input.content (the written file content)
    if (!props.input || typeof props.input !== 'object') return null;
    const content = typedInput.value?.content;
    if (content == null) return null;
    return typeof content === 'string' ? content : JSON.stringify(content, null, 2);
  }

  // For Read: display output (the file contents read)
  return fileLines.value?.text ?? outputText(props.output);
});

const renderedMarkdown = computed(() => {
  if (!codeContent.value) return '';
  return renderMarkdown(codeContent.value);
});
</script>

<style>
@import '../../styles/markdown-content.css';
</style>
