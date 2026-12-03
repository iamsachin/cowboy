import pricingTable from './model-pricing.json';

export interface ModelPricing {
  inputPerMTok: number;
  outputPerMTok: number;
  cacheReadPerMTok: number;
  cacheCreationPerMTok: number;
}

/** Shared with the backend (src-tauri/src/pricing.rs). Cache creation is the 5-minute rate. */
export const MODEL_PRICING: Record<string, ModelPricing> = pricingTable;

/** Same rule as `matches_key` in pricing.rs: a following version number means a different model. */
function matchesKey(model: string, key: string): boolean {
  const pos = model.indexOf(key);
  if (pos < 0) return false;
  const rest = model.slice(pos + key.length);
  return !/^[-.]?\d/.test(rest) || /^-\d{8}(?!\d)/.test(rest);
}

/**
 * Calculate cost for a token usage record.
 * Returns null if model not found in pricing table.
 */
export function calculateCost(
  model: string,
  inputTokens: number,
  outputTokens: number,
  cacheReadTokens: number,
  cacheCreationTokens: number,
): { cost: number; savings: number } | null {
  const pricing = Object.entries(MODEL_PRICING).find(([key]) => matchesKey(model, key))?.[1];

  if (!pricing) return null;

  const cost = (
    (inputTokens * pricing.inputPerMTok) +
    (outputTokens * pricing.outputPerMTok) +
    (cacheReadTokens * pricing.cacheReadPerMTok) +
    (cacheCreationTokens * pricing.cacheCreationPerMTok)
  ) / 1_000_000;

  // Savings = what cache reads would have cost at full input price minus what they actually cost
  const savings = (cacheReadTokens * (pricing.inputPerMTok - pricing.cacheReadPerMTok)) / 1_000_000;

  return { cost, savings };
}
