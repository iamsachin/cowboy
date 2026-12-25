import { computed, reactive, ref, watch, type Ref } from 'vue';
import { useToast } from './useToast';
import { API_BASE } from '../utils/api-base';
import type { ProjectMemory } from '../utils/memory';

interface Draft {
  text: string;
  /** What the file held when editing began. It may only be replaced while it still holds this. */
  base: string;
}

/** Unsaved text by file path. Kept while the app runs, also when the page is left. */
const drafts = reactive(new Map<string, Draft>());
const pathOf = (project: string, file: string) => `${project}/${file}`;

/** Resolves to false if the file has changed or is gone, throws if it can't be saved. */
async function write(project: string, file: string, content: string, expected: string): Promise<boolean> {
  const res = await fetch(`${API_BASE}/api/memory`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ project, file, content, expected }),
  });
  if (res.status === 409 || res.status === 404) return false;
  if (!res.ok) throw new Error(`Request failed: ${res.status}`);
  return true;
}

/** Editing the selected memory file. `selected.project` is the path of the project's memory folder. */
export function useMemoryEditor(
  data: Ref<ProjectMemory[] | null>,
  selected: Ref<{ project: string; file: string } | null>,
  refresh: () => Promise<void>,
) {
  const toast = useToast();
  const saving = ref(false);

  const find = (project: string, file: string) => data.value?.find((p) => p.path === project)?.files.find((f) => f.name === file);
  const path = computed(() => (selected.value ? pathOf(selected.value.project, selected.value.file) : ''));
  const onDisk = computed(() => selected.value && find(selected.value.project, selected.value.file)?.content);
  const draft = computed(() => drafts.get(path.value));

  const isUnsaved = (project: string, file: string) => {
    const d = drafts.get(pathOf(project, file));
    return !!d && d.text !== d.base;
  };
  const dirty = computed(() => !!draft.value && draft.value.text !== draft.value.base);
  /** The file is no longer what the user started from: the user decides which text stays. */
  const conflict = computed<'changed' | 'deleted' | null>(() => {
    if (!dirty.value || !data.value || onDisk.value === draft.value!.base) return null;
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
    if (!draft.value || dirty.value) return;
    if (content == null) discard();
    else edit();
  });
  function dropUntouched() {
    if (!dirty.value) discard();
  }

  /** Writes and shows the new text. False, with the current text loaded, if the file was changed meanwhile. */
  async function replace(project: string, file: string, content: string, expected: string): Promise<boolean> {
    const done = await write(project, file, content, expected);
    const entry = find(project, file);
    if (done && entry) entry.content = content;
    void refresh(); // also replaces a load that began before the change
    return done;
  }

  async function undo(project: string, file: string, content: string, expected: string) {
    try {
      if (await replace(project, file, content, expected)) toast.success('Change undone', file);
      else toast.error("Couldn't undo the change", `${file} has changed since.`);
    } catch {
      toast.error("Couldn't undo the change", `${file} is as you saved it.`, { label: 'Try again', run: () => undo(project, file, content, expected) });
    }
  }

  /** Resolves to true once the text is in the file. */
  async function save(): Promise<boolean> {
    if (!canSave.value) return false;
    const { project, file } = selected.value!;
    const { text, base } = draft.value!;
    // A text field turns every line ending into \n
    const content = base.includes('\r\n') ? text.replace(/\r?\n/g, '\r\n') : text;
    saving.value = true;
    try {
      if (!(await replace(project, file, content, base))) return false;
      drafts.delete(pathOf(project, file));
      toast.success('Saved', file, { label: 'Undo', run: () => undo(project, file, base, content) });
      return true;
    } catch {
      toast.error("Couldn't save the file", 'Your text is still on the page.');
      return false;
    } finally {
      saving.value = false;
    }
  }

  return { draft, dirty, conflict, canSave, saving, isUnsaved, edit, discard, keepMine, dropUntouched, save };
}
