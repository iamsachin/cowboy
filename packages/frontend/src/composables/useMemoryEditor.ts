import { computed, reactive, ref, watch, type Ref } from 'vue';
import { useToast } from './useToast';
import { API_BASE } from '../utils/api-base';

interface Draft {
  text: string;
  /** What the file held when editing began. It may only be replaced while it still holds this. */
  base: string;
}

/** Unsaved text by file path. Kept while the app runs, also when the page is left. */
const drafts = reactive(new Map<string, Draft>());
const nameOf = (path: string) => path.split('/').pop()!;

/** Resolves to false if the file has changed or is gone, throws if it can't be saved. */
async function write(path: string, content: string, expected: string): Promise<boolean> {
  const res = await fetch(`${API_BASE}/api/memory`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ path, content, expected }),
  });
  if (res.status === 409 || res.status === 404) return false;
  if (!res.ok) throw new Error(`Request failed: ${res.status}`);
  return true;
}

/** Editing the file at `path`. `files` holds every file by its path, or null while they load. */
export function useMemoryEditor(
  files: Ref<Map<string, { content: string }> | null>,
  path: Ref<string>,
  refresh: () => Promise<void>,
) {
  const toast = useToast();
  const saving = ref(false);

  const onDisk = computed(() => files.value?.get(path.value)?.content);
  const draft = computed(() => drafts.get(path.value));

  const isUnsaved = (file: string) => {
    const d = drafts.get(file);
    return !!d && d.text !== d.base;
  };
  /** Whether a folder has a file with unsaved text */
  const isUnsavedIn = (folder: string) => [...drafts.keys()].some((file) => file.startsWith(`${folder}/`) && isUnsaved(file));
  const dirty = computed(() => !!draft.value && draft.value.text !== draft.value.base);
  /** The file is no longer what the user started from: the user decides which text stays. */
  const conflict = computed<'changed' | 'deleted' | null>(() => {
    if (!dirty.value || !files.value || onDisk.value === draft.value!.base) return null;
    return onDisk.value == null ? 'deleted' : 'changed';
  });
  const canSave = computed(() => dirty.value && !conflict.value && !saving.value);

  function edit() {
    if (onDisk.value != null) drafts.set(path.value, { text: onDisk.value, base: onDisk.value });
  }
  function discard() {
    drafts.delete(path.value);
  }
  function keepMine() {
    if (draft.value && onDisk.value != null) draft.value.base = onDisk.value;
  }

  // Text the user has not touched follows the file, and is dropped when they move on
  watch(onDisk, (content) => {
    if (!draft.value || dirty.value || !files.value) return;
    if (content == null) discard();
    else edit();
  });
  function dropUntouched() {
    if (!dirty.value) discard();
  }

  /** Writes and shows the new text. False, with the current text loaded, if the file was changed meanwhile. */
  async function replace(file: string, content: string, expected: string): Promise<boolean> {
    const done = await write(file, content, expected);
    const entry = files.value?.get(file);
    if (done && entry) entry.content = content;
    const loaded = refresh(); // also replaces a load that began before the change
    if (!done) await loaded;
    return done;
  }

  async function undo(file: string, content: string, expected: string) {
    try {
      if (await replace(file, content, expected)) toast.success('Change undone', nameOf(file));
      else toast.error("Couldn't undo the change", `${nameOf(file)} has changed since.`);
    } catch {
      toast.error("Couldn't undo the change", `${nameOf(file)} is as you saved it.`, { label: 'Try again', run: () => undo(file, content, expected) });
    }
  }

  /** Resolves to true once the text is in the file. */
  async function save(): Promise<boolean> {
    if (!canSave.value) return false;
    const file = path.value;
    const { text, base } = draft.value!;
    // A text field turns every line ending into \n
    const content = base.includes('\r\n') ? text.replace(/\r?\n/g, '\r\n') : text;
    saving.value = true;
    try {
      if (!(await replace(file, content, base))) {
        // Usually the page now asks which text to keep
        if (!conflict.value) toast.error("Couldn't save the file", 'Your text is still on the page.');
        return false;
      }
      drafts.delete(file);
      toast.success('Saved', nameOf(file), { label: 'Undo', run: () => undo(file, base, content) });
      return true;
    } catch {
      toast.error("Couldn't save the file", 'Your text is still on the page.');
      return false;
    } finally {
      saving.value = false;
    }
  }

  return { draft, dirty, conflict, canSave, saving, isUnsaved, isUnsavedIn, edit, discard, keepMine, dropUntouched, save };
}
