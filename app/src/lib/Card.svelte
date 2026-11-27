<script lang="ts">
  import AppIcon from './AppIcon.svelte';
  import GitNote from './GitNote.svelte';
  import { live, start } from './live.svelte';
  import { gitWords, gitNote, when, RUNNING } from './fmt';
  import type { Action, AppInfo } from './api';

  /* One app on the home screen (design B): where it stands, and Build / Update PC / Publish. "More" opens its page. */
  let { app, onopen, onpublish }: { app: AppInfo; onopen: () => void; onpublish: () => void } = $props();
  const run = $derived(live.runs[app.id]);
  const going = $derived(!!run && !run.ended);
  const git = $derived(gitWords(app));
  const note = $derived(gitNote(app));
  const sub = $derived(app.version + (app.built ? ' · built ' + when(app.built * 1000) : ' · not built yet'));
</script>

<article class="card">
  <button type="button" class="top" onclick={onopen} aria-label="Open {app.name}">
    <AppIcon {app} size={48} />
    <span class="who"><b>{app.name}</b><small class="sub">{sub}</small></span>
  </button>
  {#if going && run}
    <span class="chip run">{RUNNING[run.action]}…</span>
  {:else if note}
    <GitNote {app} />
  {:else}
    <span class="chip" class:warn={git.warn}>{git.text}</span>
  {/if}
  {#if run?.ended && !run.ended.ok && run.action === 'pull'}<p class="bad">{run.ended.msg}</p>{/if}
  <div class="acts">
    <button type="button" class="act go" style="background:{app.color};border-color:{app.color}" disabled={going} onclick={() => start(app.id, 'build' as Action)}>Build</button>
    <button type="button" class="act" disabled={going} onclick={() => start(app.id, 'pc')}>Update PC</button>
    <button type="button" class="act" disabled={going || !app.repo} onclick={onpublish}>Publish</button>
  </div>
  <button type="button" class="more" style="color:{app.color}" onclick={onopen}>More: APK only, version, changelog, logs</button>
</article>

<style>
  .card { display: flex; flex-direction: column; gap: 14px; padding: 20px; background: var(--card); border: 1px solid var(--rule); border-radius: 20px; }
  .top { display: flex; align-items: center; gap: 12px; padding: 0; border: 0; background: none; text-align: left; }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .who b { font-family: var(--display); font-weight: 500; font-size: 20px; }
  .who small { font-size: 13px; }
  .chip { align-self: flex-start; }
  .acts { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .act { padding: 10px 0; border: 1px solid var(--rule); border-radius: 12px; background: var(--card); font-size: 13px; font-weight: 700; }
  .act:hover:not(:disabled) { background: var(--accent-soft); }
  .act.go { color: #fff; }
  .act.go:hover:not(:disabled) { filter: brightness(1.06); background: inherit; }
  .bad { margin: 0; color: var(--bad); font-size: 13px; }
  .more { align-self: flex-start; padding: 0; border: 0; background: none; font-size: 13px; font-weight: 700; }
</style>
