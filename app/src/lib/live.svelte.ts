/*
 * What's on screen: the apps, and the runs going on (or just finished), with their output as it comes.
 * The native side runs the commands (runner.rs); this only keeps what the page shows.
 */
import { listApps, runAction, publish, onRun, type Action, type AppInfo } from './api';

export interface LiveRun {
  action: Action;
  step: number;
  lines: string[];
  started: number;
  ended: null | { ok: boolean; secs: number; msg: string };
}

export const live = $state({
  apps: [] as AppInfo[],
  loaded: false,
  runs: {} as Record<string, LiveRun>,
  /** A problem to show at the top ('' when none). */
  msg: ''
});

/** At most this many lines of output kept on screen (the log file has all of them). */
const KEEP = 400;

export async function refresh(): Promise<void> {
  try {
    live.apps = await listApps();
  } catch (e) {
    live.msg = (e as Error).message || "Couldn't read the apps.";
  } finally {
    live.loaded = true;
  }
  /* A run that was going on before the page reloaded: show it as running, without its earlier lines. */
  for (const a of live.apps) if (a.running && !live.runs[a.id]) live.runs[a.id] = fresh(a.running as Action);
}

const fresh = (action: Action): LiveRun => ({ action, step: 0, lines: [], started: Date.now(), ended: null });

export async function start(id: string, action: Action): Promise<void> {
  const r = live.runs[id];
  if (r && !r.ended) return;
  live.runs[id] = fresh(action);
  try {
    if (action === 'publish') await publish(id);
    else await runAction(id, action);
    const a = live.apps.find((x) => x.id === id);
    if (a) a.running = action;
  } catch (e) {
    live.runs[id].ended = { ok: false, secs: 0, msg: (e as Error).message };
  }
}

export function line(p: { id: string; line: string; step: number }): void {
  const r = live.runs[p.id];
  if (!r || r.ended) return;
  r.lines.push(p.line);
  if (r.lines.length > KEEP) r.lines.splice(0, r.lines.length - KEEP);
  r.step = Math.max(r.step, p.step);
}

export function end(p: { id: string; action: Action; ok: boolean; secs: number; msg: string }): void {
  const r = live.runs[p.id] ?? (live.runs[p.id] = fresh(p.action));
  /* Read the apps again first, then show the end: otherwise the card shows the old state for a moment (after
     Link and get latest, the "isn't linked yet" note came back, as if it wanted linking again). */
  void refresh().finally(() => {
    r.ended = { ok: p.ok, secs: p.secs, msg: p.msg };
  });
}

/** The finished run's box goes away. */
export function dismiss(id: string): void {
  const r = live.runs[id];
  if (r?.ended) delete live.runs[id];
}

export function listen(): Promise<() => void> {
  return onRun(line, end);
}
