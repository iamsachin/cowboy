import { describe, expect, it } from 'vitest';
import { contextSteps, type Context, type ContextDoc } from '../../src/utils/context';

const doc = (path: string, more: Partial<ContextDoc> = {}): ContextDoc => ({
  path, kind: 'instructions', scope: 'project', content: '', tokens: 10, atStart: true, editable: true, ...more,
});
const context = (more: Partial<Context>): Context => ({ projects: [], project: '/m', blocked: false, docs: [], memoryTokens: 5, skills: [], hooks: [], servers: [], ...more });
const memory = (...names: string[]) => ({ project: 'shop', name: 'shop', path: '/m', files: names.map((name) => ({ name, content: '' })) });

describe('contextSteps', () => {
  it('names every file by what it is for, and keeps the order', () => {
    const steps = contextSteps(context({
      docs: [
        doc('/Users/sam/.claude/CLAUDE.md', { scope: 'all' }),
        doc('/Users/sam/.claude/style.md', { scope: 'all', kind: 'import' }),
        doc('/code/CLAUDE.md'),
        doc('/code/shop/.claude/CLAUDE.md'),
        doc('/code/shop/.claude/rules/css.md', { kind: 'rule', atStart: false }),
      ],
    }), memory('MEMORY.md', 'a.md'));
    expect(steps.map((s) => s.title)).toEqual([
      'CLAUDE.md for all projects', 'Imported style.md', 'CLAUDE.md of code', 'CLAUDE.md of shop', 'Rule css.md', 'Memory index',
    ]);
    expect(steps[4].tokens).toBe(0); // not read at the start
    expect(steps[5]).toMatchObject({ id: '/m/MEMORY.md', tokens: 5 });
  });

  it('still shows memory without an index, and adds up the skills', () => {
    const skill = { name: 'a', source: '', path: '', description: '', content: '', manual: false, uses: 0, lastUsed: null };
    const steps = contextSteps(context({ memoryTokens: 0, skills: [{ ...skill, tokens: 3 }, { ...skill, tokens: 4 }] }), memory('note.md'));
    expect(steps[0]).toMatchObject({ id: '/m/note.md', note: 'Only when needed', tokens: 0 });
    expect(steps[1]).toMatchObject({ id: 'skills', title: '2 skills', tokens: 7 });
    expect(contextSteps(context({}), undefined)).toEqual([]);
  });
});
