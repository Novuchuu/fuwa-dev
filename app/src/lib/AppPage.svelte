<script lang="ts">
  import AppIcon from './AppIcon.svelte';
  import GitNote from './GitNote.svelte';
  import { live, start, dismiss, refresh } from './live.svelte';
  import { stopRun, setVersion, openThing, addApp, type Action, type AppInfo } from './api';
  import { gitWords, when, took, progress, LABEL, DONE, RUNNING } from './fmt';

  /*
   * One app's page (design A): the apps down the side, this app's four buttons, the smaller ones (version,
   * changelog, last log, folder), and either the run going on (steps, progress, output, Stop) or what ran recently.
   */
  let { app, onpick, onhome, onpublish }: { app: AppInfo; onpick: (id: string) => void; onhome: () => void; onpublish: () => void } = $props();

  const run = $derived(live.runs[app.id]);
  const going = $derived(!!run && !run.ended);
  const git = $derived(gitWords(app));
  const steps = $derived(run ? (app.steps[run.action] ?? []) : []);

  /* A ticking clock for the progress bar. */
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  const prog = $derived(run && !run.ended ? progress((now - run.started) / 1000, app.usual[run.action] ?? 0, run.step, steps.length) : { pct: 100, left: '' });

  /* The output keeps itself scrolled to the newest line. */
  let out = $state<HTMLPreElement>();
  $effect(() => {
    void run?.lines.length;
    if (out) out.scrollTop = out.scrollHeight;
  });

  let msg = $state('');
  let editing = $state(false);
  let ver = $state('');
  async function saveVersion() {
    msg = '';
    try {
      const changed = await setVersion(app.id, ver);
      editing = false;
      msg = changed.length ? `Now ${ver.trim()}. Add a section for it to the changelog.` : 'It was already ' + ver.trim() + '.';
      await refresh();
    } catch (e) {
      msg = (e as Error).message;
    }
  }
  async function show(what: Parameters<typeof openThing>[1]) {
    msg = '';
    try {
      await openThing(app.id, what);
    } catch (e) {
      msg = (e as Error).message;
    }
  }
  const lastAction = $derived((run?.action ?? app.recent[0]?.action ?? '') as Action | '');
  async function add() {
    msg = '';
    try {
      const name = await addApp();
      if (name) {
        msg = name + ' added.';
        await refresh();
      }
    } catch (e) {
      msg = (e as Error).message;
    }
  }
</script>

