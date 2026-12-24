import type { Granularity, ProjectCostPoint } from '../types';
import { periodsBetween } from './dates';

export interface ProjectCosts {
  periods: string[];
  /** Cost of every project in each period */
  byProject: Record<string, number[]>;
  /** The most expensive projects, then the sum of all the others */
  series: { name: string; costs: number[]; other: boolean }[];
}

const sum = (values: number[]) => values.reduce((a, b) => a + b, 0);

/** Hidden projects are never named, but their cost stays in the total. */
export function groupProjectCosts(points: ProjectCostPoint[], granularity: Granularity, hidden: string[], top: number): ProjectCosts {
  const used = points.map((p) => p.period).sort();
  const periods = used.length > 0 ? periodsBetween(used[0], used[used.length - 1], granularity) : [];
  const byProject: Record<string, number[]> = Object.create(null); // a project can have any name
  for (const { period, project, cost } of points) {
    (byProject[project] ??= periods.map(() => 0))[periods.indexOf(period)] += cost;
  }

  const ranked = Object.entries(byProject)
    .filter(([, costs]) => sum(costs) > 0)
    .sort(([, a], [, b]) => sum(b) - sum(a));
  const named = ranked.filter(([name]) => !hidden.includes(name)).slice(0, top);
  const others = ranked.filter((entry) => !named.includes(entry));

  const series = named.map(([name, costs]) => ({ name, costs, other: false }));
  if (others.length > 0) {
    series.push({
      name: `${others.length} other project${others.length === 1 ? '' : 's'}`,
      costs: periods.map((_, i) => sum(others.map(([, costs]) => costs[i]))),
      other: true,
    });
  }
  return { periods, byProject, series };
}
