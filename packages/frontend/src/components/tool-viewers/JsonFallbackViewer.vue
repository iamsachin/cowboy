<template>
  <div class="space-y-3">
    <div>
      <div class="text-xs text-base-content/70 mb-1">Input</div>
      <LongText :text="outputText(input) || '(none)'" />
    </div>
    <div v-if="result.trim()">
      <div class="text-xs text-base-content/70 mb-1">Output</div>
      <LongText :text="result" :from-end="failed" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { outputText } from '../../utils/turn-helpers';
import LongText from '../LongText.vue';

const props = defineProps<{
  input: unknown;
  output: unknown;
  failed?: boolean;
}>();

const result = computed(() => outputText(props.output));
</script>
