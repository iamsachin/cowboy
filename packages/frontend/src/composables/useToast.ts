import { ref } from 'vue';

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  title: string;
  detail: string;
  type: 'success' | 'error';
  action?: ToastAction;
}

// Module-level singleton state
const toasts = ref<Toast[]>([]);
let nextId = 1;

function removeToast(id: number) {
  toasts.value = toasts.value.filter((t) => t.id !== id);
}

function success(title: string, detail: string, action?: ToastAction) {
  const id = nextId++;
  toasts.value.push({ id, title, detail, type: 'success', action });
  setTimeout(() => removeToast(id), action ? 8000 : 4000); // time to decide
}

/** Stays until closed: an error the user missed is an error they can't act on. */
function error(title: string, detail: string, action?: ToastAction) {
  toasts.value = toasts.value.filter((t) => t.title !== title); // a retry that fails again replaces its toast
  toasts.value.push({ id: nextId++, title, detail, type: 'error', action });
}

export function useToast() {
  return { toasts, removeToast, success, error };
}
