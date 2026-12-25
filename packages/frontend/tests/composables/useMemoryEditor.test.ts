import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { effectScope, nextTick, ref, type EffectScope } from 'vue';
import { useMemoryEditor } from '../../src/composables/useMemoryEditor';
import { useToast } from '../../src/composables/useToast';

const { toasts } = useToast();
let scope: EffectScope;
let status: number;
let sent: { path: string; content: string; expected: string }[];

function setup(content = 'old') {
  const files = ref<Map<string, { content: string }> | null>(new Map([['/m/a.md', { content }], ['/m/b.md', { content: 'b' }]]));
  const path = ref('/m/a.md');
  const refresh = vi.fn(async () => {});
  const editor = scope.run(() => useMemoryEditor(files, path, refresh))!;
  return { files, path, refresh, editor, file: () => files.value!.get('/m/a.md')! };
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
    expect(editor.isUnsaved('/m/a.md')).toBe(true);
    expect(await editor.save()).toBe(true);
    expect(sent[0]).toMatchObject({ path: '/m/a.md', content: 'new', expected: 'old' });
    expect(file().content).toBe('new');
    expect(editor.draft.value).toBeUndefined();

    toasts.value[0].action!.run();
    await vi.waitFor(() => expect(file().content).toBe('old'));
    expect(sent[1]).toMatchObject({ content: 'old', expected: 'new' });
  });

  it('keeps unsaved text while another file is open, and drops untouched text', async () => {
    const { editor, path } = setup();
    editor.edit();
    editor.draft.value!.text = 'mine';
    editor.dropUntouched();
    path.value = '/m/b.md';
    editor.edit();
    editor.dropUntouched();
    expect(editor.draft.value).toBeUndefined();
    path.value = '/m/a.md';
    expect(editor.draft.value!.text).toBe('mine');
    editor.discard();
  });

  it('asks when the file changed meanwhile, and never overwrites it unasked', async () => {
    const { editor, file, files } = setup();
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
    files.value = null;
    await nextTick();
    expect(editor.conflict.value).toBeNull(); // still loading
    files.value = new Map();
    await nextTick();
    expect(editor.conflict.value).toBe('deleted');
    expect(editor.draft.value!.text).toBe('mine 2');
    editor.discard();
  });

  it('asks instead of reporting an error when the file turns out to have changed', async () => {
    const { editor, refresh, file } = setup();
    status = 409;
    refresh.mockImplementation(async () => void (file().content = 'by Claude'));
    editor.edit();
    editor.draft.value!.text = 'mine';
    expect(await editor.save()).toBe(false);
    expect(editor.conflict.value).toBe('changed');
    expect(toasts.value).toEqual([]);
    editor.discard();
  });

  it.each([404, 409, 500])('keeps the text and says so when the server answers %i', async (code) => {
    const { editor, refresh, file } = setup();
    status = code;
    editor.edit();
    editor.draft.value!.text = 'mine';
    expect(await editor.save()).toBe(false);
    expect(editor.draft.value!.text).toBe('mine');
    expect(file().content).toBe('old');
    expect(refresh).toHaveBeenCalledTimes(code === 500 ? 0 : 1);
    expect(toasts.value.map((t) => t.type)).toEqual(['error']);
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
