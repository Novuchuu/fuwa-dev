/* Small words and numbers for the page. */
import type { Action, AppInfo } from './api';

export const LABEL: Record<Action, string> = { build: 'Build release', apk: 'Build APK', pc: 'Update this PC', publish: 'Publish', pull: 'Get latest' };
export const DONE: Record<Action, string> = { build: 'Built', apk: 'Built the APK', pc: 'Updated this PC', publish: 'Published', pull: 'Got the latest' };
export const RUNNING: Record<Action, string> = { build: 'Building', apk: 'Building the APK', pc: 'Updating this PC', publish: 'Publishing', pull: 'Getting the latest' };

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

const files = (n: number) => (n === 1 ? '1 changed file' : `${n} changed files`);
const updates = (n: number) => (n === 1 ? '1 newer update' : `${n} newer updates`);

/** Where the app stands against GitHub, in a few words, and whether that wants attention. */
export function gitWords(a: AppInfo): { text: string; warn: boolean } {
  const g = a.git;
  if (!g.linked) return { text: 'Not linked to GitHub', warn: !!a.repo };
  if (g.behind) return { text: 'GitHub has ' + updates(g.behind), warn: true };
  const n = g.changes + g.ahead;
  if (n) return { text: n === 1 ? '1 change not on GitHub' : `${n} changes not on GitHub`, warn: true };
  if (g.look_error) return { text: "Couldn't check GitHub", warn: false };
  return { text: 'Same as GitHub', warn: false };
}

/**
 * The note on a card and an app's page when the folder isn't the same as GitHub: what's going on, in a sentence,
 * and whether Get latest can sort it out (`fix` is the button's words, '' for none). Null when all is well.
 * Files that builds change by themselves (Cargo.lock and the like) don't count.
 */
export function gitNote(a: AppInfo): { text: string; fix: string } | null {
  const g = a.git;
  if (!g.linked) return a.repo ? { text: "This folder isn't linked to GitHub yet. Linking keeps your files aside first.", fix: 'Link and get latest' } : null;
  if (g.ahead) return { text: `This folder has ${g.ahead === 1 ? '1 commit' : g.ahead + ' commits'} that GitHub doesn't. Put ${g.ahead === 1 ? 'it' : 'them'} on GitHub before building a release.`, fix: '' };
  if (g.behind && g.changes) return { text: `GitHub has ${updates(g.behind)}, and this folder has ${files(g.changes)}. Get latest keeps yours aside.`, fix: 'Get latest' };
  if (g.behind) return { text: `GitHub has ${updates(g.behind)}.`, fix: 'Get latest' };
  if (g.changes) return { text: `This folder has ${files(g.changes)} that aren't on GitHub. Using GitHub's keeps yours aside.`, fix: "Use GitHub's" };
  /* The folders it builds with (fuwa-core). Builds update them first anyway; this just says so up front. */
  for (const s of a.shared ?? []) {
    if (!s.git.linked) return { text: `${a.name} builds with ${s.name}, which isn't linked to GitHub yet.`, fix: 'Get latest' };
    if (s.git.ahead) return { text: `${s.name} has commits that GitHub doesn't. Put them on GitHub before building a release.`, fix: '' };
    if (s.git.behind) return { text: `${s.name} has ${updates(s.git.behind)} on GitHub.`, fix: 'Get latest' };
    if (s.git.changes) return { text: `${s.name} has ${files(s.git.changes)} that aren't on GitHub.`, fix: "Use GitHub's" };
  }
  return null;
}

/**
 * How far along a run is (0–100) and the words for what's left. Time from earlier runs gives the estimate; the steps
 * the run has reached can only move it forward. Once every step is done it says so instead of guessing minutes.
 */
export function progress(elapsedSecs: number, usualSecs: number, step: number, steps: number): { pct: number; left: string } {
  const byStep = steps ? Math.min(95, (step / steps) * 100) : 0;
  if (steps && step >= steps) return { pct: 95, left: 'finishing up' };
  if (usualSecs > 0) {
    const pct = Math.max(byStep, Math.min(95, (elapsedSecs / usualSecs) * 100));
    const rest = usualSecs - elapsedSecs;
    const left = rest > 90 ? `about ${Math.round(rest / 60)} min left` : rest > 0 ? 'almost done' : 'taking longer than usual';
    return { pct, left };
  }
  return { pct: byStep, left: '' };
}
