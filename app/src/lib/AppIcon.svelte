<script lang="ts">
  import type { AppInfo } from './api';
  /* The app's own icon, or its flower in its colors when it has none. */
  let { app, size = 40 }: { app: Pick<AppInfo, 'icon' | 'color' | 'tint'>; size?: number } = $props();
</script>

<span class="ic" style="width:{size}px;height:{size}px;border-radius:{Math.round(size / 3.6)}px;background:{app.tint}">
  {#if app.icon}
    <img src={app.icon} alt="" width={size} height={size} />
  {:else}
    <svg width={size * 0.6} height={size * 0.6} viewBox="0 0 24 24" fill={app.color} aria-hidden="true">
      <circle cx="12" cy="6.2" r="4" /><circle cx="17.6" cy="10.3" r="4" /><circle cx="15.4" cy="17" r="4" /><circle cx="8.6" cy="17" r="4" /><circle cx="6.4" cy="10.3" r="4" /><circle cx="12" cy="12" r="2.6" fill="#fbfbfd" />
    </svg>
  {/if}
</span>

<style>
  .ic { flex: none; display: inline-flex; align-items: center; justify-content: center; overflow: hidden; }
  img { width: 100%; height: 100%; object-fit: cover; }
</style>
