<template>
  <div class="my-2">
    <div class="bg-base-300 rounded-lg relative group/code">
      <div class="absolute top-1 right-1 flex rounded-full bg-base-300 opacity-0 group-hover/code:opacity-100 focus-within:opacity-100 transition-opacity">
        <button
          class="btn btn-xs btn-ghost"
          :aria-pressed="wrap"
          :title="wrap ? 'Keep every line on one row' : 'Wrap long lines'"
          @click.stop="toggleWrap"
        >
          <WrapText class="w-3 h-3" :class="{ 'text-primary': wrap }" aria-hidden="true" />
          Wrap
        </button>
        <button class="btn btn-xs btn-ghost" @click.stop="copyCode">
          <Check v-if="copied" class="w-3 h-3 text-success" aria-hidden="true" />
          <Copy v-else class="w-3 h-3" aria-hidden="true" />
          {{ copied ? 'Copied!' : 'Copy' }}
        </button>
      </div>

      <div class="hljs rounded-lg py-3 text-xs leading-relaxed font-mono" :class="{ 'overflow-x-auto': !wrap }">
        <div v-for="(line, i) in lines" :key="i" class="flex" :class="{ 'w-max': !wrap }">
          <span class="w-12 shrink-0 pr-3 text-right text-base-content/70 select-none" aria-hidden="true">{{ (firstLine ?? 1) + i }}</span>
          <!-- A zero-width space keeps the height of an empty line -->
          <code class="pr-4 flex-1 min-w-0" :class="wrap ? 'whitespace-pre-wrap break-words' : 'whitespace-pre'" v-html="line || '&#8203;'"></code>
        </div>
      </div>
    </div>
    <button v-if="preview.cut || all" class="btn btn-xs btn-ghost mt-1" @click.stop="all = !all">
      {{ showAllLabel(all, preview.lines) }}
    </button>
  </div>
</template>

<script lang="ts">
import { ref } from 'vue';

const WRAP_KEY = 'code-wrap';
/** One choice for every code block. */
const wrap = ref(localStorage.getItem(WRAP_KEY) !== 'false');

function toggleWrap(): void {
  wrap.value = !wrap.value;
  localStorage.setItem(WRAP_KEY, String(wrap.value));
}
</script>

<script setup lang="ts">
import { computed } from 'vue';
import { Copy, Check, WrapText } from 'lucide-vue-next';
import hljs from 'highlight.js/lib/core';
import { splitHighlighted } from '../utils/highlight-lines';
import { previewText, showAllLabel } from '../utils/turn-helpers';
import { useShowAll } from '../composables/useOpenItem';

const props = defineProps<{
  code: string;
  language?: string;
  /** Number of the first line, when the code is a part of a file. */
  firstLine?: number;
  /** Shows only the first 20 lines until asked for the rest. */
  short?: boolean;
}>();

const all = useShowAll();
const code = computed(() => props.code.replace(/\n$/, ''));
const preview = computed(() => (props.short ? previewText(code.value) : { text: code.value, lines: 0, cut: false }));

const lines = computed(() => {
  const text = all.value ? code.value : preview.value.text;
  const html = props.language && hljs.getLanguage(props.language)
    ? hljs.highlight(text, { language: props.language, ignoreIllegals: true }).value
    : hljs.highlightAuto(text).value;
  return splitHighlighted(html);
});

const copied = ref(false);

async function copyCode(): Promise<void> {
  try {
    await navigator.clipboard.writeText(props.code);
    copied.value = true;
    setTimeout(() => {
      copied.value = false;
    }, 2000);
  } catch {
    // Clipboard API not available (e.g., non-HTTPS context)
  }
}
</script>
