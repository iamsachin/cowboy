import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { ref, effectScope } from 'vue';

// --- Mocks ---

const wsCallbacks = new Map<string, Set<Function>>();
const fire = (type: string) => wsCallbacks.get(type)?.forEach((cb) => cb({}));
vi.mock('../../src/composables/useWebSocket', () => ({
  useWebSocket: () => ({
    state: ref('connected'),
    reconnectAttempt: ref(0),
    on: vi.fn((type: string, cb: Function) => {
      wsCallbacks.set(type, (wsCallbacks.get(type) ?? new Set()).add(cb));
      return () => wsCallbacks.get(type)?.delete(cb);
    }),
  }),
}));

vi.mock('../../src/composables/useDateRange', () => ({
  useDateRange: () => ({
    dateRange: ref({ from: '2026-03-01', to: '2026-03-10' }),
  }),
}));

function makeResponse(ids: string[]) {
  return {
    ok: true,
    json: async () => ({
      rows: ids.map((id) => ({
        id,
        date: '2026-03-10',
        agent: 'claude',
        title: null,
        project: null,
        model: null,
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
        cost: 0,
        savings: 0,
      })),
      total: ids.length,
      page: 1,
      limit: 20,
    }),
  };
}

describe('useConversationBrowser', () => {
  let fetchSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.useFakeTimers();
    vi.resetModules();
    wsCallbacks.clear();
    fetchSpy = vi.fn().mockResolvedValue(makeResponse(['A', 'B']));
    globalThis.fetch = fetchSpy as any;
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  /** Requests for the list itself, not for the filter options. */
  const listCalls = () => fetchSpy.mock.calls.map((c) => String(c[0])).filter((u) => u.includes('/conversations?'));

  async function createComposable() {
    const mod = await import('../../src/composables/useConversationBrowser');
    const scope = effectScope();
    let result: ReturnType<typeof mod.useConversationBrowser>;
    scope.run(() => {
      result = mod.useConversationBrowser();
    });
    // Flush initial fetch
    await vi.runAllTimersAsync();
    fetchSpy.mockClear();
    return { result: result!, scope };
  }

  it('debounces WS refetch at 500ms', async () => {
    await createComposable();

    fire('conversation:created');
    await vi.advanceTimersByTimeAsync(300);
    expect(listCalls()).toHaveLength(0);

    fire('conversation:created');
    await vi.advanceTimersByTimeAsync(500);

    // Only one fetch: debounced
    expect(listCalls()).toHaveLength(1);
  });

  it('does not reset page on WS refetch', async () => {
    const { result } = await createComposable();

    result.page.value = 3;
    fire('conversation:created');
    await vi.advanceTimersByTimeAsync(500);

    expect(result.page.value).toBe(3);
  });

  it('tracks newIds after WS refetch', async () => {
    const { result } = await createComposable();

    fetchSpy.mockResolvedValue(makeResponse(['C', 'A', 'B']));
    fire('conversation:created');
    await vi.advanceTimersByTimeAsync(500);

    expect(result.newIds.value.has('C')).toBe(true);
    expect(result.newIds.value.has('A')).toBe(false);
  });

  it('cleans up debounce timer on scope dispose', async () => {
    const clearTimeoutSpy = vi.spyOn(globalThis, 'clearTimeout');
    const { scope } = await createComposable();

    // Fire a WS event to create a pending debounce timer
    fire('conversation:created');

    clearTimeoutSpy.mockClear();
    scope.stop();

    expect(clearTimeoutSpy).toHaveBeenCalled();
  });

  it('keeps filters, page and rows after leaving and coming back', async () => {
    const first = await createComposable();
    first.result.project.value = 'demo';
    await vi.runAllTimersAsync();
    first.result.page.value = 2;
    await vi.runAllTimersAsync();
    first.scope.stop();

    const { result } = await createComposable();
    expect(result.project.value).toBe('demo');
    expect(result.page.value).toBe(2);
    expect(result.data.value?.rows).toHaveLength(2);
  });

  it('goes back to page 1 with a single request when a filter changes', async () => {
    const { result } = await createComposable();
    result.page.value = 3;
    await vi.runAllTimersAsync();
    fetchSpy.mockClear();

    result.project.value = 'demo';
    await vi.runAllTimersAsync();
    expect(listCalls()).toHaveLength(1);
    expect(listCalls()[0]).toContain('page=1');
    expect(listCalls()[0]).toContain('project=demo');
  });

  it('ignores the date range for starred conversations', async () => {
    const { result } = await createComposable();
    result.starredOnly.value = true;
    await vi.runAllTimersAsync();
    expect(listCalls()[0]).toContain('from=2020-01-01');
    expect(listCalls()[0]).toContain('starred=true');
  });

  it('shows the conversations that changed a file, whatever their date', async () => {
    const { result } = await createComposable();
    result.project.value = 'demo';
    const { filterByFile } = await import('../../src/composables/useConversationBrowser');
    filterByFile('/code/shop/src/cart.ts');
    await vi.runAllTimersAsync();
    expect(listCalls().at(-1)).toContain('from=2020-01-01');
    expect(listCalls().at(-1)).toContain('file=%2Fcode%2Fshop%2Fsrc%2Fcart.ts');
    expect(listCalls().at(-1)).not.toContain('project=');
    result.clearFilters();
    expect(result.file.value).toBe('');
    await vi.runAllTimersAsync(); // the list loads again
  });

  it('reports a failed load, but not a failed live update', async () => {
    const { result } = await createComposable();
    fetchSpy.mockResolvedValue({ ok: false, status: 500 });
    fire('conversation:created');
    await vi.runAllTimersAsync();
    expect(result.error.value).toBeNull();
    expect(result.data.value?.rows).toHaveLength(2);

    result.reload();
    await vi.runAllTimersAsync();
    expect(result.error.value).toContain('500');
  });
});
