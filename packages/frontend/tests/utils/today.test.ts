import { describe, expect, it } from 'vitest';
import { chatLines, dayChart, limitPace, stepLabel, windowPace } from '../../src/utils/today';

const at = (time: string) => new Date(`2026-12-25T${time}:00`).toISOString();
const ms = (time: string) => Date.parse(at(time));
const step = (name: string, detail: string | null, status: string | null = 'success', time = '10:00') => ({ name, detail, status, at: at(time) });

describe('stepLabel', () => {
  it('tells a running step from a finished one', () => {
    expect(stepLabel(step('Edit', '/src/dates.ts', null))).toBe('Editing dates.ts');
    expect(stepLabel(step('Edit', '/src/dates.ts'))).toBe('Edited dates.ts');
    expect(stepLabel(step('AskUserQuestion', null, null))).toBe('Waiting for your answer');
  });

  it('copes with missing details and unknown tools', () => {
    expect(stepLabel(step('Bash', null))).toBe('Ran a command');
    expect(stepLabel(step('Read', null))).toBe('Read something');
    expect(stepLabel(step('WebFetch', 'not a url'))).toBe('Read not a url');
    expect(stepLabel(step('mcp__computer-use__app_click', null, null))).toBe('Using app click');
  });
});

describe('chatLines', () => {
  const chat = { id: 'c', answeredAt: null, lastAt: at('10:01'), steps: [step('Bash', 'Run the tests', 'error'), step('Read', '/a.ts'), step('Read', '/a.ts'), step('Read', '/b.ts')] };

  it('starts with what is going on now and drops repeated steps', () => {
    expect(chatLines(chat, ms('10:02')).map((l) => [l.text, !!l.failed])).toEqual([['Thinking', false], ['Run the tests', true], ['Read a.ts', false]]);
    expect(chatLines({ ...chat, steps: [step('Bash', 'Build', null), ...chat.steps] }, ms('10:02'))[0]).toMatchObject({ text: 'Build', waiting: false });
  });

  it('waits for the user only once the answer has settled', () => {
    const answered = { ...chat, answeredAt: at('10:01') };
    expect(chatLines(answered, ms('10:01') + 2000)[0]).toMatchObject({ text: 'Writing a reply', waiting: false });
    expect(chatLines(answered, ms('10:02'))[0]).toMatchObject({ text: 'Waiting for you', waiting: true });
  });
});

describe('dayChart', () => {
  const project = (name: string, start: string, end: string) => ({ project: name, runs: [{ start: at(start), end: at(end) }] });

  it('places the runs between the first hour and now', () => {
    const chart = dayChart([project('atlas', '09:30', '10:00'), project('ledger', '10:00', '12:59')], ms('13:00'), (iso) => String(new Date(iso).getHours()))!;
    expect(chart.rows.map((r) => r.project)).toEqual(['ledger', 'atlas']);
    expect(chart.rows[1].bars[0]).toMatchObject({ left: 12.5, width: 12.5, live: false });
    expect(chart.rows[0].bars[0].live).toBe(true);
    expect(chart.ticks.map((t) => t.label)).toEqual(['9', '10', '11', '12', '13']);
  });

  it('puts the least busy projects in one lane', () => {
    const five = ['a', 'b', 'c', 'd', 'e'].map((name, i) => project(name, '09:00', `09:${50 - i * 10}`));
    expect(dayChart(five, ms('10:00'), () => '')!.rows.map((r) => r.project)).toEqual(['a', 'b', 'c', '2 others']);
    expect(dayChart([], ms('10:00'), () => '')).toBeNull();
  });
});

it('windowPace carries the cost on to the end, but not from the first minutes', () => {
  expect(windowPace(10, ms('09:00'), ms('14:00'), ms('11:00'))).toBe(25);
  expect(windowPace(10, ms('09:00'), ms('14:00'), ms('09:05'))).toBeNull();
});

describe('limitPace', () => {
  const limit = (percent: number, group: 'session' | 'weekly' = 'session') => ({ group, name: null, percent, resetsAt: at('14:00') });

  it('says when a limit runs out before its reset', () => {
    // 2 of 5 hours have passed
    expect(limitPace(limit(50), ms('11:00'))).toMatchObject({ passed: 40, runsOut: ms('13:00') });
    expect(limitPace(limit(30), ms('11:00')).runsOut).toBeNull();
    expect(limitPace(limit(0), ms('11:00')).runsOut).toBeNull();
    expect(limitPace(limit(50, 'weekly'), ms('14:00') - 3.5 * 24 * 60 * 60_000)).toMatchObject({ passed: 50, runsOut: null });
  });

  it('does not judge the first minutes', () => {
    expect(limitPace(limit(5), ms('09:06'))).toMatchObject({ early: true, runsOut: null });
  });
});
