import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { effectScope, nextTick, ref, type EffectScope } from 'vue';
import { useMemoryEditor } from '../../src/composables/useMemoryEditor';
import { useToast } from '../../src/composables/useToast';
import type { ProjectMemory } from '../../src/utils/memory';

const { toasts } = useToast();
let scope: EffectScope;
let status: number;
let sent: { file: string; content: string; expected: string }[];

function setup(content = 'old') {
  const data = ref<ProjectMemory[] | null>([
    { project: 'shop', name: 'shop', path: '/m', files: [{ name: 'a.md', content }, { name: 'b.md', content: 'b' }] },
  ]);
  const selected = ref<{ project: string; file: string } | null>({ project: '/m', file: 'a.md' });
  const refresh = vi.fn(async () => {});
  const editor = scope.run(() => useMemoryEditor(data, selected, refresh))!;
  return { data, selected, refresh, editor, file: () => data.value![0].files[0] };
}

beforeEach(() => {
  scope = effectScope();
  status = 204;
  sent = [];
  toasts.value = [];
  vi.stubGlobal('fetch', vi.fn(async (_url: string, init: RequestInit) => {
    sent.push(JSON.parse(init.body as string));
    return { status, ok: status < 400 };
  }));
});
afterEach(() => {
  scope.stop();
  vi.unstubAllGlobals();
});

describe('useMemoryEditor', () => {
  it('saves, shows the new text and can undo it', async () => {
    const { editor, file } = setup();
    editor.edit();
    expect(editor.canSave.value).toBe(false);
    editor.draft.value!.text = 'new';
    expect(editor.isUnsaved('/m', 'a.md')).toBe(true);
    expect(await editor.save()).toBe(true);
    expect(sent[0]).toMatchObject({ file: 'a.md', content: 'new', expected: 'old' });
    expect(file().content).toBe('new');
    expect(editor.draft.value).toBeUndefined();

    toasts.value[0].action!.run();
    await vi.waitFor(() => expect(file().content).toBe('old'));
    expect(sent[1]).toMatchObject({ content: 'old', expected: 'new' });
  });

  it('keeps unsaved text while another file is open, and drops untouched text', async () => {
    const { editor, selected } = setup();
    editor.edit();
    editor.draft.value!.text = 'mine';
    editor.dropUntouched();
    selected.value = { project: '/m', file: 'b.md' };
    editor.edit();
    editor.dropUntouched();
    expect(editor.draft.value).toBeUndefined();
    selected.value = { project: '/m', file: 'a.md' };
    expect(editor.draft.value!.text).toBe('mine');
    editor.discard();
  });

  it('asks when the file changed meanwhile, and never overwrites it unasked', async () => {
    const { editor, file, data } = setup();
    editor.edit();
    file().content = 'by Claude';
    await nextTick();
    expect(editor.draft.value!.text).toBe('by Claude'); // nothing typed yet: follows the file

    editor.draft.value!.text = 'mine';
    file().content = 'by Claude again';
    await nextTick();
    expect(editor.conflict.value).toBe('changed');
    expect(await editor.save()).toBe(false);
    expect(sent).toEqual([]);
    editor.keepMine();
    await editor.save();
    expect(sent[0]).toMatchObject({ content: 'mine', expected: 'by Claude again' });

    editor.edit();
    editor.draft.value!.text = 'mine 2';
    data.value = [];
    await nextTick();
    expect(editor.conflict.value).toBe('deleted');
    expect(editor.draft.value!.text).toBe('mine 2');
    editor.discard();
  });

  it.each([409, 500])('keeps the text when the server answers %i', async (code) => {
    const { editor, refresh, file } = setup();
    status = code;
    editor.edit();
    editor.draft.value!.text = 'mine';
    expect(await editor.save()).toBe(false);
    expect(editor.draft.value!.text).toBe('mine');
    expect(file().content).toBe('old');
    expect(refresh).toHaveBeenCalledTimes(code === 409 ? 1 : 0);
    expect(toasts.value.some((t) => t.type === 'error')).toBe(code === 500);
    editor.discard();
  });

  it('keeps Windows line endings', async () => {
    const { editor } = setup('one\r\ntwo');
    editor.edit();
    editor.draft.value!.text = 'one\ntwo\nthree';
    await editor.save();
    expect(sent[0].content).toBe('one\r\ntwo\r\nthree');
  });
});
