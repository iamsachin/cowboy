<template>
  <div class="relative group/long">
    <button
      class="btn btn-xs btn-ghost absolute top-1 right-1 opacity-0 group-hover/long:opacity-100 focus-visible:opacity-100 transition-opacity"
      :aria-label="copied ? 'Copied' : 'Copy'"
      @click.stop="copy"
    >
      <Check v-if="copied" class="w-3 h-3 text-success" aria-hidden="true" />
      <Copy v-else class="w-3 h-3" aria-hidden="true" />
    </button>
    <button v-if="fromEnd && (preview.cut || all)" class="btn btn-xs btn-ghost mb-1" @click.stop="all = !all">{{ toggleLabel }}</button>
    <pre class="bg-base-300 rounded-lg p-3 text-xs whitespace-pre-wrap break-words"><code v-if="json" v-html="json"></code><template v-else>{{ shown }}</template></pre>
    <button v-if="!fromEnd && (preview.cut || all)" class="btn btn-xs btn-ghost mt-1" @click.stop="all = !all">{{ toggleLabel }}</button>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, Copy } from 'lucide-vue-next';
import hljs from 'highlight.js/lib/core';
import jsonLanguage from 'highlight.js/lib/languages/json';
import { previewText, showAllLabel } from '../utils/turn-helpers';
import { useShowAll } from '../composables/useOpenItem';

hljs.registerLanguage('json', jsonLanguage);

/** Text of any length: 20 lines of it, and the rest on request. */
const props = defineProps<{
  text: string;
  /** Shows the last lines first. */
  fromEnd?: boolean;
}>();

const all = useShowAll();
const preview = computed(() => previewText(props.text, props.fromEnd));
const shown = computed(() => (all.value ? props.text : preview.value.text));
const toggleLabel = computed(() => showAllLabel(all.value, preview.value.lines));

const json = computed(() => {
  if (!/^\s*[[{]/.test(props.text)) return null;
  try {
    JSON.parse(props.text);
    return hljs.highlight(shown.value, { language: 'json' }).value;
  } catch {
    return null;
  }
});

const copied = ref(false);
async function copy(): Promise<void> {
  try {
    await navigator.clipboard.writeText(props.text);
    copied.value = true;
    setTimeout(() => { copied.value = false; }, 2000);
  } catch {
    // Clipboard API not available
  }
}
</script>
