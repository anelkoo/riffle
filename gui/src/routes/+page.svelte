<script lang="ts">
  // The whole app: owns all data and talks to Rust; components only draw.
  import { onMount } from "svelte";
  import { api, type Device, type ListRef, type NowPlaying, type Playlist, type Track } from "$lib/api";
  import Sidebar from "$lib/components/Sidebar.svelte";
  import TrackList from "$lib/components/TrackList.svelte";
  import PlayerBar from "$lib/components/PlayerBar.svelte";
  import Modal from "$lib/components/Modal.svelte";

  let user = $state("");
  let playlists = $state<Playlist[]>([]);
  let list = $state<ListRef | null>(null);
  let tracks = $state<Track[]>([]);
  let loading = $state(false);
  let now = $state<NowPlaying | null>(null);
  let toast = $state<{ text: string; error: boolean } | null>(null);
  let fatal = $state("");

  // Open dialogs
  let queueOpen = $state<Track[] | null>(null);
  let devicesOpen = $state<Device[] | null>(null);
  let pickFor = $state<Track | null>(null); // add this song to a playlist
  let newPlaylist = $state<string | null>(null);

  let toastTimer: ReturnType<typeof setTimeout>;
  function say(text: string, error = false) {
    toast = { text, error };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), error ? 5000 : 2500);
  }

  /** Runs a Rust call; errors become a red toast instead of a crash. */
  async function run<T>(p: Promise<T>, ok?: string): Promise<T | undefined> {
    try {
      const r = await p;
      if (ok) say(ok);
      return r;
    } catch (e) {
      say(String(e), true);
    }
  }

  let loadId = 0;
  async function open(l: ListRef) {
    const id = ++loadId;
    list = l;
    loading = true;
    tracks = [];
    const r = await run(api.tracks(l));
    if (id !== loadId) return; // a newer list was opened meanwhile
    tracks = r ?? [];
    loading = false;
  }

  // Spotify reports the old volume/position for a few seconds after a change.
  // Until then keep what the user set, so the sliders do not jump back.
  let holdUntil = { volume: 0, seek: 0 };

  async function refreshNow() {
    try {
      const fresh = await api.nowPlaying();
      const t = Date.now();
      if (fresh && now) {
        if (t < holdUntil.volume) fresh.volume = now.volume;
        if (t < holdUntil.seek && fresh.track?.uri === now.track?.uri) fresh.progress_ms = now.progress_ms;
      }
      now = fresh;
    } catch {
      /* keep the last state; the next poll tries again */
    }
  }

  async function play(index: number) {
    if (!list) return;
    await run(api.play(list, tracks, index));
    setTimeout(refreshNow, 600);
  }

  async function control(action: string, value?: number) {
    // Show the change at once; the next poll corrects it.
    if (now) {
      if (action === "pause") now.is_playing = false;
      if (action === "resume") now.is_playing = true;
      if (action === "volume") now.volume = value ?? now.volume;
      if (action === "seek") now.progress_ms = value ?? now.progress_ms;
      if (action === "volume" || action === "seek") holdUntil[action] = Date.now() + 4000;
      if (action === "shuffle") now.shuffle = value === 1;
    }
    await run(api.control(action, value));
    setTimeout(refreshNow, 400);
  }

  onMount(() => {
    (async () => {
      // Opened in a normal browser (e.g. localhost:1420) instead of the app window.
      if (!("__TAURI_INTERNALS__" in window)) {
        fatal = "browser";
        return;
      }
      try {
        user = await api.me();
      } catch (e) {
        fatal = String(e);
        return;
      }
      run(api.playlists()).then((p) => (playlists = p ?? []));
      open({ kind: "liked", label: "Liked Songs" });
      refreshNow();
    })();
    // Ask Spotify every 3 s, move the bar locally every second.
    const poll = setInterval(refreshNow, 3000);
    const tick = setInterval(() => {
      if (now?.is_playing && now.track) now.progress_ms = Math.min(now.progress_ms + 1000, now.track.duration_ms);
    }, 1000);
    return () => {
      clearInterval(poll);
      clearInterval(tick);
    };
  });

  const focusInput = (placeholder: string) =>
    document.querySelector<HTMLInputElement>(`input[placeholder="${placeholder}"]`)?.focus();

  // Keyboard shortcuts, same idea as the terminal app. Ignored while typing,
  // except the Ctrl shortcuts that jump into a text field.
  function onkey(e: KeyboardEvent) {
    const typing = ["INPUT", "TEXTAREA"].includes((e.target as HTMLElement).tagName);
    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.key.toLowerCase() === "k") return (e.preventDefault(), focusInput("Search songs"));
    if (ctrl && e.key.toLowerCase() === "f") return (e.preventDefault(), focusInput("Filter"));
    if (typing) return;
    if (e.key === "/") return (e.preventDefault(), focusInput("Search songs"));
    if (!now) return;
    const vol = now.volume ?? 50;
    const keys: Record<string, () => void> = {
      " ": () => control(now!.is_playing ? "pause" : "resume"),
      ArrowRight: () => control("next"),
      ArrowLeft: () => control("previous"),
      ArrowUp: () => control("volume", Math.min(100, vol + 10)),
      ArrowDown: () => control("volume", Math.max(0, vol - 10)),
      s: () => control("shuffle", now!.shuffle ? 0 : 1),
      r: () => control("repeat", now!.repeat === "context" ? 1 : now!.repeat === "track" ? 2 : 0),
    };
    // Arrows need Ctrl so they still scroll lists; letters and Space work alone.
    const action = e.key.startsWith("Arrow") ? (ctrl ? keys[e.key] : undefined) : !ctrl ? keys[e.key] : undefined;
    if (action) {
      e.preventDefault();
      action();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

{#if fatal}
  <main class="fatal">
    {#if fatal === "browser"}
      <h1>Open Riffle in its own window</h1>
      <p>This page only works inside the Riffle app, not in a web browser.</p>
      <p class="dim">Start it with <code>npm run tauri dev</code> in the <code>gui</code> folder, then use the window that opens.</p>
    {:else}
      <h1>Riffle can't start</h1>
      <p>{fatal}</p>
      {#if fatal.includes("client_id")}
        <p class="dim">Run <code>riffle-tui setup &lt;client-id&gt;</code> in a terminal once, then open Riffle again.</p>
      {/if}
    {/if}
  </main>
{:else}
  <div class="app">
    <Sidebar
      {user}
      {playlists}
      selected={list}
      onselect={open}
      onsearch={(q) => open({ kind: "search", arg: q, label: `Search: ${q}` })}
      onnewplaylist={() => (newPlaylist = "")}
      ondropsong={(id, uri) => {
        const p = playlists.find((p) => p.id === id);
        run(api.addToPlaylist(id, uri), `Added to ${p?.name ?? "playlist"}`);
      }}
    />
    <main>
      <TrackList
        {list}
        {tracks}
        {loading}
        currentUri={now?.track?.uri ?? null}
        isPlaying={now?.is_playing ?? false}
        onplay={play}
        onqueue={(t) => run(api.addToQueue(t.uri), `Added to queue: ${t.name}`)}
        onlike={async (t) => {
          const liked = await run(api.toggleLike(t.uri));
          if (liked !== undefined) say(liked ? `Liked ${t.name}` : `Removed like: ${t.name}`);
        }}
        onaddtoplaylist={(t) => (pickFor = t)}
        onremove={list?.kind === "playlist"
          ? async (t) => {
              if (!confirm(`Remove "${t.name}" from this playlist?`)) return;
              await run(api.removeFromPlaylist(list!.arg!, t.uri), `Removed ${t.name}`);
              open(list!);
            }
          : null}
        onopenalbum={(t) => t.album_uri && open({ kind: "album", arg: t.album_uri, label: t.album })}
        onopenartist={(t) => {
          const artist = t.artists.split(", ")[0];
          open({ kind: "artist", arg: artist, label: artist });
        }}
      />
    </main>
    <PlayerBar
      {now}
      oncontrol={control}
      onqueue={async () => (queueOpen = (await run(api.queue())) ?? null)}
      ondevices={async () => (devicesOpen = (await run(api.devices())) ?? null)}
    />
  </div>
{/if}

{#if queueOpen}
  <Modal title="Up next" onclose={() => (queueOpen = null)}>
    {#each queueOpen.slice(0, 30) as t, i (t.uri + i)}
      <div class="row">
        <span class="dim num">{i + 1}</span>
        <span class="grow"><b>{t.name}</b><br /><span class="dim">{t.artists}</span></span>
      </div>
    {:else}
      <p class="dim pad">The queue is empty.</p>
    {/each}
  </Modal>
{/if}

{#if devicesOpen}
  <Modal title="Play on" onclose={() => (devicesOpen = null)}>
    {#each devicesOpen as d (d.id)}
      <button
        class="row pick"
        onclick={async () => {
          devicesOpen = null;
          await run(api.transfer(d.id), `Playing on ${d.name}`);
          setTimeout(refreshNow, 800);
        }}
      >
        <span class="grow">{d.name}</span>
        {#if d.active}<span class="badge">active</span>{/if}
      </button>
    {:else}
      <p class="dim pad">No device found. Riffle starts Spotify in the background when you play a song.</p>
    {/each}
  </Modal>
{/if}

{#if pickFor}
  {@const song = pickFor}
  <Modal title={`Add "${song.name}" to…`} onclose={() => (pickFor = null)}>
    {#each playlists as p (p.id)}
      <button
        class="row pick"
        onclick={async () => {
          pickFor = null;
          await run(api.addToPlaylist(p.id, song.uri), `Added to ${p.name}`);
        }}
      >
        <span class="grow">{p.name}</span><span class="dim">{p.total}</span>
      </button>
    {/each}
  </Modal>
{/if}

{#if newPlaylist !== null}
  <Modal title="New playlist" onclose={() => (newPlaylist = null)}>
    <form
      class="pad"
      onsubmit={async (e) => {
        e.preventDefault();
        const name = newPlaylist?.trim();
        if (!name) return;
        newPlaylist = null;
        await run(api.createPlaylist(name), `Created ${name}`);
        playlists = (await run(api.playlists())) ?? playlists;
      }}
    >
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" placeholder="Playlist name" bind:value={newPlaylist} autofocus />
      <button class="primary" type="submit">Create</button>
    </form>
  </Modal>
{/if}

{#if toast}
  <div class="toast" class:error={toast.error} role="status">{toast.text}</div>
{/if}

<style>
  .app {
    height: 100vh;
    display: grid;
    grid-template-columns: 260px 1fr;
    grid-template-rows: 1fr 88px;
  }
  .app > :global(:last-child) { grid-column: 1 / -1; }
  main { min-width: 0; min-height: 0; overflow: hidden; }
  .fatal { padding: 48px; max-width: 640px; }
  .fatal h1 { font-size: 22px; }
  .dim { color: var(--text-dim); }
  .pad { padding: 8px 10px; }
  .row { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 10px; border-radius: var(--radius-sm); text-align: left; }
  .pick:hover { background: var(--surface-2); }
  .num { width: 22px; text-align: right; }
  .grow { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .badge { font-size: 11px; padding: 2px 8px; border-radius: 99px; background: var(--accent); color: var(--accent-text); }
  form { display: flex; gap: 8px; }
  .field { flex: 1; padding: 8px 10px; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .primary { padding: 8px 14px; border-radius: var(--radius-sm); background: var(--accent); color: var(--accent-text); font-weight: 600; }
  .toast {
    position: fixed; left: 50%; bottom: 104px; transform: translateX(-50%); z-index: 60;
    padding: 10px 16px; border-radius: 99px; background: var(--surface-2); border: 1px solid var(--border);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.4); animation: up 160ms ease-out; max-width: 70vw;
  }
  .toast.error { border-color: var(--danger); color: var(--danger); }
  @keyframes up { from { opacity: 0; transform: translate(-50%, 8px); } }
</style>