<div class="page">
  <nav aria-label="Apps">
    <button type="button" class="brand" onclick={onhome} aria-label="All apps">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="#c98a4b" aria-hidden="true"><circle cx="12" cy="6.2" r="4" /><circle cx="17.6" cy="10.3" r="4" /><circle cx="15.4" cy="17" r="4" /><circle cx="8.6" cy="17" r="4" /><circle cx="6.4" cy="10.3" r="4" /><circle cx="12" cy="12" r="2.6" fill="#fbfbfd" /></svg>
      <b>Fuwa Dev</b>
    </button>
    {#each live.apps as a (a.id)}
      {@const r = live.runs[a.id]}
      <button type="button" class="pick" class:on={a.id === app.id} style={a.id === app.id ? `background:${a.tint}` : ''} onclick={() => onpick(a.id)}>
        <AppIcon app={a} size={34} />
        <span class="who"><b>{a.name}</b><small class="sub">{r && !r.ended ? RUNNING[r.action] + '…' : a.version}</small></span>
      </button>
    {/each}
    <button type="button" class="add" onclick={add}>＋ Add an app</button>
  </nav>

  <main>
    <header>
      <AppIcon {app} size={52} />
      <div class="title">
        <h1>{app.name}</h1>
        <span class="sub">{app.version} · {git.text}{app.built ? ' · built ' + when(app.built * 1000) : ''}</span>
      </div>
      <button type="button" class="btn" onclick={() => show('folder')}>Open folder</button>
    </header>
    {#if !going}<GitNote {app} files />{/if}

    <div class="big">
      <button type="button" class="act go" style="background:{app.color}" disabled={going} onclick={() => start(app.id, 'build')}><b>Build release</b><span>Windows + Android</span></button>
      <button type="button" class="act" disabled={going} onclick={() => start(app.id, 'pc')}><b>Update this PC</b><span>Rebuild and install</span></button>
      <button type="button" class="act" disabled={going} onclick={() => start(app.id, 'apk')}><b>Build APK</b><span>Android only</span></button>
      <button type="button" class="act" disabled={going || !app.repo} onclick={onpublish}><b>Publish</b><span>{app.repo ? 'GitHub release' : 'No repo in fuwa-app.json'}</span></button>
    </div>

    <div class="small">
      {#if editing}
        <form
          class="ver"
          onsubmit={(e) => {
            e.preventDefault();
            saveVersion();
          }}
        >
          <label for="ver" class="sub">Version</label>
          <input id="ver" bind:value={ver} inputmode="decimal" autocomplete="off" />
          <button type="submit" class="btn go">Save</button>
          <button type="button" class="btn" onclick={() => (editing = false)}>Cancel</button>
        </form>
      {:else}
        <button type="button" class="btn" disabled={going} onclick={() => ((ver = app.version), (editing = true))}>Version {app.version}</button>
      {/if}
      <button type="button" class="btn" onclick={() => show('changelog')}>Changelog</button>
      <button type="button" class="btn" onclick={() => show('release')}>Release folder</button>
      {#if lastAction}<button type="button" class="btn" onclick={() => show(lastAction)}>Last log</button>{/if}
    </div>
    {#if msg}<p class="msg" role="status">{msg}</p>{/if}

    {#if run}
      <section class="run" aria-live="polite">
        <div class="runHead">
          <b>{run.ended ? (run.ended.ok ? DONE[run.action] : LABEL[run.action] + ' stopped') : RUNNING[run.action]}</b>
          <span class="sub">{run.ended ? (run.ended.ok ? took(run.ended.secs) : run.ended.msg) : prog.left}</span>
        </div>
        <div class="bar" class:bad={run.ended && !run.ended.ok}><i style="width:{run.ended ? 100 : prog.pct}%;background:{run.ended && !run.ended.ok ? 'var(--bad)' : app.color}"></i></div>
        {#if steps.length}
          <ol class="steps">
            {#each steps as s, i (i)}
              <li class:done={run.ended?.ok || i < run.step} class:now={!run.ended && i === run.step}>{s}</li>
            {/each}
          </ol>
        {/if}
        <pre bind:this={out}>{run.lines.join('\n')}</pre>
        <div class="runBtns">
          <button type="button" class="btn" onclick={() => show(run.action)}>Full log</button>
          {#if run.ended}
            {#if run.ended.ok && run.action === 'build'}<button type="button" class="btn" onclick={() => show('release')}>Release folder</button>{/if}
            <button type="button" class="btn" onclick={() => dismiss(app.id)}>OK</button>
          {:else if run.action !== 'pull'}
            <button type="button" class="btn" onclick={() => stopRun(app.id)}>Stop</button>
          {/if}
        </div>
      </section>
    {:else}
      <section class="recent">
        <h2>Recent</h2>
        {#each app.recent as r (r.start)}
          <div class="row"><span>{r.ok ? '' : '✕ '}{r.ok ? DONE[r.action as Action] : LABEL[r.action as Action] + ' stopped'} {r.version}</span><span class="sub">{when(r.start)} · {took(r.secs)}</span></div>
        {:else}
          <p class="sub">Nothing yet.</p>
        {/each}
      </section>
    {/if}
  </main>
</div>

<style>
  .page { display: flex; height: 100vh; }
  nav { flex: none; width: 224px; padding: 18px 12px; background: var(--card); border-right: 1px solid var(--rule); display: flex; flex-direction: column; gap: 4px; overflow-y: auto; }
  .brand { display: flex; align-items: center; gap: 8px; padding: 2px 8px 16px; border: 0; background: none; text-align: left; }
  .brand b { font-family: var(--display); font-weight: 500; font-size: 19px; }
  .pick { display: flex; align-items: center; gap: 10px; padding: 8px; border: 0; border-radius: 12px; background: none; text-align: left; }
  .pick:hover:not(.on) { background: var(--bg); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .who b { font-size: 14px; }
  .who small { font-size: 12px; }
  .add { margin-top: 6px; padding: 10px 8px; border: 1px dashed #c9c8d3; border-radius: 12px; background: none; color: var(--ink-soft); font-size: 13px; text-align: left; }
  main { flex: 1; min-width: 0; padding: 26px 30px; display: flex; flex-direction: column; gap: 18px; overflow-y: auto; }
  header { display: flex; align-items: center; gap: 14px; }
  .title { flex: 1; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  h1 { font-size: 24px; }
  .big { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .act { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 16px; border: 1px solid var(--rule); border-radius: 16px; background: var(--card); text-align: left; }
  .act:hover:not(:disabled) { background: var(--accent-soft); }
  .act b { font-size: 15px; }
  .act span { font-size: 12px; color: var(--ink-soft); }
  .act.go { border: 0; color: #fff; }
  .act.go span { color: #ffffffd0; }
  .act.go:hover:not(:disabled) { filter: brightness(1.06); }
  .small { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .ver { display: flex; gap: 8px; align-items: center; }
  .ver input { width: 90px; padding: 7px 10px; border: 1px solid var(--rule); border-radius: 10px; font: inherit; background: #fff; }
  .msg { margin: 0; color: var(--ink-soft); }
  .run, .recent { flex: 1; min-height: 220px; padding: 16px 18px; background: var(--card); border: 1px solid var(--rule); border-radius: 16px; display: flex; flex-direction: column; gap: 10px; }
  .runHead { display: flex; justify-content: space-between; gap: 12px; }
  .bar { height: 6px; border-radius: 9px; background: var(--accent-soft); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 9px; transition: width 0.8s; }
  .steps { display: flex; flex-wrap: wrap; gap: 6px 24px; margin: 0; padding: 0; list-style: none; }
  .steps li { color: #76748a; }
  .steps li::before { content: '○  '; }
  .steps li.done { color: var(--accent); }
  .steps li.done::before { content: '✓  '; }
  .steps li.now { color: var(--ink); font-weight: 700; }
  .steps li.now::before { content: '●  '; }
  pre { flex: 1; min-height: 120px; margin: 0; padding: 12px 14px; overflow: auto; background: var(--bg); border-radius: 12px; font: 12px/1.6 Consolas, ui-monospace, monospace; color: #4a4858; white-space: pre-wrap; overflow-wrap: anywhere; }
  .runBtns { display: flex; justify-content: flex-end; gap: 8px; }
  h2 { font-size: 16px; }
  .row { display: flex; justify-content: space-between; gap: 12px; }
</style>
