import { describe, it, expect } from 'vitest';
import { groupTurns } from '../../src/composables/useGroupedTurns';
import type { ConversationRow, MessageRow, MessageTokenUsage, Reread, ToolCallRow, ToolStatsRow } from '../../src/types';
import { conversationsCsv } from '../../src/utils/csv';
import { filterMemory } from '../../src/utils/memory';
import { groupTools } from '../../src/utils/tool-groups';
import { breakLength, breakLines, changedFiles, costliestTurns, editStats, isFailedCall, toolTarget, workingTime } from '../../src/utils/turn-helpers';

const at = (minute: number) => new Date(Date.UTC(2026, 0, 1, 10, minute)).toISOString();
const msg = (id: string, role: string, minute: number, content: string | null = 'x') =>
  ({ id, role, content, thinking: null, model: null, createdAt: at(minute) }) as MessageRow;
const call = (o: Partial<ToolCallRow>) =>
  ({ id: 't', messageId: 'a1', name: 'Bash', input: {}, output: null, status: 'success', duration: null, createdAt: at(1), ...o }) as ToolCallRow;

describe('workingTime', () => {
  it('leaves out waiting for the user and long gaps', () => {
    const messages = [
      msg('u1', 'user', 0),
      msg('a1', 'assistant', 5), // +5
      msg('u2', 'user', 12), // waiting for the user
      msg('a2', 'assistant', 14), // +2
      msg('a3', 'assistant', 44), // longer than 15 minutes
      msg('r1', 'user', 45, ''), // a tool result, not the user: +1
    ];
    expect(workingTime(messages, [])).toBe(8 * 60_000);
  });
});

describe('tool calls', () => {
  it('names what a call works on', () => {
    expect(toolTarget(call({ input: { command: 'pnpm test\nsecond line' } }))).toBe('pnpm test');
    expect(toolTarget(call({ input: { file_path: '/a/b.ts', content: 'x' } }))).toBe('/a/b.ts');
    expect(toolTarget(call({ input: null as never }))).toBe('');
  });

  it('counts edited lines, also past the diff limit', () => {
    const edit = (before: string, after: string) => editStats(call({ name: 'Edit', input: { old_string: before, new_string: after } }));
    expect(edit('a\nb\nc', 'a\nB\nB2\nc')).toEqual({ added: 2, removed: 1 });
    expect(edit('a', 'a')).toEqual({ added: 0, removed: 0 });
    expect(edit('x', Array.from({ length: 800 }, (_, i) => `l${i}`).join('\n'))).toEqual({ added: 800, removed: 1 });
    expect(editStats(call({ name: 'Write', input: { content: 'a\nb\n' } }))).toEqual({ added: 2, removed: 0 });
    expect(editStats(call({}))).toBeNull();
  });

  it('counts a failed sub-agent as a failure', () => {
    expect(isFailedCall(call({ status: 'error' }))).toBe(true);
    expect(isFailedCall(call({ subagentSummary: { status: 'error' } as never }))).toBe(true);
    expect(isFailedCall(call({ status: 'rejected' }))).toBe(false);
  });
});

describe('files and costs of a conversation', () => {
  const turns = groupTurns(
    [msg('u1', 'user', 0), msg('a1', 'assistant', 1), msg('u2', 'user', 3), msg('a2', 'assistant', 4)],
    [
      call({ id: 't1', name: 'Edit', input: { file_path: '/a.ts', old_string: 'a', new_string: 'b' } }),
      call({ id: 't2', name: 'Edit', status: 'error', input: { file_path: '/failed.ts', old_string: 'a', new_string: 'b' } }),
      call({ id: 't3', messageId: 'a2', name: 'Write', input: { file_path: '/a.ts', content: 'b' }, createdAt: at(4) }),
      call({ id: 't4', name: 'Read', input: { file_path: '/read.ts' } }),
    ],
    [],
  );

  it('lists each changed file once, with all its edits', () => {
    expect(changedFiles(turns).map((f) => [f.path, f.edits.map((e) => [e.turnKey, e.toolCall.id])])).toEqual([
      ['/a.ts', [['a1', 't1'], ['a2', 't3']]],
    ]);
  });

  it('puts the most expensive turn first and leaves out free ones', () => {
    const usage = { a1: { cost: 0 }, a2: { cost: 3 } } as unknown as Record<string, MessageTokenUsage>;
    expect(costliestTurns(turns, usage).map((t) => [t.key, t.cost])).toEqual([['a2', 3]]);
  });
});

