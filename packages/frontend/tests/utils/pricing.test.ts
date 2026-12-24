import { describe, it, expect } from 'vitest';
import { calculateCost } from '../../src/types/pricing';

const inputPrice = (model: string) => calculateCost(model, 1_000_000, 0, 0, 0)?.cost;

describe('calculateCost', () => {
  it('matches the right model version', () => {
    expect(inputPrice('claude-opus-5-6')).toBe(4);
    expect(inputPrice('claude-opus-5-5')).toBe(4);
    expect(inputPrice('claude-opus-5')).toBe(5);
    expect(inputPrice('claude-opus-4-20250514')).toBe(15);
    expect(inputPrice('claude-opus-5-5[1m]')).toBe(4);
    expect(inputPrice('us.anthropic.claude-haiku-4-5-20251001-v1:0')).toBe(1);
  });

  it('leaves unknown versions unpriced instead of guessing', () => {
    expect(inputPrice('claude-opus-5-99')).toBeUndefined();
    expect(inputPrice('claude-opus-5-5-1')).toBeUndefined();
  });
});
