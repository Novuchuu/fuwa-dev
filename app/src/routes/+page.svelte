<script lang="ts">
  /*
   * Fuwa Dev: all the Fuwa apps as cards (design B); a card opens that app's page with the list on the side
   * (design A). Builds run in the background and keep going while you look at another app.
   */
  import '../app.css';
  import { onMount } from 'svelte';
  import { live, refresh, listen } from '$lib/live.svelte';
  import { addApp } from '$lib/api';
  import Card from '$lib/Card.svelte';
  import AppPage from '$lib/AppPage.svelte';
  import PublishSheet from '$lib/PublishSheet.svelte';

  let open = $state('');
  let publishing = $state('');
  const app = $derived(live.apps.find((a) => a.id === open));
  const pubApp = $derived(live.apps.find((a) => a.id === publishing));
  let msg = $state('');

  onMount(() => {
    let stop = () => {};
    listen().then((f) => (stop = f));
    refresh();
    /* Versions, git and built files change outside the app: look again every half minute and on coming back. */
    const t = setInterval(refresh, 30_000);
    const back = () => document.visibilityState === 'visible' && refresh();
    document.addEventListener('visibilitychange', back);
    return () => {
      stop();
      clearInterval(t);
      document.removeEventListener('visibilitychange', back);
    };
  });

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

{#if app}
  <AppPage {app} onpick={(id) => (open = id)} onhome={() => (open = '')} onpublish={() => (publishing = app.id)} />
{:else}
  <div class="home">
    <header>
      <svg width="22" height="22" viewBox="0 0 24 24" fill="#c98a4b" aria-hidden="true"><circle cx="12" cy="6.2" r="4" /><circle cx="17.6" cy="10.3" r="4" /><circle cx="15.4" cy="17" r="4" /><circle cx="8.6" cy="17" r="4" /><circle cx="6.4" cy="10.3" r="4" /><circle cx="12" cy="12" r="2.6" fill="#fbfbfd" /></svg>
      <h1>Fuwa Dev</h1>
    </header>
    {#if live.msg || msg}<p class="msg" role="status">{live.msg || msg}</p>{/if}
    <main>
      {#each live.apps as a (a.id)}
        <Card app={a} onopen={() => (open = a.id)} onpublish={() => (publishing = a.id)} />
      {/each}
      <button type="button" class="addCard" onclick={add}><span aria-hidden="true">＋</span>Add an app</button>
    </main>
    {#if live.loaded && !live.apps.length}<p class="sub empty">No Fuwa apps in Documents yet.</p>{/if}
  </div>
{/if}

{#if pubApp}<PublishSheet app={pubApp} onclose={() => (publishing = '')} />{/if}

<style>
  .home { min-height: 100vh; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 10px; padding: 18px 30px; background: var(--card); border-bottom: 1px solid var(--rule); }
  h1 { font-size: 20px; }
  main { padding: 28px 30px; display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 18px; align-content: start; }
  .addCard { min-height: 240px; border: 1.5px dashed #c9c8d3; border-radius: 20px; background: none; color: var(--ink-soft); font-size: 15px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; }
  .addCard span { font-size: 28px; line-height: 1; }
  .msg { margin: 16px 30px 0; color: var(--ink-soft); }
  .empty { margin: 0 30px; }
</style>
