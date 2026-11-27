import { describe, expect, it } from 'vitest';
import { took, when, gitWords, gitNote, progress } from '$lib/fmt';
import { live, line, end, dismiss } from '$lib/live.svelte';
import type { AppInfo } from '$lib/api';

const g = (x: Partial<AppInfo['git']>): AppInfo['git'] => ({ linked: true, changes: 0, files: [], ahead: 0, behind: 0, branch: 'main', looked: 0, look_error: '', ...x });
const app = (git: AppInfo['git']): AppInfo => ({ id: 'x', name: 'Fuwa Note', slug: 'fuwa-note', color: '#6b5a9c', tint: '#e6e1f2', icon: null, version: '0.2.0', repo: 'Novuchuu/fuwa-note', git, shared: [], files: [], built: 0, running: '', usual: {}, steps: {}, recent: [] });

describe('words and numbers', () => {
  it('says how long things took', () => {
    expect(took(12)).toBe('12 s');
    expect(took(360)).toBe('6 min');
    expect(took(3900)).toBe('1 h 5 min');
  });
  it('says when, relative to today', () => {
    const now = new Date(2026, 10, 26, 15, 0).getTime();
    expect(when(new Date(2026, 10, 26, 14, 20).getTime(), now)).toMatch(/^today /);
    expect(when(new Date(2026, 10, 25, 9, 5).getTime(), now)).toMatch(/^yesterday /);
    expect(when(new Date(2026, 10, 23, 9, 5).getTime(), now)).not.toMatch(/today|yesterday/);
    expect(when(0, now)).toBe('');
  });
  it('says where an app stands against GitHub', () => {
    expect(gitWords(app(g({ linked: false })))).toEqual({ text: 'Not linked to GitHub', warn: true });
    expect(gitWords(app(g({}))).text).toBe('Same as GitHub');
    expect(gitWords(app(g({ changes: 1 })))).toEqual({ text: '1 change not on GitHub', warn: true });
    expect(gitWords(app(g({ changes: 2, ahead: 1 }))).text).toBe('3 changes not on GitHub');
    expect(gitWords(app(g({ behind: 3, changes: 2 })))).toEqual({ text: 'GitHub has 3 newer updates', warn: true });
    // A file the build changed (Cargo.lock) isn't counted: the backend leaves it out of `changes`.
    expect(gitWords(app(g({ files: [{ path: 'app/src-tauri/Cargo.lock', build: true }] }))).text).toBe('Same as GitHub');
    expect(gitWords(app(g({ look_error: 'offline' }))).text).toBe("Couldn't check GitHub");
  });
  it('offers Get latest when the folder is behind or differs', () => {
    expect(gitNote(app(g({})))).toBeNull();
    expect(gitNote(app(g({ behind: 1 })))).toEqual({ text: 'GitHub has 1 newer update.', fix: 'Get latest' });
    expect(gitNote(app(g({ behind: 3, changes: 44 })))?.text).toBe('GitHub has 3 newer updates, and this folder has 44 changed files. Get latest keeps yours aside.');
    expect(gitNote(app(g({ changes: 44 })))?.fix).toBe("Use GitHub's");
    expect(gitNote(app(g({ ahead: 2, behind: 1 })))?.fix).toBe('');
    expect(gitNote(app(g({ linked: false })))?.fix).toBe('Link and get latest');
    expect(gitNote({ ...app(g({ linked: false })), repo: '' })).toBeNull();
    // Fuwa Plan builds with fuwa-core: its state shows on Plan's card.
    const plan = { ...app(g({})), name: 'Fuwa Plan', shared: [{ name: 'fuwa-core', git: g({ behind: 2 }) }] };
    expect(gitNote(plan)).toEqual({ text: 'fuwa-core has 2 newer updates on GitHub.', fix: 'Get latest' });
    expect(gitNote({ ...plan, shared: [{ name: 'fuwa-core', git: g({}) }] })).toBeNull();
    expect(gitNote({ ...plan, git: g({ behind: 1 }) })?.text).toBe('GitHub has 1 newer update.');
  });
  it('estimates what is left from earlier runs, or from the steps', () => {
    expect(progress(60, 360, 0, 4)).toEqual({ pct: (60 / 360) * 100, left: 'about 5 min left' });
    expect(progress(350, 360, 3, 4).left).toBe('almost done');
    expect(progress(500, 360, 3, 4)).toEqual({ pct: 95, left: 'taking longer than usual' });
    expect(progress(10, 0, 2, 4)).toEqual({ pct: 50, left: '' });
    // Ahead of the clock: the steps move the bar on.
    expect(progress(60, 360, 3, 4).pct).toBe(75);
    // Every step done (the log says Done): no more "about 3 min left".
    expect(progress(60, 360, 4, 4)).toEqual({ pct: 95, left: 'finishing up' });
  });
});

describe('a run on screen', () => {
  it('keeps the newest output and its step, then the end', async () => {
    live.runs.x = { action: 'build', step: 0, lines: [], started: Date.now(), ended: null };
    for (let i = 0; i < 450; i++) line({ id: 'x', line: 'line ' + i, step: i > 100 ? 2 : 1 });
    expect(live.runs.x.lines.length).toBe(400);
    expect(live.runs.x.lines[399]).toBe('line 449');
    expect(live.runs.x.step).toBe(2);
    line({ id: 'x', line: 'late', step: 1 });
    expect(live.runs.x.step).toBe(2);
    end({ id: 'x', action: 'build', ok: true, secs: 300, msg: '' });
    // The end shows once the apps have been read again (so the card never shows the old state).
    expect(live.runs.x.ended).toBeNull();
    await new Promise((r) => setTimeout(r, 0));
    expect(live.runs.x.ended).toEqual({ ok: true, secs: 300, msg: '' });
    line({ id: 'x', line: 'after the end', step: 3 });
    expect(live.runs.x.lines.at(-1)).toBe('late');
    dismiss('x');
    expect(live.runs.x).toBeUndefined();
  });
});
