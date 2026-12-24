import { describe, it, expect } from 'vitest';
import {
  getPreviewSnippet,
  calculateDuration,
  formatMs,
  previewText,
  outputText,
  toolTarget,
  expensiveStep,
  costReason,
  isTemporaryFile,
  shortFolder,
  getLastTextContent,
  getToolSummary,
  extractFilenames,
  truncateAtWordBoundary,
  parseAskAnswers,
} from '../../src/utils/turn-helpers';
import type { AssistantTurn, AssistantGroup, Turn } from '../../src/composables/useGroupedTurns';
import type { MessageRow, ToolCallRow } from '../../src/types';

function makeMessage(overrides: Partial<MessageRow> = {}): MessageRow {
  return {
    id: 'msg-1',
    role: 'assistant',
    content: null,
    thinking: null,
    createdAt: '2026-01-01T00:00:00Z',
    model: 'claude-3',
    ...overrides,
  };
}

function makeToolCall(overrides: Partial<ToolCallRow> = {}): ToolCallRow {
  return {
    id: 'tc-1',
    messageId: 'msg-1',
    name: 'Read',
    input: {},
    output: 'file contents',
    status: 'success',
    duration: 500,
    createdAt: '2026-01-01T00:00:01Z',
    ...overrides,
  };
}

function makeAssistantTurn(
  messageOverrides: Partial<MessageRow> = {},
  toolCalls: ToolCallRow[] = [],
): AssistantTurn {
  return {
    type: 'assistant',
    message: makeMessage(messageOverrides),
    toolCalls,
  };
}

function makeGroup(
  turns: AssistantTurn[],
): AssistantGroup {
  return {
    type: 'assistant-group',
    turns,
    model: 'claude-3',
    messageCount: turns.length,
    toolCallCount: turns.reduce((s, t) => s + t.toolCalls.length, 0),
    firstTimestamp: turns[0]?.message.createdAt ?? '2026-01-01T00:00:00Z',
    lastTimestamp: turns[turns.length - 1]?.message.createdAt ?? '2026-01-01T00:00:00Z',
  };
}

// ── getPreviewSnippet ─────────────────────────────────────────

describe('getPreviewSnippet', () => {
  it('returns first line of assistant text truncated to 80 chars', () => {
    const longText = 'A'.repeat(100);
    const turn = makeAssistantTurn({ content: longText });
    const snippet = getPreviewSnippet(turn);
    expect(snippet.length).toBeLessThanOrEqual(83); // 80 + '...'
    expect(snippet.endsWith('...')).toBe(true);
  });

  it('returns full first line if under 80 chars', () => {
    const turn = makeAssistantTurn({ content: 'Hello world' });
    expect(getPreviewSnippet(turn)).toBe('Hello world');
  });

  it('strips XML tags from content before extracting snippet', () => {
    const turn = makeAssistantTurn({ content: '<antThinking>plan</antThinking>Here is the result' });
    const snippet = getPreviewSnippet(turn);
    expect(snippet).not.toContain('<antThinking>');
    expect(snippet).toContain('Here is the result');
  });

  it('falls back to tool summary when text is null', () => {
    const turn = makeAssistantTurn({ content: null }, [
      makeToolCall({ name: 'Read' }),
      makeToolCall({ id: 'tc-2', name: 'Edit' }),
      makeToolCall({ id: 'tc-3', name: 'Bash' }),
    ]);
    expect(getPreviewSnippet(turn)).toBe('Used Read, Edit, Bash (3 tool calls)');
  });

  it('falls back to tool summary when text is empty string', () => {
    const turn = makeAssistantTurn({ content: '' }, [
      makeToolCall({ name: 'Read' }),
    ]);
    expect(getPreviewSnippet(turn)).toBe('Used Read (1 tool call)');
  });

  it('returns "Empty response" when no text and no tool calls', () => {
    const turn = makeAssistantTurn({ content: null }, []);
    expect(getPreviewSnippet(turn)).toBe('Empty response');
  });

  it('handles content with only XML tags (empty after stripping)', () => {
    const turn = makeAssistantTurn(
      { content: '<antThinking/><result/>' },
      [makeToolCall({ name: 'Bash' })],
    );
    expect(getPreviewSnippet(turn)).toBe('Used Bash (1 tool call)');
  });

  it('takes only first line of multi-line content', () => {
    const turn = makeAssistantTurn({ content: 'First line\nSecond line\nThird line' });
    expect(getPreviewSnippet(turn)).toBe('First line');
  });
});

