/** Calendar day in the user's own time zone, as `YYYY-MM-DD`. */
export function localDay(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export function addDays(d: Date, days: number): Date {
  const next = new Date(d);
  next.setDate(next.getDate() + days);
  return next;
}

/** `YYYY-MM-DD` is read as a local day; everything else is a timestamp. */
function toDate(value: string | Date): Date {
  if (value instanceof Date) return value;
  return new Date(/^\d{4}-\d{2}-\d{2}$/.test(value) ? `${value}T00:00:00` : value);
}

const month = (d: Date) => d.toLocaleString('en-US', { month: 'short' });
const yearSuffix = (d: Date) => (d.getFullYear() === new Date().getFullYear() ? '' : ` ${d.getFullYear()}`);

/** "24 Dec", with the year only when it is not this year. */
export function formatDay(value: string | Date): string {
  const d = toDate(value);
  return `${d.getDate()} ${month(d)}${yearSuffix(d)}`;
}

/** "6 – 24 Dec", "28 Nov – 4 Dec", or one day. */
export function formatDayRange(from: string | Date, to: string | Date): string {
  const a = toDate(from);
  const b = toDate(to);
  if (localDay(a) === localDay(b)) return formatDay(b);
  if (a.getFullYear() !== b.getFullYear()) return `${a.getDate()} ${month(a)} ${a.getFullYear()} – ${b.getDate()} ${month(b)} ${b.getFullYear()}`;
  if (a.getMonth() !== b.getMonth()) return `${a.getDate()} ${month(a)} – ${formatDay(b)}`;
  return `${a.getDate()} – ${formatDay(b)}`;
}

/** Label for a chart period; weeks arrive as their Monday, months as `YYYY-MM`. */
export function formatPeriod(period: string, granularity: 'daily' | 'weekly' | 'monthly'): string {
  if (granularity === 'monthly') {
    const d = new Date(`${period}-01T00:00:00`);
    return `${month(d)} ${d.getFullYear()}`;
  }
  if (granularity === 'weekly') {
    const start = toDate(period);
    return formatDayRange(start, addDays(start, 6));
  }
  return formatDay(period);
}

/** Every day, week or month from the first to the last one, so a chart shows the empty ones too. */
export function periodsBetween(first: string, last: string, granularity: 'daily' | 'weekly' | 'monthly'): string[] {
  const periods: string[] = [];
  const monthly = granularity === 'monthly';
  const d = toDate(monthly ? `${first}-01` : first);
  for (let period = first; period <= last;) {
    periods.push(period);
    if (monthly) d.setMonth(d.getMonth() + 1);
    else d.setDate(d.getDate() + (granularity === 'weekly' ? 7 : 1));
    period = localDay(d).slice(0, first.length);
  }
  return periods;
}

export function relativeDate(iso: string, now = Date.now()): string {
  const min = Math.floor((now - new Date(iso).getTime()) / 60_000);
  if (min < 1) return 'just now';
  if (min < 60) return `${min}m ago`;
  if (min < 24 * 60) return `${Math.floor(min / 60)}h ago`;
  const days = Math.floor(min / (24 * 60));
  return days <= 7 ? `${days}d ago` : formatDay(iso);
}

/** "40s", "12m", "5h 40m", "3d 4h" */
export function formatSpan(ms: number): string {
  const min = Math.floor(ms / 60_000);
  if (min < 1) return `${Math.max(0, Math.round(ms / 1000))}s`;
  if (min < 60) return `${min}m`;
  const h = Math.floor(min / 60);
  if (h < 24) return min % 60 ? `${h}h ${min % 60}m` : `${h}h`;
  return h % 24 ? `${Math.floor(h / 24)}d ${h % 24}h` : `${h / 24}d`;
}

/** Hours and minutes without AM or PM, for narrow columns that show the full time elsewhere. */
export function shortTime(iso: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return '';
  return new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' })
    .formatToParts(at)
    .filter((part) => part.type !== 'dayPeriod')
    .map((part) => part.value)
    .join('')
    .trim();
}
