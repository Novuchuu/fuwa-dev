import { describe, expect, it } from 'vitest';
import { took, when, gitWords, progress } from '$lib/fmt';
import { live, line, end, dismiss } from '$lib/live.svelte';
import type { AppInfo } from '$lib/api';

const app = (git: AppInfo['git']): AppInfo => ({ id: 'x', name: 'Fuwa Note', slug: 'fuwa-note', color: '#6b5a9c', tint: '#e6e1f2', icon: null, version: '0.2.0', repo: 'Novuchuu/fuwa-note', git, files: [], built: 0, running: '', usual: {}, steps: {}, recent: [] });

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
    expect(gitWords(app({ linked: false, changes: 0, ahead: 0 }))).toEqual({ text: 'Not linked to GitHub', warn: false });
    expect(gitWords(app({ linked: true, changes: 0, ahead: 0 })).text).toBe('Same as GitHub');
    expect(gitWords(app({ linked: true, changes: 1, ahead: 0 }))).toEqual({ text: '1 change not on GitHub', warn: true });
    expect(gitWords(app({ linked: true, changes: 2, ahead: 1 })).text).toBe('3 changes not on GitHub');
  });
  it('estimates what is left from earlier runs, or from the steps', () => {
    expect(progress(60, 360, 0, 4)).toEqual({ pct: (60 / 360) * 100, left: 'about 5 min left' });
    expect(progress(350, 360, 3, 4).left).toBe('almost done');
    expect(progress(500, 360, 3, 4)).toEqual({ pct: 95, left: 'taking longer than usual' });
    expect(progress(10, 0, 2, 4)).toEqual({ pct: 50, left: '' });
  });
});

describe('a run on screen', () => {
  it('keeps the newest output and its step, then the end', () => {
    live.runs.x = { action: 'build', step: 0, lines: [], started: Date.now(), ended: null };
    for (let i = 0; i < 450; i++) line({ id: 'x', line: 'line ' + i, step: i > 100 ? 2 : 1 });
    expect(live.runs.x.lines.length).toBe(400);
    expect(live.runs.x.lines[399]).toBe('line 449');
    expect(live.runs.x.step).toBe(2);
    line({ id: 'x', line: 'late', step: 1 });
    expect(live.runs.x.step).toBe(2);
    end({ id: 'x', action: 'build', ok: true, secs: 300, msg: '' });
    expect(live.runs.x.ended).toEqual({ ok: true, secs: 300, msg: '' });
    line({ id: 'x', line: 'after the end', step: 3 });
    expect(live.runs.x.lines.at(-1)).toBe('late');
    dismiss('x');
    expect(live.runs.x).toBeUndefined();
  });
});
