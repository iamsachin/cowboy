<template>
  <div v-if="!isValidInput">
    <JsonFallbackViewer :input="input" :output="output" />
  </div>
  <div v-else>
    <!-- Command in terminal-styled block -->
    <div class="bg-base-300 rounded-lg p-3 font-mono text-xs">
      <span class="text-base-content/70 select-none">$ </span>
      <span class="whitespace-pre-wrap break-words">{{ command }}</span>
    </div>

    <LongText v-if="result.trim()" class="mt-2" :text="result" :from-end="failed" />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { outputText } from '../../utils/turn-helpers';
import LongText from '../LongText.vue';
import JsonFallbackViewer from './JsonFallbackViewer.vue';

const props = defineProps<{
  input: unknown;
  output: unknown;
  failed?: boolean;
}>();

const isValidInput = computed(() => !!props.input && typeof props.input === 'object' && 'command' in props.input);
const command = computed(() => String((props.input as Record<string, unknown>).command ?? ''));
const result = computed(() => outputText(props.output));
</script>