// ── calculateDuration ─────────────────────────────────────────

describe('calculateDuration', () => {
  it('returns formatted duration when tool calls exist', () => {
    const turn = makeAssistantTurn(
      { createdAt: '2026-01-01T00:00:00Z' },
      [makeToolCall({ createdAt: '2026-01-01T00:00:02Z', duration: 500 })],
    );
    // Duration = (TC createdAt + TC duration) - assistant createdAt
    // = (2000 + 500) - 0 = 2500ms = "2s"
    const result = calculateDuration(turn);
    expect(result).toBe('2s');
  });

  it('uses last tool call when multiple exist', () => {
    const turn = makeAssistantTurn(
      { createdAt: '2026-01-01T00:00:00Z' },
      [
        makeToolCall({ id: 'tc-1', createdAt: '2026-01-01T00:00:01Z', duration: 100 }),
        makeToolCall({ id: 'tc-2', createdAt: '2026-01-01T00:00:05Z', duration: 1000 }),
      ],
    );
    // Duration = (5000 + 1000) - 0 = 6000ms = "6s"
    const result = calculateDuration(turn);
    expect(result).toBe('6s');
  });

  it('returns formatted duration from next turn timestamp when no tool calls', () => {
    const turn = makeAssistantTurn({ createdAt: '2026-01-01T00:00:00Z' }, []);
    const nextTurn: Turn = {
      type: 'user',
      message: makeMessage({ id: 'msg-2', role: 'user', createdAt: '2026-01-01T00:00:03Z' }),
    };
    const result = calculateDuration(turn, nextTurn);
    expect(result).toBe('3s');
  });

  it('returns null when no tool calls and no next turn', () => {
    const turn = makeAssistantTurn({ createdAt: '2026-01-01T00:00:00Z' }, []);
    expect(calculateDuration(turn)).toBeNull();
  });

  it('returns "--" for negative durations', () => {
    const turn = makeAssistantTurn({ createdAt: '2026-01-01T00:00:10Z' }, []);
    const nextTurn: Turn = {
      type: 'user',
      message: makeMessage({ id: 'msg-2', role: 'user', createdAt: '2026-01-01T00:00:05Z' }),
    };
    expect(calculateDuration(turn, nextTurn)).toBe('--');
  });

  it('handles tool call with null duration', () => {
    const turn = makeAssistantTurn(
      { createdAt: '2026-01-01T00:00:00Z' },
      [makeToolCall({ createdAt: '2026-01-01T00:00:03Z', duration: null })],
    );
    // Duration = (3000 + 0) - 0 = 3000ms = "3s"
    expect(calculateDuration(turn)).toBe('3s');
  });
});

// ── formatMs ──────────────────────────────────────────────────

describe('formatMs', () => {
  it('formats <1000ms as "Xms"', () => {
    expect(formatMs(500)).toBe('500ms');
    expect(formatMs(0)).toBe('0ms');
    expect(formatMs(999)).toBe('999ms');
  });

  it('formats 1000-59999ms as "Xs"', () => {
    expect(formatMs(1000)).toBe('1s');
    expect(formatMs(2500)).toBe('2s');
    expect(formatMs(59999)).toBe('59s');
  });

  it('formats 60000+ as "Xm Ys"', () => {
    expect(formatMs(60000)).toBe('1m 0s');
    expect(formatMs(90000)).toBe('1m 30s');
    expect(formatMs(125000)).toBe('2m 5s');
  });

  it('counts hours from one hour on', () => {
    expect(formatMs(3_600_000)).toBe('1h 0m');
    expect(formatMs(9_699_000)).toBe('2h 41m');
  });
});

// ── previewText ───────────────────────────────────────────────

