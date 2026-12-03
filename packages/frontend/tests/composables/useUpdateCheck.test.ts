import { describe, it, expect, vi, afterEach } from 'vitest';
import { isNewer, useUpdateCheck } from '../../src/composables/useUpdateCheck';

afterEach(() => vi.unstubAllGlobals());

function stubFetch(latest: string | null) {
  vi.stubGlobal('fetch', vi.fn(async (url: string) =>
    url.includes('/api/health')
      ? { ok: true, json: async () => ({ version: '3.7.0' }) }
      : { ok: latest !== null, status: 403, json: async () => ({ tag_name: `v${latest}` }) }));
}

describe('useUpdateCheck', () => {
  it('compares versions by number', () => {
    expect(isNewer('3.10.0', '3.9.9')).toBe(true);
    expect(isNewer('4.0.0', '3.9.9')).toBe(true);
    expect(isNewer('3.7.0', '3.7.0')).toBe(false);
    expect(isNewer('3.6.9', '3.7.0')).toBe(false);
  });

  it('offers a newer release, and clears the offer when up to date', async () => {
    stubFetch('3.8.0');
    const { updateVersion, checkForUpdates } = useUpdateCheck();
    await checkForUpdates();
    expect(updateVersion.value).toBe('3.8.0');

    stubFetch('3.7.0');
    await checkForUpdates();
    expect(updateVersion.value).toBeNull();
  });

  it('stops checking after a failure', async () => {
    stubFetch(null);
    const { checking, checkForUpdates } = useUpdateCheck();
    await checkForUpdates();
    expect(checking.value).toBe(false);
  });
});