describe('breaks', () => {
  const reread = (messageId: string, previous: number, o: Partial<Reread> = {}): Reread =>
    ({ messageId, at: at(200), previousAt: at(previous), reason: 'break', gapMinutes: 130, cacheMinutes: 60, tokens: 310_000, cost: 2.48, cachedCost: 0.12, ...o });
  const turns = groupTurns([
    msg('u1', 'user', 0), msg('a1', 'assistant', 1), msg('a2', 'assistant', 5),
    msg('u2', 'user', 140), msg('a3', 'assistant', 141), msg('a4', 'assistant', 300),
  ], []);

  it('puts the line above the message that ended the break', () => {
    const lines = breakLines(turns, [reread('a3', 5), reread('a4', 141), reread('a2', 1, { reason: 'unknown' }), reread('gone', 5)]);
    expect([...lines].map(([key, l]) => [key, l.map((x) => x.during)])).toEqual([['u2', [false]], ['a3', [true]]]);
  });

  it('says why a turn was expensive', () => {
    const usage = (cost: number, outputCost = 0) => ({ inputTokens: 0, outputTokens: 21_000, cacheReadTokens: 80_000, cacheCreationTokens: 0, cost, outputCost }) as MessageTokenUsage;
    const why = (u: Record<string, MessageTokenUsage>, ...r: Reread[]) => costliestTurns(turns, u, r)[0].reason;
    expect(why({ a3: usage(4) }, reread('a3', 5))).toBe('After a break of 2 h 10 min. $2.36 of it for reading 310k tokens again');
    expect(why({ a3: usage(4) }, reread('a3', 5, { reason: 'unknown' }))).toContain('No visible reason');
    expect(why({ a3: usage(40, 30) }, reread('a3', 5))).toBe('Long output: 21k tokens'); // the break was a small part
    expect(why({ a3: usage(4), a4: usage(4) })).toBe('Long conversation: about 80k tokens read in each of 2 steps');
  });

  it('writes the length of a break', () => {
    expect([12, 120, 130, 5000].map(breakLength)).toEqual(['12 min', '2 h', '2 h 10 min', '3 days']);
  });
});

describe('groupTools', () => {
  it('puts the tools of an MCP server together', () => {
    const stats = (name: string, total: number, failure = 0) => ({ name, total, failure }) as ToolStatsRow;
    const groups = groupTools([
      stats('Bash', 9, 1), stats('mcp__claude_ai_Google_Calendar__list_events', 2, 1), stats('mcp__claude_ai_Google_Calendar__create_event', 5),
    ]);
    expect(groups.map((g) => [g.name, g.total, g.failure, g.tools.map((t) => t.name)])).toEqual([
      ['Bash', 9, 1, []],
      ['Google Calendar', 7, 1, ['create_event', 'list_events']],
    ]);
  });
});

describe('conversationsCsv', () => {
  it('quotes text and keeps spreadsheets from running it as a formula', () => {
    const row = { id: 'c1', date: at(0), title: '=1+1, "quoted"', project: '-demo', agent: 'claude-code', model: null, inputTokens: 5, outputTokens: 6, cacheReadTokens: 7, cacheCreationTokens: 8, cost: 1.25 } as ConversationRow;
    const [header, line] = conversationsCsv([row]).split('\r\n');
    expect(header.split(',')).toHaveLength(11);
    expect(line).toContain(`"'=1+1, ""quoted"""`);
    expect(line).toContain("'-demo");
    expect(line.endsWith(',5,6,7,8,1.25')).toBe(true);
  });
});

describe('filterMemory', () => {
  it('finds text in files and whole projects by name', () => {
    const file = (name: string, content: string) => ({ name, content });
    const projects = [
      { project: '-p-shop', name: 'shop', path: '', files: [file('a.md', 'Tax rules'), file('b.md', 'Colours')] },
      { project: '-p-atlas', name: 'atlas', path: '', files: [file('c.md', 'Maps')] },
    ];
    expect(filterMemory(projects, 'tax').map((p) => p.files.map((f) => f.name))).toEqual([['a.md']]);
    expect(filterMemory(projects, 'SHOP')[0].files).toHaveLength(2);
    expect(filterMemory(projects, 'none')).toEqual([]);
  });
});
