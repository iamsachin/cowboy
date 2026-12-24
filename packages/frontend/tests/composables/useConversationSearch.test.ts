import { describe, it, expect, vi } from 'vitest';
import { effectScope, ref } from 'vue';
import { searchTurns, useConversationSearch } from '../../src/composables/useConversationSearch';
import { groupTurns } from '../../src/composables/useGroupedTurns';
import type { MessageRow, ToolCallRow } from '../../src/types';

const at = (minute: number) => new Date(Date.UTC(2026, 0, 1, 10, minute)).toISOString();
const message = (id: string, role: 'user' | 'assistant', content: string | null, minute: number): MessageRow =>
  ({ id, role, content, thinking: null, model: null, createdAt: at(minute) }) as MessageRow;
const call = (id: string, messageId: string, input: unknown, output: unknown, minute: number): ToolCallRow =>
  ({ id, messageId, name: 'Bash', input, output, status: 'success', duration: null, createdAt: at(minute) }) as ToolCallRow;

const turns = groupTurns(
  [
    message('u1', 'user', 'Where is the Invoice code?', 0),
    message('a1', 'assistant', 'Looking for invoice files.', 1),
    message('a2', 'assistant', 'It is in billing.ts.', 3),
    message('u2', 'user', 'Thanks', 4),
  ],
  [call('t1', 'a1', { command: 'grep -r invoice src' }, 'src/billing.ts: invoice()', 2)],
  [],
);

describe('searchTurns', () => {
  it('finds messages and tool calls, one match each, whatever the case', () => {
    expect(searchTurns(turns, 'INVOICE')).toEqual([
      { turnKey: 'u1', itemId: 'u1', alwaysVisible: true },
      { turnKey: 'a1', itemId: 'a1', alwaysVisible: false },
      { turnKey: 'a1', itemId: 't1', alwaysVisible: false },
    ]);
  });

  it('knows the last answer is shown under a closed turn', () => {
    expect(searchTurns(turns, 'billing.ts')).toContainEqual({ turnKey: 'a1', itemId: 'a2', alwaysVisible: true });
  });

  it('finds nothing for an empty query', () => {
    expect(searchTurns(turns, '  ')).toEqual([]);
  });
});

describe('useConversationSearch', () => {
  function setup(expanded = false) {
    const reveal = vi.fn().mockResolvedValue(null);
    const scope = effectScope();
    const search = scope.run(() =>
      useConversationSearch({ turns: ref(turns), root: ref(null), isExpanded: () => expanded, reveal }),
    )!;
    search.open();
    search.query.value = 'invoice';
    return { search, reveal };
  }

  it('visits every match in order and starts again', async () => {
    const { search, reveal } = setup();
    for (let i = 0; i < 4; i++) await search.goNext();
    expect(reveal.mock.calls.map(([m]) => m.itemId ?? m.turnKey)).toEqual(['u1', 'a1', 't1', 'u1']);
    expect(search.currentMatchDisplay.value).toBe(1);
  });

  it('goes backwards from the start to the last match', async () => {
    const { search } = setup();
    await search.goPrev();
    expect(search.currentMatchDisplay.value).toBe(3);
  });

  it('counts the matches inside closed turns', async () => {
    const closed = setup().search;
    await closed.goNext();
    expect(closed.closedMatches.value).toBe(2);
    const open = setup(true).search;
    await open.goNext();
    expect(open.closedMatches.value).toBe(0);
  });

  it('forgets the search when closed', async () => {
    const { search } = setup();
    await search.goNext();
    search.close();
    expect(search.totalMatches.value).toBe(0);
    expect(search.query.value).toBe('');
  });
});
