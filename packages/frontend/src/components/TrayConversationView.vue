<template>
  <div ref="contentRef" class="flex-1 overflow-y-auto">
    <div v-if="loading" class="flex items-center justify-center h-full">
      <span class="loading loading-spinner loading-md text-primary"></span>
    </div>
    <div v-else-if="data" class="p-3">
      <ConversationDetail
        ref="detailRef"
        :messages="data.messages"
        :toolCalls="data.toolCalls"
        :tokenUsageByMessage="data.tokenUsageByMessage"
        :compactionEvents="data.compactionEvents ?? []"
        :subagentCosts="data.subagentCosts"
        :conversationId="conversationId"
        :newGroupKeys="newGroupKeys"
        :scrollContainerRef="contentRef"
        :isActive="data.conversation.isActive ?? false"
      />
    </div>
    <LoadError v-else-if="error" class="px-3" what="this conversation" @retry="fetchDetail" />
    <div v-else class="flex items-center justify-center h-full text-base-content/70">
      <p class="text-sm">No messages yet</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, nextTick, watch } from 'vue';
import { useConversationDetail } from '../composables/useConversationDetail';
import ConversationDetail from './ConversationDetail.vue';
import LoadError from './LoadError.vue';

const props = defineProps<{
  conversationId: string;
}>();

const contentRef = ref<HTMLElement | null>(null);

const { data, loading, error, fetchDetail, newGroupKeys } = useConversationDetail(props.conversationId);

// Opens at the latest message
const detailRef = ref<InstanceType<typeof ConversationDetail> | null>(null);
watch(loading, (isLoading, wasLoading) => {
  if (wasLoading && !isLoading) nextTick(() => detailRef.value?.goToLatest());
});
</script>
