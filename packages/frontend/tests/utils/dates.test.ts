import { describe, expect, it } from 'vitest';
import { shortTime, periodsBetween } from '../../src/utils/dates';

describe('shortTime', () => {
  it('leaves out AM and PM', () => {
    expect(shortTime(new Date(2026, 0, 5, 21, 7).toISOString())).toMatch(/^(9|21):07$/);
    expect(shortTime('not a date')).toBe('');
  });
});

describe('periodsBetween', () => {
  it('includes the periods nothing happened in', () => {
    expect(periodsBetween('2026-12-07', '2026-12-21', 'weekly')).toEqual(['2026-12-07', '2026-12-14', '2026-12-21']);
    expect(periodsBetween('2026-02-27', '2026-03-01', 'daily')).toEqual(['2026-02-27', '2026-02-28', '2026-03-01']);
    expect(periodsBetween('2026-11', '2027-01', 'monthly')).toEqual(['2026-11', '2026-12', '2027-01']);
    expect(periodsBetween('2026-12-07', '2026-12-07', 'weekly')).toEqual(['2026-12-07']);
  });
});
