<template>
  <!-- Always in the page, so screen readers announce what is added to it -->
  <div class="toast toast-end z-50" aria-live="polite">
    <TransitionGroup name="toast-fade">
      <div
        v-for="toast in toasts"
        :key="toast.id"
        class="alert shadow-lg max-w-md whitespace-normal"
        :class="toast.type === 'error' ? 'alert-error' : 'alert-success'"
        :role="toast.type === 'error' ? 'alert' : undefined"
      >
        <span>{{ toast.message }}</span>
        <div class="flex items-center gap-1">
          <button v-if="toast.action" class="btn btn-xs" @click="runAction(toast)">{{ toast.action.label }}</button>
          <button class="btn btn-ghost btn-xs btn-square" aria-label="Close message" @click="removeToast(toast.id)">
            <X class="w-3 h-3" aria-hidden="true" />
          </button>
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<script setup lang="ts">
import { useToast, type Toast } from '../composables/useToast';
import { X } from 'lucide-vue-next';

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
