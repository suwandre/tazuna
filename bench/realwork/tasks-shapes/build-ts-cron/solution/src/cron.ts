// cronext: classic five-field cron expressions, evaluated in UTC. See SPEC.md.

export class CronError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'CronError';
  }
}

export interface Schedule {
  minute: number[];
  hour: number[];
  dayOfMonth: number[];
  month: number[];
  dayOfWeek: number[];
  /** the day-of-month field starts with `*` */
  dayOfMonthStar: boolean;
  /** the day-of-week field starts with `*` */
  dayOfWeekStar: boolean;
}

interface Field {
  label: string;
  min: number;
  max: number;
  /** the end of `*` and of `a/n` */
  last: number;
  names?: readonly string[];
}

const MONTH_NAMES = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const DAY_NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];

const FIELDS: readonly Field[] = [
  { label: 'minute', min: 0, max: 59, last: 59 },
  { label: 'hour', min: 0, max: 23, last: 23 },
  { label: 'day of month', min: 1, max: 31, last: 31 },
  { label: 'month', min: 1, max: 12, last: 12, names: MONTH_NAMES },
  { label: 'day of week', min: 0, max: 7, last: 6, names: DAY_NAMES },
];

const MACROS: Record<string, string> = {
  '@yearly': '0 0 1 1 *',
  '@annually': '0 0 1 1 *',
  '@monthly': '0 0 1 * *',
  '@weekly': '0 0 * * 0',
  '@daily': '0 0 * * *',
  '@midnight': '0 0 * * *',
  '@hourly': '0 * * * *',
};

// The longest each month can be (February 29 exists in leap years).
const MAX_DAYS = [0, 31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

function value(text: string, f: Field): number {
  let v: number;
  if (/^\d+$/.test(text)) {
    v = Number(text);
  } else if (f.names && /^[a-z]{3}$/i.test(text) && f.names.includes(text.toLowerCase())) {
    v = f.names.indexOf(text.toLowerCase()) + f.min;
  } else {
    throw new CronError(`${f.label}: "${text}" is not a valid value`);
  }
  if (v < f.min || v > f.max) throw new CronError(`${f.label}: ${text} is outside ${f.min}-${f.max}`);
  return v;
}

function expand(text: string, f: Field): number[] {
  const values = new Set<number>();
  for (const item of text.split(',')) {
    if (item === '') throw new CronError(`${f.label}: empty list item in "${text}"`);
    const pieces = item.split('/');
    if (pieces.length > 2) throw new CronError(`${f.label}: more than one step in "${item}"`);
    const [range, stepText] = pieces;
    let step = 1;
    if (stepText !== undefined) {
      if (!/^\d+$/.test(stepText) || Number(stepText) < 1) throw new CronError(`${f.label}: bad step in "${item}"`);
      step = Number(stepText);
    }
    let lo: number;
    let hi: number;
    if (range === '*') {
      lo = f.min;
      hi = f.last;
    } else {
      const ends = range.split('-');
      if (ends.length > 2) throw new CronError(`${f.label}: bad range "${range}"`);
      lo = value(ends[0], f);
      if (ends.length === 2) {
        hi = value(ends[1], f);
        if (lo > hi) throw new CronError(`${f.label}: range "${range}" runs backwards`);
      } else {
        hi = stepText === undefined ? lo : Math.max(lo, f.last);
      }
    }
    for (let v = lo; v <= hi; v += step) values.add(f.names === DAY_NAMES && v === 7 ? 0 : v);
  }
  return [...values].sort((a, b) => a - b);
}

export function parse(expr: string): Schedule {
  if (typeof expr !== 'string') throw new CronError('the expression must be a string');
  let text = expr.trim();
  if (text.startsWith('@')) {
    const macro = MACROS[text.toLowerCase()];
    if (macro === undefined) throw new CronError(`unknown macro "${text}"`);
    text = macro;
  }
  const parts = text === '' ? [] : text.split(/\s+/);
  if (parts.length !== 5) throw new CronError(`expected 5 fields, got ${parts.length}`);
  const [minute, hour, dayOfMonth, month, dayOfWeek] = parts.map((p, i) => expand(p, FIELDS[i]));
  const s: Schedule = {
    minute, hour, dayOfMonth, month, dayOfWeek,
    dayOfMonthStar: parts[2].startsWith('*'),
    dayOfWeekStar: parts[4].startsWith('*'),
  };
  // With an unrestricted day of week, days must match the day-of-month field: some listed day has to exist in some month.
  if (s.dayOfWeekStar && !month.some((m) => dayOfMonth.some((d) => d <= MAX_DAYS[m]))) {
    throw new CronError(`"${expr.trim()}" can never fire: no listed day of the month exists in the listed months`);
  }
  return s;
}

const daysIn = (y: number, m: number) => new Date(Date.UTC(y, m, 0)).getUTCDate();

function dayMatches(s: Schedule, y: number, m: number, d: number): boolean {
  const dom = s.dayOfMonth.includes(d);
  const dow = s.dayOfWeek.includes(new Date(Date.UTC(y, m - 1, d)).getUTCDay());
  return s.dayOfMonthStar || s.dayOfWeekStar ? dom && dow : dom || dow;
}

/** The first firing at or after `t` (a whole minute, in ms), walking day by day and skipping months that never match. */
function firstAtOrAfter(s: Schedule, t: number): number {
  const d = new Date(t);
  let y = d.getUTCFullYear();
  let m = d.getUTCMonth() + 1;
  let day = d.getUTCDate();
  let h = d.getUTCHours();
  let mi = d.getUTCMinutes();
  for (let guard = 0; guard < 400 * 12 * 31 + 31; guard++) {
    if (!s.month.includes(m)) {
      day = daysIn(y, m) + 1;
    } else if (dayMatches(s, y, m, day)) {
      for (const hh of s.hour) {
        if (hh < h) continue;
        const mm = s.minute.find((x) => hh > h || x >= mi);
        if (mm !== undefined) return Date.UTC(y, m - 1, day, hh, mm);
      }
    }
    h = 0;
    mi = 0;
    day += 1;
    if (day > daysIn(y, m)) {
      day = 1;
      m += 1;
      if (m > 12) {
        m = 1;
        y += 1;
      }
    }
  }
  throw new CronError('no matching time found');
}

export function nextRuns(expr: string, from: Date, count: number): Date[] {
  const s = parse(expr);
  if (!(from instanceof Date) || Number.isNaN(from.getTime())) throw new RangeError('from must be a valid Date');
  if (!Number.isInteger(count) || count < 1 || count > 1000) throw new RangeError('count must be an integer from 1 to 1000');
  const out: Date[] = [];
  let t = Math.floor(from.getTime() / 60_000) * 60_000 + 60_000;
  while (out.length < count) {
    t = firstAtOrAfter(s, t);
    out.push(new Date(t));
    t += 60_000;
  }
  return out;
}

export function matches(expr: string, date: Date): boolean {
  const s = parse(expr);
  if (!(date instanceof Date) || Number.isNaN(date.getTime())) throw new RangeError('date must be a valid Date');
  return (
    s.minute.includes(date.getUTCMinutes()) &&
    s.hour.includes(date.getUTCHours()) &&
    s.month.includes(date.getUTCMonth() + 1) &&
    dayMatches(s, date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate())
  );
}
