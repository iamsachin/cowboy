<template>
  <!-- Always in the page, so screen readers announce what is added to it -->
  <div class="toast toast-end z-50" aria-live="polite">
    <TransitionGroup name="toast-fade">
      <div
        v-for="toast in toasts"
        :key="toast.id"
        class="flex items-start gap-2.5 w-85 max-w-full p-3 rounded-box bg-base-100 border border-base-content/15 shadow-lg text-sm whitespace-normal"
        :role="toast.type === 'error' ? 'alert' : undefined"
      >
        <span
          class="grid place-items-center w-8 h-8 shrink-0 rounded-full"
          :class="toast.type === 'error' ? 'bg-error/15 text-error' : 'bg-success/15 text-success'"
          aria-hidden="true"
        >
          <component :is="toast.type === 'error' ? CircleAlert : CircleCheck" class="w-4 h-4" />
        </span>
        <div class="flex-1 min-w-0 wrap-anywhere">
          <p class="font-semibold">{{ toast.title }}</p>
          <p class="text-xs text-base-content/70">{{ toast.detail }}</p>
          <button v-if="toast.action" class="btn btn-xs mt-2" @click="runAction(toast)">{{ toast.action.label }}</button>
        </div>
        <button class="btn btn-ghost btn-xs btn-square shrink-0" aria-label="Close message" @click="removeToast(toast.id)">
          <X class="w-3 h-3" aria-hidden="true" />
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<script setup lang="ts">
import { useToast, type Toast } from '../composables/useToast';
import { CircleAlert, CircleCheck, X } from 'lucide-vue-next';

const { toasts, removeToast } = useToast();

function runAction(toast: Toast) {
  removeToast(toast.id);
  toast.action?.run();
}
</script>

<style scoped>
.toast-fade-enter-active,
.toast-fade-leave-active {
  transition: opacity 0.3s ease, transform 0.3s ease;
}

.toast-fade-enter-from,
.toast-fade-leave-to {
  opacity: 0;
  transform: translateX(20px);
}
</style>
