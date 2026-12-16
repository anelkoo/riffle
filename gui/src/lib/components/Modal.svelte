<script lang="ts">
  // Centered dialog. Closes on Escape or a click outside.
  import type { Snippet } from "svelte";
  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={title}>
    <header>
      <h2>{title}</h2>
      <button aria-label="Close" onclick={onclose}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.75"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </header>
    <div class="body">{@render children()}</div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed; inset: 0; z-index: 50; display: grid; place-items: center;
    background: rgb(0 0 0 / 0.55); backdrop-filter: blur(6px);
    animation: fade 120ms ease-out;
  }
  .dialog {
    width: min(460px, 92vw); max-height: 70vh; display: flex; flex-direction: column;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.5); animation: pop 140ms ease-out;
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: 14px 16px; border-bottom: 1px solid var(--border); }
  h2 { margin: 0; font-size: 15px; font-weight: 600; }
  header button { color: var(--text-dim); padding: 4px; border-radius: var(--radius-sm); }
  header button:hover { color: var(--text); background: var(--surface-2); }
  .body { overflow: auto; padding: 8px; }
  @keyframes fade { from { opacity: 0; } }
  @keyframes pop { from { opacity: 0; transform: scale(0.97); } }
</style>
