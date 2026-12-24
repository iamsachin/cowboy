<template>
  <div v-if="!pattern">
    <JsonFallbackViewer :input="input" :output="output" />
  </div>
  <div v-else class="space-y-2">
    <div class="bg-base-300 rounded-lg p-3 font-mono space-y-1">
      <div class="break-all"><span class="text-violet-400 select-none">{{ toolName === 'Glob' ? 'glob ' : '/' }}</span>{{ pattern }}<span v-if="toolName !== 'Glob'" class="text-violet-400 select-none">/</span></div>
      <div v-if="params.length" class="flex flex-wrap gap-1.5">
        <span v-for="[k, v] in params" :key="k" class="badge badge-xs badge-ghost">{{ k }}: {{ v }}</span>
      </div>
    </div>
    <div v-if="result.trim()">
      <div class="text-base-content/70 mb-1">{{ lineCount }} line{{ lineCount === 1 ? '' : 's' }}</div>
      <LongText :text="result" :from-end="failed" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { outputText } from '../../utils/turn-helpers';
import LongText from '../LongText.vue';
import JsonFallbackViewer from './JsonFallbackViewer.vue';

const props = defineProps<{ input: unknown; output: unknown; toolName: string; failed?: boolean }>();

const inp = computed(() => (props.input ?? {}) as Record<string, unknown>);
const pattern = computed(() => (typeof inp.value.pattern === 'string' ? inp.value.pattern : ''));
// Everything besides the pattern (path, glob, type, output_mode, -i, ...) shown as chips
const params = computed(() =>
  Object.entries(inp.value)
    .filter(([k, v]) => k !== 'pattern' && v != null && v !== '')
    .map(([k, v]) => [k, String(v)] as [string, string]),
);
const result = computed(() => outputText(props.output));
const lineCount = computed(() => result.value.split('\n').filter(Boolean).length);
</script>
