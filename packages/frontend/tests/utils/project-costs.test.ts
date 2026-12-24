import { describe, expect, it } from 'vitest';
import { groupProjectCosts } from '../../src/utils/project-costs';

const point = (period: string, project: string, cost: number) => ({ period, project, cost });
const points = [
  point('2026-12-07', 'shop', 5),
  point('2026-12-14', 'shop', 1),
  point('2026-12-14', 'atlas', 4),
  point('2026-12-07', 'secret', 50),
  point('2026-12-07', 'notes', 2),
  point('2026-12-07', 'free', 0),
];

describe('groupProjectCosts', () => {
  it('names the most expensive projects and adds up the others', () => {
    expect(groupProjectCosts(points, 'weekly', [], 2).series).toEqual([
      { name: 'secret', costs: [50, 0], other: false },
      { name: 'shop', costs: [5, 1], other: false },
      { name: '2 other projects', costs: [2, 4], other: true },
    ]);
  });

  it('counts hidden projects without naming them', () => {
    const { series } = groupProjectCosts(points, 'weekly', ['secret'], 3);
    expect(series.map((s) => s.name)).toEqual(['shop', 'atlas', 'notes', '1 other project']);
    expect(series.flatMap((s) => s.costs).reduce((a, b) => a + b)).toBe(62);
  });

  it('keeps one cost per period for every project', () => {
    const { periods, byProject } = groupProjectCosts(points, 'weekly', [], 3);
    expect(periods).toEqual(['2026-12-07', '2026-12-14']);
    expect(byProject.atlas).toEqual([0, 4]);
    expect(groupProjectCosts([], 'weekly', [], 3).series).toEqual([]);
  });
});
