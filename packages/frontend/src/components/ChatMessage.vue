<template>
  <!-- Image-only message: compact attachment badge, no header/bubble -->
  <div v-if="isImageOnly" class="flex justify-end ml-auto max-w-[85%] -mt-2">
    <div class="flex items-center gap-1 text-xs text-base-content/70 px-3 py-0.5">
      <ImageIcon class="w-3.5 h-3.5" />
      <span>{{ imageCount }} image{{ imageCount > 1 ? 's' : '' }} attached</span>
    </div>
  </div>

  <!-- Normal message with content -->
  <div v-else class="flex flex-col items-end ml-auto max-w-[85%]">
    <div class="text-xs text-base-content/70 mb-1">
      You
      <time class="ml-1">{{ formatTime(message.createdAt) }}</time>
    </div>
    <div class="bg-primary/20 text-base-content border border-primary/40 rounded-lg px-3 py-2 text-sm whitespace-normal break-words max-w-full">
      <template v-if="commandParts">
        <p class="whitespace-pre-wrap">
          <span class="font-mono font-semibold bg-info/20 rounded px-1.5 py-0.5 mr-1">{{ commandParts.command }}</span>
          <span v-if="shownArgs"> {{ shownArgs }}</span>
        </p>
        <button v-if="commandParts.args.length > TRUNCATE_LIMIT" class="min-h-6 text-xs underline mt-1" @click.stop="showFull = !showFull">
          {{ showFull ? 'Show less' : 'Show more' }}
        </button>
      </template>
      <template v-else-if="message.content != null">
        <template v-for="(block, idx) in parsedContent" :key="idx">
          <p v-if="block.type === 'text'" class="whitespace-pre-wrap" v-html="linkify(block.content)"></p>
          <CodeBlock
            v-else
            :code="block.content"
            :language="block.language"
          />
        </template>
        <div v-if="imageCount > 0" class="flex items-center gap-1 text-xs text-base-content/70" :class="{ 'mt-1': parsedContent.length > 0 }">
          <ImageIcon class="w-3.5 h-3.5" />
          <span>{{ imageCount }} image{{ imageCount > 1 ? 's' : '' }} attached</span>
        </div>
        <button
          v-if="isLong"
          class="min-h-6 text-xs underline mt-1"
          @click.stop="showFull = !showFull"
        >
          {{ showFull ? 'Show less' : 'Show more' }}
        </button>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { ImageIcon } from 'lucide-vue-next';
import DOMPurify from 'dompurify';
import type { MessageRow } from '../types';
import CodeBlock from './CodeBlock.vue';
import { parseContent, formatTime } from '../utils/content-parser';
import { extractCommandParts, highlightSlashCommands } from '../utils/content-sanitizer';
import { useOpenItem } from '../composables/useOpenItem';
import { truncateAtWordBoundary } from '../utils/turn-helpers';

const IMAGE_RE = /\[Image: source: [^\]]+\]/g;
const URL_RE = /(https?:\/\/[^\s<>"')\]]+)/g;

function linkify(text: string): string {
  const escaped = text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const highlighted = highlightSlashCommands(escaped);
  const linked = highlighted.replace(URL_RE, '<a href="$1" target="_blank" rel="noopener noreferrer" class="link link-info break-all">$1</a>');
  return DOMPurify.sanitize(linked, { ALLOWED_TAGS: ['a', 'span'], ALLOWED_ATTR: ['href', 'target', 'rel', 'class'] });
}

const props = defineProps<{
  message: MessageRow;
}>();

const TRUNCATE_LIMIT = 500;
const showFull = useOpenItem(() => props.message.id);

const isLong = computed(() => {
  return (props.message.content?.length ?? 0) > TRUNCATE_LIMIT;
});

const displayContent = computed(() => {
  if (!props.message.content) return null;
  if (!isLong.value || showFull.value) return props.message.content;
  return truncateAtWordBoundary(props.message.content, TRUNCATE_LIMIT);
});

const commandParts = computed(() => {
  if (!props.message.content) return null;
  return extractCommandParts(props.message.content);
});

const shownArgs = computed(() => {
  const args = commandParts.value?.args ?? '';
  return showFull.value ? args : truncateAtWordBoundary(args, TRUNCATE_LIMIT);
});

const imageCount = computed(() => {
  if (!props.message.content) return 0;
  return (props.message.content.match(IMAGE_RE) || []).length;
});

const parsedContent = computed(() => {
  if (displayContent.value == null) return [];
  // Strip image references from content before parsing
  const cleaned = displayContent.value.replace(IMAGE_RE, '').trim();
  if (!cleaned) return [];
  return parseContent(cleaned);
});

const isImageOnly = computed(() => {
  return imageCount.value > 0 && parsedContent.value.length === 0 && !commandParts.value;
});
</script>
