import { describe, expect, it } from 'vitest';
import { summarizeRate } from '../../src/composables/useTokenRate';

const minutes = (...outputTokens: number[]) =>
  outputTokens.map((n, i) => ({ minute: `2026-12-25T10:0${i}`, inputTokens: 9, outputTokens: n }));

describe('summarizeRate', () => {
  it('averages the last 5 minutes, so a quiet minute does not read as idle', () => {
    expect(summarizeRate(minutes(900, 100, 200, 300, 400, 0)).perMinute).toBe(200);
    expect(summarizeRate(minutes(900, 0, 0, 0, 0, 0)).perMinute).toBe(0);
  });

  it('adds up two minutes per bar', () => {
    expect(summarizeRate(minutes(1, 2, 3, 4)).bars).toEqual([
      { minute: '2026-12-25T10:00', tokens: 3 },
      { minute: '2026-12-25T10:02', tokens: 7 },
    ]);
  });
});
