import { beforeEach, describe, expect, it } from 'vitest';
import { accountColor, useAccounts, withAccount, type AccountView } from '../../src/composables/useAccounts';

const view = (id: string, over: Partial<AccountView> = {}): AccountView =>
  ({ id, name: id, folder: null, opensFirst: false, hidden: false, ...over });
const { list, views, current, isCombined, show, showNext } = useAccounts();
const ids = () => views.value.map((v) => v.id);

describe('useAccounts', () => {
  beforeEach(() => {
    list.value = [view('all', { opensFirst: true }), view('p/1'), view('w')];
    show('');
  });

  it('opens with the chosen view and goes round with the shortcut', () => {
    expect([ids(), current.value?.id, isCombined.value]).toEqual([['all', 'p/1', 'w'], 'all', true]);
    expect(withAccount('/api/analytics/hours?from=x')).toBe('/api/analytics/hours?from=x');
    showNext();
    expect(withAccount('/api/analytics/hours?from=x')).toBe('/api/analytics/hours?from=x&account=p%2F1');
    expect(withAccount('/api/limits')).toBe('/api/limits?account=p%2F1');
    expect(withAccount('/api/limits?account=w')).toBe('/api/limits?account=w');
    expect(withAccount('/api/settings')).toBe('/api/settings');
    showNext();
    showNext();
    expect(current.value?.id).toBe('all');
  });

  it('leaves a hidden view and keeps the colours of the others', () => {
    const color = accountColor('w');
    show('p/1');
    list.value = [view('all', { opensFirst: true }), view('p/1', { hidden: true }), view('w')];
    expect([ids(), current.value?.id]).toEqual([['w'], 'w']); // one account can't be combined
    expect(withAccount('/api/limits')).toBe('/api/limits?account=w'); // the hidden one stays out
    expect(accountColor('w')).toBe(color);
  });

  it('asks for everything when there is only one account', () => {
    list.value = [view('all', { opensFirst: true }), view('p')];
    expect(ids()).toEqual(['p']);
    expect(withAccount('/api/limits')).toBe('/api/limits');
  });
});
