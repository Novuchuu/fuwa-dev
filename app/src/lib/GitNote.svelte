<script lang="ts">
  import { live, start } from './live.svelte';
  import { gitNote } from './fmt';
  import type { AppInfo } from './api';

  /*
   * The soft note that shows up only when the folder isn't the same as GitHub (design A): one sentence and, when
   * Get latest can sort it out, its button. On an app's page (`files`) it also lists the changed files, with the
   * ones builds change by themselves marked as fine.
   */
  let { app, files = false }: { app: AppInfo; files?: boolean } = $props();
  const note = $derived(gitNote(app));
  const run = $derived(live.runs[app.id]);
  const going = $derived(!!run && !run.ended);
  const SHOW = 8;
  const list = $derived(app.git.files.slice(0, SHOW));
</script>

{#if note}
  <div class="note" role="status">
    <span>{note.text}</span>
    {#if note.fix}<button type="button" class="btn go" disabled={going} onclick={() => start(app.id, 'pull')}>{note.fix}</button>{/if}
  </div>
{/if}
{#if files && app.git.files.length}
  <ul class="files" aria-label="Changed files">
    {#each list as f (f.path)}<li>{f.path}{#if f.build}<small>&ensp;· changed by the build, fine</small>{/if}</li>{/each}
    {#if app.git.files.length > SHOW}<li><small>and {app.git.files.length - SHOW} more</small></li>{/if}
  </ul>
{/if}

<style>
  .note { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 14px; background: var(--warn-soft); color: var(--warn); font-size: 13px; }
  .note span { flex: 1; min-width: 0; }
  .note .btn { flex: none; padding: 6px 14px; }
  .files { margin: 0; padding: 10px 14px; list-style: none; background: var(--card); border: 1px solid var(--rule); border-radius: 12px; font: 12px/1.7 Consolas, ui-monospace, monospace; color: #4a4858; overflow-wrap: anywhere; }
  .files small { font-family: var(--body); color: var(--ink-soft); }
</style>
