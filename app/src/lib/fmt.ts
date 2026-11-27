/* Small words and numbers for the page. */
import type { Action, AppInfo } from './api';

export const LABEL: Record<Action, string> = { build: 'Build release', apk: 'Build APK', pc: 'Update this PC', publish: 'Publish' };
export const DONE: Record<Action, string> = { build: 'Built', apk: 'Built the APK', pc: 'Updated this PC', publish: 'Published' };
export const RUNNING: Record<Action, string> = { build: 'Building', apk: 'Building the APK', pc: 'Updating this PC', publish: 'Publishing' };

/** "today 14:20", "yesterday 9:05", "Nov 23". `ms` since 1970. */
export function when(ms: number, now = Date.now()): string {
  if (!ms) return '';
  const d = new Date(ms);
  const t = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(new Date(now)) - day(d)) / 86_400_000);
  if (diff === 0) return 'today ' + t;
  if (diff === 1) return 'yesterday ' + t;
  return d.toLocaleDateString([], { month: 'short', day: 'numeric' });
}

/** "6 min", "45 s", "1 h 5 min". */
export function took(secs: number): string {
  if (secs < 60) return Math.max(1, Math.round(secs)) + ' s';
  const m = Math.round(secs / 60);
  if (m < 60) return m + ' min';
  return Math.floor(m / 60) + ' h ' + (m % 60) + ' min';
}

/** Where the app stands against GitHub, in a few words, and whether that wants attention. */
export function gitWords(a: AppInfo): { text: string; warn: boolean } {
  if (!a.git.linked) return { text: 'Not linked to GitHub', warn: false };
  const n = a.git.changes + a.git.ahead;
  if (n) return { text: n === 1 ? '1 change not on GitHub' : `${n} changes not on GitHub`, warn: true };
  return { text: 'Same as GitHub', warn: false };
}

/** How far along a run is (0–100) and the words for what's left, from how long it usually takes. */
export function progress(elapsedSecs: number, usualSecs: number, step: number, steps: number): { pct: number; left: string } {
  if (usualSecs > 0) {
    const pct = Math.min(95, (elapsedSecs / usualSecs) * 100);
    const rest = usualSecs - elapsedSecs;
    const left = rest > 90 ? `about ${Math.round(rest / 60)} min left` : rest > 0 ? 'almost done' : 'taking longer than usual';
    return { pct, left };
  }
  return { pct: steps ? Math.min(95, (step / steps) * 100) : 0, left: '' };
}
