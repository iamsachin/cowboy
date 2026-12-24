import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { useToast } from '../../src/composables/useToast';
import { useUpdateCheck } from '../../src/composables/useUpdateCheck';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  Channel: class { constructor(public onmessage: (percent: number) => void) {} },
}));

beforeEach(() => {
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, json: async () => ({ version: '3.7.0' }) })));
});
afterEach(() => vi.unstubAllGlobals());

describe('useUpdateCheck', () => {
  it('opens the dialog for a newer release, and closes it when up to date', async () => {
    const { update, dialogOpen, checkForUpdates } = useUpdateCheck();
    vi.mocked(invoke).mockResolvedValueOnce({ version: '3.8.0', notes: '- New' });
    await checkForUpdates();
    expect(update.value?.version).toBe('3.8.0');
    expect(dialogOpen.value).toBe(true);

    vi.mocked(invoke).mockResolvedValueOnce(null);
    await checkForUpdates();
    expect(dialogOpen.value).toBe(false);
  });

  it('reports a failed check only when the user asked for it', async () => {
    const { toasts } = useToast();
    const { checking, checkForUpdates } = useUpdateCheck();
    const before = toasts.value.length;
    vi.mocked(invoke).mockRejectedValueOnce('offline');
    await checkForUpdates({ background: true });
    expect(toasts.value.length).toBe(before);

    vi.mocked(invoke).mockRejectedValueOnce('offline');
    await checkForUpdates();
    expect(toasts.value.length).toBe(before + 1);
    expect(checking.value).toBe(false);
  });

  it('shows progress, and lets the user retry after a failed install', async () => {
    vi.mocked(invoke).mockImplementationOnce(async (_cmd, args) => {
      (args as { onProgress: { onmessage: (p: number) => void } }).onProgress.onmessage(42);
      throw 'bad signature';
    });
    const { installing, progress, dialogError, installUpdate } = useUpdateCheck();
    await installUpdate();
    expect(progress.value).toBe(42);
    expect(dialogError.value).toContain('Could not install');
    expect(installing.value).toBe(false);
  });
});
