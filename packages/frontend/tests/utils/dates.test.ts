import { describe, expect, it } from 'vitest';
import { shortTime } from '../../src/utils/dates';

describe('shortTime', () => {
  it('leaves out AM and PM', () => {
    expect(shortTime(new Date(2026, 0, 5, 21, 7).toISOString())).toMatch(/^(9|21):07$/);
    expect(shortTime('not a date')).toBe('');
  });
});
