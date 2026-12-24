/** Compact token count: "842", "12.3k", "4.6M", "2.47B". A trailing ".0" is dropped. */
export function formatTokenCount(count: number): string {
  // Thresholds sit just below the round number so 999,999 reads "1M", not "1000k"
  if (count >= 999_950_000) return trim(count / 1_000_000_000, 2) + 'B';
  if (count >= 999_950) return trim(count / 1_000_000, 1) + 'M';
  if (count >= 1_000) return trim(count / 1_000, 1) + 'k';
  return String(Math.round(count));
}

function trim(n: number, digits: number): string {
  return n.toFixed(digits).replace(/\.?0+$/, '');
}

/** "$1,234.56"; amounts under a cent keep enough digits to be non-zero. */
export function formatCost(cost: number): string {
  if (cost === 0) return '$0.00';
  if (cost >= 0.01) return `$${cost.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  if (cost >= 0.001) return `$${cost.toFixed(3)}`;
  if (cost >= 0.0001) return `$${cost.toFixed(4)}`;
  return '< $0.0001';
}
