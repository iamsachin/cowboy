import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { useUpdateCheck } from '../../src/composables/useUpdateCheck';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, json: async () => ({ version: '3.7.0' }) })));
});
afterEach(() => vi.unstubAllGlobals());

describe('useUpdateCheck', () => {
  it('offers a newer release, and clears the offer when up to date', async () => {
    const { updateVersion, checkForUpdates } = useUpdateCheck();
    vi.mocked(invoke).mockResolvedValueOnce('3.8.0');
    await checkForUpdates();
    expect(updateVersion.value).toBe('3.8.0');

    vi.mocked(invoke).mockResolvedValueOnce(null);
    await checkForUpdates();
    expect(updateVersion.value).toBeNull();
  });

  it('stops checking after a failure', async () => {
    vi.mocked(invoke).mockRejectedValueOnce('offline');
    const { checking, checkForUpdates } = useUpdateCheck();
    await checkForUpdates();
    expect(checking.value).toBe(false);
  });

  it('lets the user retry after a failed install', async () => {
    vi.mocked(invoke).mockRejectedValueOnce('bad signature');
    const { installing, installUpdate } = useUpdateCheck();
    await installUpdate();
    expect(invoke).toHaveBeenLastCalledWith('install_update');
    expect(installing.value).toBe(false);
  });
});
