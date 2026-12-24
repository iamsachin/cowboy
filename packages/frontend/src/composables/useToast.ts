import { ref } from 'vue';

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  message: string;
  type: 'success' | 'error';
  action?: ToastAction;
}

// Module-level singleton state
const toasts = ref<Toast[]>([]);
let nextId = 1;

function removeToast(id: number) {
  toasts.value = toasts.value.filter((t) => t.id !== id);
}

function success(message: string) {
  const id = nextId++;
  toasts.value.push({ id, message, type: 'success' });
  setTimeout(() => removeToast(id), 4000);
}

/** Stays until closed: an error the user missed is an error they can't act on. */
function error(message: string, action?: ToastAction) {
  toasts.value = toasts.value.filter((t) => t.message !== message); // a retry that fails again replaces its toast
  toasts.value.push({ id: nextId++, message, type: 'error', action });
}

export function useToast() {
  return { toasts, removeToast, success, error };
}
