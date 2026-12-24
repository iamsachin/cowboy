import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { formatDay, formatDayRange, formatPeriod, formatSpan, localDay, relativeDate } from '../../src/utils/dates';
import { formatCost, formatTokenCount } from '../../src/utils/format-tokens';
import { dueBudgetAlert, monthPace } from '../../src/composables/useUsageWindow';

vi.mock('../../src/composables/useLiveFetch', () => ({ useLiveFetch: vi.fn() }));

describe('dates', () => {
  beforeEach(() => { vi.useFakeTimers(); vi.setSystemTime(new Date(2026, 11, 24, 15, 0)); });
  afterEach(() => { vi.useRealTimers(); });

  it('uses the local calendar day, also just before and after midnight', () => {
    expect(localDay(new Date(2026, 11, 24, 0, 5))).toBe('2026-12-24');
    expect(localDay(new Date(2026, 11, 24, 23, 55))).toBe('2026-12-24');
  });

  it('writes days and ranges one way', () => {
    expect(formatDay('2026-12-24')).toBe('24 Dec');
    expect(formatDay('2025-12-24')).toBe('24 Dec 2025');
    expect(formatDayRange('2026-12-06', '2026-12-24')).toBe('6 – 24 Dec');
    expect(formatDayRange('2026-11-28', '2026-12-04')).toBe('28 Nov – 4 Dec');
    expect(formatDayRange('2025-12-29', '2026-01-04')).toBe('29 Dec 2025 – 4 Jan 2026');
    expect(formatDayRange('2026-12-24', '2026-12-24')).toBe('24 Dec');
  });

  it('labels chart periods by their granularity', () => {
    expect(formatPeriod('2026-12-14', 'weekly')).toBe('14 – 20 Dec');
    expect(formatPeriod('2026-12-14', 'daily')).toBe('14 Dec');
    expect(formatPeriod('2026-12', 'monthly')).toBe('Dec 2026');
  });

  it('formats spans and relative times', () => {
    expect(formatSpan(40_000)).toBe('40s');
    expect(formatSpan((5 * 60 + 40) * 60_000)).toBe('5h 40m');
    expect(formatSpan(76 * 3_600_000)).toBe('3d 4h');
    expect(relativeDate(new Date(Date.now() - 5 * 60_000).toISOString())).toBe('5m ago');
    expect(relativeDate(new Date(Date.now() - 10 * 86_400_000).toISOString())).toBe('14 Dec');
  });
});

describe('numbers', () => {
  it('shortens tokens without ever showing 1000k', () => {
    expect([842, 12_000, 12_345, 999_999, 4_560_000, 999_999_999, 2_470_000_000].map(formatTokenCount))
      .toEqual(['842', '12k', '12.3k', '1M', '4.6M', '1B', '2.47B']);
  });

  it('writes costs with thousands separators', () => {
    expect(formatCost(1234.56)).toBe('$1,234.56');
    expect(formatCost(0)).toBe('$0.00');
    expect(formatCost(0.0042)).toBe('$0.004');
  });
});

describe('monthly budget', () => {
  it('alerts once per level and month', () => {
    expect(dueBudgetAlert(79, 100, '2026-12', null)).toBeNull();
    expect(dueBudgetAlert(80, 100, '2026-12', null)).toBe(80);
    expect(dueBudgetAlert(90, 100, '2026-12', '2026-12:80')).toBeNull();
    expect(dueBudgetAlert(120, 100, '2026-12', '2026-12:80')).toBe(100);
    expect(dueBudgetAlert(130, 100, '2026-12', '2026-12:100')).toBeNull();
    expect(dueBudgetAlert(85, 100, '2027-01', '2026-12:100')).toBe(80);
    expect(dueBudgetAlert(500, 0, '2026-12', null)).toBeNull();
  });

  it('carries the cost so far on to the end of the month', () => {
    expect(monthPace(50, new Date(2026, 3, 16))).toBeCloseTo(100); // 15 of 30 days
    expect(monthPace(5, new Date(2026, 3, 1, 12))).toBeNull();
  });
});