describe('previewText', () => {
  const lines = Array.from({ length: 30 }, (_, i) => `line ${i + 1}`);

  it('leaves short text alone', () => {
    expect(previewText('one\ntwo')).toEqual({ text: 'one\ntwo', lines: 2, cut: false });
  });

  it('shows the first 20 lines, or the last 20 of a failed command', () => {
    expect(previewText(lines.join('\n'))).toEqual({ text: lines.slice(0, 20).join('\n'), lines: 30, cut: true });
    expect(previewText(lines.join('\n'), true).text).toBe(lines.slice(10).join('\n'));
  });

  it('cuts one enormous line as well', () => {
    const result = previewText(`${'x'.repeat(9000)}END`, true);
    expect(result.cut).toBe(true);
    expect(result.text.endsWith('END')).toBe(true);
    expect(result.text.length).toBe(4000);
  });
});

describe('outputText', () => {
  it('gives text for every kind of result', () => {
    expect(outputText(null)).toBe('');
    expect(outputText('done')).toBe('done');
    expect(outputText({ a: 1 })).toBe('{\n  "a": 1\n}');
    expect(outputText(0)).toBe('0');
  });
});

describe('toolTarget', () => {
  const bash = (input: unknown) => toolTarget(makeToolCall({ name: 'Bash', input }));

  it('uses the description of a command', () => {
    expect(bash({ command: 'cd /x && npm test', description: 'Run the tests' })).toBe('Run the tests');
  });

  it('leaves out the change of folder when there is none', () => {
    expect(bash({ command: 'cd "/Users/me/my app" && npm test' })).toBe('npm test');
    expect(bash({ command: 'cd /x' })).toBe('cd /x');
  });
});

describe('expensive steps', () => {
  const usage = (cost: number, cacheCreationTokens = 0) => ({ inputTokens: 1, outputTokens: 1, cacheReadTokens: 0, cacheCreationTokens, cost });

  it('are far above the usual step, and at least a dollar', () => {
    expect(expensiveStep({ a: usage(0.01), b: usage(0.02), c: usage(5) })).toBe(1);
    expect(expensiveStep({ a: usage(0.5), b: usage(0.5), c: usage(13) })).toBe(5);
  });

  it('give a reason only when there is one', () => {
    expect(costReason(usage(13, 400_000))).toContain('of context again');
    expect(costReason(usage(13))).toBeNull();
  });
});

describe('files', () => {
  it('tells temporary files from the project\'s own', () => {
    expect(isTemporaryFile('/private/tmp/agent/scratchpad/a.py')).toBe(true);
    expect(isTemporaryFile('/Users/me/shop/tmp/a.py')).toBe(false);
  });

  it('shortens the folder to the part inside the project', () => {
    expect(shortFolder('/Users/me/code/shop/src/pages/a.vue', 'shop')).toBe('src/pages');
    expect(shortFolder('/Users/me/code/shop/a.vue', 'shop')).toBe('');
    expect(shortFolder('/Users/me/notes/a.md', 'shop')).toBe('~/notes');
  });
});

// ── getLastTextContent ────────────────────────────────────────

describe('getLastTextContent', () => {
  it('returns stripped content of last turn with text', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: 'First response' }),
      makeAssistantTurn({ content: 'Second response' }),
    ]);
    expect(getLastTextContent(group)).toBe('Second response');
  });

  it('skips turns with null content and returns last with text', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: 'Only text turn' }),
      makeAssistantTurn({ content: null }, [makeToolCall()]),
    ]);
    expect(getLastTextContent(group)).toBe('Only text turn');
  });

  it('returns null for tool-only groups', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [makeToolCall()]),
      makeAssistantTurn({ content: null }, [makeToolCall({ id: 'tc-2' })]),
    ]);
    expect(getLastTextContent(group)).toBeNull();
  });

  it('strips XML tags from content', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: '<antThinking>plan</antThinking>Clean text here' }),
    ]);
    const result = getLastTextContent(group);
    expect(result).not.toContain('<antThinking>');
    expect(result).toContain('Clean text here');
  });

  it('returns null when content is only XML tags', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: '<antThinking/><result/>' }),
    ]);
    expect(getLastTextContent(group)).toBeNull();
  });
});

// ── getToolSummary ────────────────────────────────────────────

