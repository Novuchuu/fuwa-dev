/*
 * What the page asks the native side (src-tauri/src/lib.rs). Outside the app (tests, a plain browser) every call
 * answers with nothing, so the page still draws.
 */
import { invoke } from '@tauri-apps/api/core';

export const inApp = (): boolean => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export interface ReleaseFile {
  name: string;
  ready: boolean;
  built: number;
}
export interface Run {
  app: string;
  action: string;
  version: string;
  start: number;
  secs: number;
  ok: boolean;
}
export interface GitState {
  linked: boolean;
  /** Files changed by hand (build-made ones not counted). */
  changes: number;
  files: { path: string; build: boolean }[];
  ahead: number;
  behind: number;
  branch: string;
  looked: number;
  look_error: string;
}
export interface AppInfo {
  id: string;
  name: string;
  slug: string;
  color: string;
  tint: string;
  icon: string | null;
  version: string;
  repo: string;
  git: GitState;
  /** Folders next to it that it builds with (fuwa-core). */
  shared: { name: string; git: GitState }[];
  files: ReleaseFile[];
  built: number;
  running: string;
  usual: Record<string, number>;
  steps: Record<string, string[]>;
  recent: Run[];
}
export interface PublishPlan {
  version: string;
  repo: string;
  files: ReleaseFile[];
  notes: string;
  problem: string;
  /** The GitHub CLI: '' ready, 'missing' or 'signin'. */
  gh: '' | 'missing' | 'signin';
}
export type Action = 'build' | 'apk' | 'pc' | 'publish' | 'pull';

const say = (e: unknown, fallback: string) => new Error(typeof e === 'string' ? e : fallback);

export async function listApps(): Promise<AppInfo[]> {
  if (!inApp()) return [];
  return invoke<AppInfo[]>('apps');
}
export async function runAction(id: string, action: Exclude<Action, 'publish'>): Promise<void> {
  try {
    await invoke('run', { id, action });
  } catch (e) {
    throw say(e, "Couldn't start it.");
  }
}
export async function stopRun(id: string): Promise<boolean> {
  return inApp() ? invoke<boolean>('stop', { id }).catch(() => false) : false;
}
export async function setVersion(id: string, version: string): Promise<string[]> {
  try {
    return await invoke<string[]>('set_version', { id, version });
  } catch (e) {
    throw say(e, "Couldn't change the version.");
  }
}
export async function publishPlan(id: string): Promise<PublishPlan> {
  try {
    return await invoke<PublishPlan>('publish_plan', { id });
  } catch (e) {
    throw say(e, "Couldn't read what to publish.");
  }
}
export async function publish(id: string): Promise<void> {
  try {
    await invoke('publish', { id });
  } catch (e) {
    throw say(e, "Couldn't publish.");
  }
}
export async function lastLog(id: string, action: Action): Promise<string> {
  try {
    return await invoke<string>('last_log', { id, action });
  } catch (e) {
    throw say(e, 'No log yet.');
  }
}
export async function openThing(id: string, what: 'folder' | 'changelog' | 'release' | Action): Promise<void> {
  try {
    await invoke('open', { id, what });
  } catch (e) {
    throw say(e, "Couldn't open it.");
  }
}
export async function addApp(): Promise<string> {
  try {
    return await invoke<string>('add_app');
  } catch (e) {
    throw say(e, "Couldn't add it.");
  }
}

/** Open a window that installs the GitHub CLI or signs it in. */
export async function ghSetup(what: 'install' | 'signin'): Promise<void> {
  try {
    await invoke('gh_setup', { what });
  } catch (e) {
    throw say(e, "Couldn't open it.");
  }
}

/** Output from a run as it comes ("fuwadev-line"), and its end ("fuwadev-end"). Returns a function that stops listening. */
export async function onRun(line: (p: { id: string; line: string; step: number }) => void, end: (p: { id: string; action: Action; ok: boolean; secs: number; msg: string }) => void): Promise<() => void> {
  if (!inApp()) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  const a = await listen<{ id: string; line: string; step: number }>('fuwadev-line', (e) => line(e.payload));
  const b = await listen<{ id: string; action: Action; ok: boolean; secs: number; msg: string }>('fuwadev-end', (e) => end(e.payload));
  return () => {
    a();
    b();
  };
}
