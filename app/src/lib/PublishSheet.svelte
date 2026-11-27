<script lang="ts">
  import { onMount } from 'svelte';
  import { publishPlan, type AppInfo, type PublishPlan } from './api';
  import { start } from './live.svelte';

  /*
   * Publish: what the GitHub release will be (version, files, notes from the changelog), and one button. Nothing is
   * published before it's pressed. Uses the GitHub CLI on this PC (signed in once, as make-release.bat does).
   */
  let { app, onclose }: { app: AppInfo; onclose: () => void } = $props();
  let plan = $state<PublishPlan | null>(null);
  let err = $state('');
  onMount(() => {
    publishPlan(app.id).then((p) => (plan = p), (e) => (err = (e as Error).message));
    const key = (e: KeyboardEvent) => e.key === 'Escape' && onclose();
    addEventListener('keydown', key);
    return () => removeEventListener('keydown', key);
  });
  function go() {
    void start(app.id, 'publish');
    onclose();
  }
</script>

<div class="back" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="pubTitle">
    <h2 id="pubTitle">Publish {app.name} {plan?.version ?? ''}</h2>
    {#if err}
      <p class="bad">{err}</p>
    {:else if !plan}
      <p class="sub">Reading…</p>
    {:else}
      <p class="sub">A GitHub release v{plan.version} on {plan.repo}, from main.</p>
      <ul>
        {#each plan.files as f (f.name)}<li class:missing={!f.ready}>{f.ready ? '✓' : '✕'} {f.name}</li>{/each}
      </ul>
      {#if plan.notes}<pre>{plan.notes}</pre>{/if}
      {#if plan.problem}<p class="bad">{plan.problem}</p>{/if}
    {/if}
    <div class="row">
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button type="button" class="btn go" disabled={!plan || !!plan.problem} onclick={go}>Publish</button>
    </div>
  </div>
</div>

<style>
  .back { position: fixed; inset: 0; z-index: 20; background: #2c2b3640; display: flex; align-items: center; justify-content: center; padding: 24px; }
  .sheet { width: min(560px, 100%); max-height: 100%; overflow: auto; display: flex; flex-direction: column; gap: 12px; padding: 22px 24px; background: var(--card); border-radius: 20px; box-shadow: 0 12px 40px #0003; }
  h2 { font-size: 20px; }
  p { margin: 0; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; }
  li { color: var(--accent); }
  li.missing { color: var(--bad); }
  pre { margin: 0; max-height: 220px; overflow: auto; padding: 12px 14px; background: var(--bg); border-radius: 12px; font: 12px/1.6 Consolas, ui-monospace, monospace; white-space: pre-wrap; }
  .bad { color: var(--bad); }
  .row { display: flex; justify-content: flex-end; gap: 8px; }
</style>