describe('getToolSummary', () => {
  it('returns "Assistant response" for groups with no tool calls', () => {
    const group = makeGroup([makeAssistantTurn({ content: 'hi' })]);
    expect(getToolSummary(group)).toBe('Assistant response');
  });

  it('returns verb-based summary for file tools', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Read' }),
        makeToolCall({ id: 'tc-2', name: 'Read' }),
        makeToolCall({ id: 'tc-3', name: 'Read' }),
        makeToolCall({ id: 'tc-4', name: 'Edit' }),
        makeToolCall({ id: 'tc-5', name: 'Edit' }),
      ]),
    ]);
    expect(getToolSummary(group)).toBe('Read 3 files, Edited 2 files');
  });

  it('handles Bash tool with command pluralization', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Bash' }),
      ]),
    ]);
    expect(getToolSummary(group)).toBe('Ran 1 command');
  });

  it('handles multiple Bash commands', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Bash' }),
        makeToolCall({ id: 'tc-2', name: 'Bash' }),
      ]),
    ]);
    expect(getToolSummary(group)).toBe('Ran 2 commands');
  });

  it('handles mixed tools with parenthetical counts', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Grep' }),
        makeToolCall({ id: 'tc-2', name: 'Grep' }),
      ]),
    ]);
    expect(getToolSummary(group)).toBe('Searched (2)');
  });

  it('uses tool name as fallback for unknown tools', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'CustomTool' }),
      ]),
    ]);
    expect(getToolSummary(group)).toBe('CustomTool (1)');
  });
});

// ── extractFilenames ──────────────────────────────────────────

describe('extractFilenames', () => {
  it('extracts basenames from file_path in tool inputs', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Read', input: { file_path: '/src/utils/helpers.ts' } }),
        makeToolCall({ id: 'tc-2', name: 'Edit', input: { file_path: '/src/App.vue' } }),
      ]),
    ]);
    const files = extractFilenames(group);
    expect(files).toContain('helpers.ts');
    expect(files).toContain('App.vue');
  });

  it('extracts basenames from path field', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Glob', input: { path: '/src/components' } }),
      ]),
    ]);
    expect(extractFilenames(group)).toContain('components');
  });

  it('deduplicates file names', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Read', input: { file_path: '/src/App.vue' } }),
        makeToolCall({ id: 'tc-2', name: 'Edit', input: { file_path: '/src/App.vue' } }),
      ]),
    ]);
    expect(extractFilenames(group)).toEqual(['App.vue']);
  });

  it('ignores non-file tools like Bash', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: null }, [
        makeToolCall({ name: 'Bash', input: { command: 'ls' } }),
      ]),
    ]);
    expect(extractFilenames(group)).toEqual([]);
  });

  it('returns empty array when no file tools present', () => {
    const group = makeGroup([
      makeAssistantTurn({ content: 'hi' }),
    ]);
    expect(extractFilenames(group)).toEqual([]);
  });
});

// ── truncateAtWordBoundary ────────────────────────────────────

describe('truncateAtWordBoundary', () => {
  it('returns text unchanged if under limit', () => {
    expect(truncateAtWordBoundary('hello world', 100)).toBe('hello world');
  });

  it('cuts at nearest whitespace within 50 chars of limit', () => {
    const text = 'word '.repeat(30); // 150 chars
    const result = truncateAtWordBoundary(text, 100);
    expect(result.length).toBeLessThanOrEqual(100);
    expect(result.endsWith(' ')).toBe(false); // should not end with trailing space after slice
  });

  it('hard cuts at limit if no whitespace within 50 chars', () => {
    const text = 'A'.repeat(200); // no spaces
    const result = truncateAtWordBoundary(text, 100);
    expect(result.length).toBe(100);
  });

  it('handles exact limit length', () => {
    const text = 'A'.repeat(100);
    expect(truncateAtWordBoundary(text, 100)).toBe(text);
  });
});

describe('parseAskAnswers', () => {
  const out = 'Your questions have been answered: "Pick one?"="Raise to $2 (Recommended)", "Which, "quoted"?"="A, B". You can now continue with these answers in mind.';
  it('extracts each answer, including comma-joined multi-select and quoted questions', () => {
    expect(parseAskAnswers(out, ['Pick one?', 'Which, "quoted"?', 'Missing?'])).toEqual({
      'Pick one?': 'Raise to $2 (Recommended)',
      'Which, "quoted"?': 'A, B',
    });
  });
  it('returns empty for non-string output', () => {
    expect(parseAskAnswers(null, ['x'])).toEqual({});
  });
});
