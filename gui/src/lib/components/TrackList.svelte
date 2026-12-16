<script lang="ts">
  import { mmss, type ListRef, type Track } from "$lib/api";

  type Props = {
    list: ListRef | null;
    tracks: Track[];
    loading: boolean;
    currentUri: string | null;
    isPlaying: boolean;
    onplay: (index: number) => void;
    onqueue: (t: Track) => void;
    onlike: (t: Track) => void;
    onaddtoplaylist: (t: Track) => void;
    onremove?: ((t: Track) => void) | null;
    onopenalbum: (t: Track) => void;
    onopenartist: (t: Track) => void;
  };

  type Row = { track: Track; index: number };

  let {
    list,
    tracks,
    loading,
    currentUri,
    isPlaying,
    onplay,
    onqueue,
    onlike,
    onaddtoplaylist,
    onremove = null,
    onopenalbum,
    onopenartist,
  }: Props = $props();

  let filter = $state("");
  let menu = $state<{ track: Track; index: number; x: number; y: number } | null>(null);
  let rootEl = $state<HTMLDivElement | null>(null);
  let menuEl = $state<HTMLDivElement | null>(null);

  const query = $derived(filter.trim().toLowerCase());

  const rows: Row[] = $derived(
    query
      ? tracks.reduce<Row[]>((acc, track, index) => {
          if (
            track.name.toLowerCase().includes(query) ||
            track.artists.toLowerCase().includes(query) ||
            track.album.toLowerCase().includes(query)
          ) {
            acc.push({ track, index });
          }
          return acc;
        }, [])
      : tracks.map((track, index) => ({ track, index }))
  );

  const totalMs = $derived(rows.reduce((sum, r) => sum + r.track.duration_ms, 0));

  function formatTotal(ms: number): string {
    const totalMin = Math.floor(ms / 60000);
    const hrs = Math.floor(totalMin / 60);
    const mins = totalMin % 60;
    if (hrs > 0) return mins > 0 ? `${hrs} hr ${mins} min` : `${hrs} hr`;
    if (totalMin > 0) return `${totalMin} min`;
    const secs = Math.floor(ms / 1000);
    return `${secs} sec`;
  }

  let prevListKey = "";
  $effect(() => {
    const key = list ? `${list.kind}:${list.arg ?? ""}:${list.label}` : "";
    if (key !== prevListKey) {
      prevListKey = key;
      filter = "";
      menu = null;
    }
  });

  $effect(() => {
    if (!menu) return;
    const onPointerDown = (e: PointerEvent) => {
      if (menuEl && !menuEl.contains(e.target as Node)) {
        menu = null;
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") menu = null;
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  });

  function openMenuAt(clientX: number, clientY: number, row: Row) {
    if (!rootEl) return;
    const rect = rootEl.getBoundingClientRect();
    const menuW = 216;
    const menuH = 210 + (row.track.album_uri ? 34 : 0) + (onremove ? 42 : 0);
    const x = Math.max(8, Math.min(clientX - rect.left, rect.width - menuW - 8));
    const y = Math.max(8, Math.min(clientY - rect.top, rect.height - menuH - 8));
    menu = { track: row.track, index: row.index, x, y };
  }

  function handleContextMenu(e: MouseEvent, row: Row) {
    e.preventDefault();
    openMenuAt(e.clientX, e.clientY, row);
  }

  function handleMoreClick(e: MouseEvent, row: Row) {
    e.stopPropagation();
    if (menu && menu.index === row.index) {
      menu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openMenuAt(e.clientX || r.left, e.clientY || r.bottom + 4, row);
  }

  function handleRowKeyDown(e: KeyboardEvent, row: Row) {
    if (e.key === "Enter" && e.target === e.currentTarget) {
      e.preventDefault();
      onplay(row.index);
    }
  }

  function runMenuAction(fn: () => void) {
    menu = null;
    fn();
  }

  const DRAG_TYPE = "application/x-riffle-uri";

  function handleDragStart(e: DragEvent, track: Track) {
    const dt = e.dataTransfer;
    if (!dt) return;
    dt.setData(DRAG_TYPE, track.uri);
    dt.setData("text/plain", `${track.name} - ${track.artists}`);
    dt.effectAllowed = "copy";

    // Render an off-screen pill so the browser snapshots it for the drag preview, then remove it.
    const pill = document.createElement("div");
    pill.textContent = track.name;
    Object.assign(pill.style, {
      position: "fixed",
      top: "-1000px",
      left: "-1000px",
      maxWidth: "240px",
      padding: "6px 12px",
      borderRadius: "999px",
      background: "var(--surface-2)",
      color: "var(--text)",
      border: "1px solid var(--accent)",
      font: "600 12px/1.2 var(--font)",
      whiteSpace: "nowrap",
      overflow: "hidden",
      textOverflow: "ellipsis",
      pointerEvents: "none",
    });
    document.body.appendChild(pill);
    dt.setDragImage(pill, 12, 14);
    requestAnimationFrame(() => pill.remove());
  }
</script>

<div class="tracklist" bind:this={rootEl}>
  <header class="header">
    <div class="header-left">
      <button
        type="button"
        class="play-btn"
        aria-label="Play"
        disabled={loading || rows.length === 0}
        onclick={() => rows.length > 0 && onplay(rows[0].index)}
      >
        <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round" aria-hidden="true">
          <polygon points="8 5 19 12 8 19 8 5" />
        </svg>
      </button>
      <div class="title-group">
        <h1 class="title">{list?.label ?? ""}</h1>
        <p class="meta">
          {#if loading}
            Loading…
          {:else}
            {rows.length} {rows.length === 1 ? "song" : "songs"} · {formatTotal(totalMs)}
          {/if}
        </p>
      </div>
    </div>

    <div class="filter-box">
      <svg class="filter-icon" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="m20 20-3.5-3.5" />
      </svg>
      <input
        type="text"
        class="filter-input"
        placeholder="Filter"
        aria-label="Filter"
        bind:value={filter}
      />
      {#if filter}
        <button
          type="button"
          class="clear-btn"
          aria-label="Clear filter"
          onclick={() => (filter = "")}
        >
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M18 6 6 18M6 6l12 12" />
          </svg>
        </button>
      {/if}
    </div>
  </header>

  <div class="table-scroll" onscroll={() => { if (menu) menu = null; }}>
    {#if !loading && rows.length === 0}
      <div class="empty">No songs here</div>
    {:else}
      <table class="table">
        <thead>
          <tr>
            <th class="col-num">#</th>
            <th class="col-title">Title</th>
            <th class="col-album">Album</th>
            <th class="col-dur">Duration</th>
            <th class="col-more" aria-label="Actions"></th>
          </tr>
        </thead>
        <tbody>
          {#if loading}
            {#each Array(12) as _, i (i)}
              <tr class="skel-row" aria-hidden="true">
                <td class="col-num"><span class="skel skel-num"></span></td>
                <td class="col-title">
                  <div class="title-cell">
                    <span class="skel skel-art"></span>
                    <div class="title-text">
                      <span class="skel skel-line"></span>
                      <span class="skel skel-line short"></span>
                    </div>
                  </div>
                </td>
                <td class="col-album"><span class="skel skel-line mid"></span></td>
                <td class="col-dur"><span class="skel skel-dur"></span></td>
                <td class="col-more"></td>
              </tr>
            {/each}
          {:else}
            {#each rows as row, i (row.track.uri + i)}
              {@const t = row.track}
              {@const isCurrent = t.uri === currentUri}
              <tr
                class="row"
                class:current={isCurrent}
                class:menu-open={menu?.index === row.index}
                tabindex="0"
                draggable="true"
                ondragstart={(e) => handleDragStart(e, t)}
                ondblclick={() => onplay(row.index)}
                onkeydown={(e) => handleRowKeyDown(e, row)}
                oncontextmenu={(e) => handleContextMenu(e, row)}
              >
                <td class="col-num">
                  {#if isCurrent && isPlaying}
                    <svg class="eq" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" aria-label="Playing">
                      <line class="eq-b1" x1="6" y1="19" x2="6" y2="7" />
                      <line class="eq-b2" x1="12" y1="19" x2="12" y2="4" />
                      <line class="eq-b3" x1="18" y1="19" x2="18" y2="10" />
                    </svg>
                  {:else}
                    <span class="num" class:accent={isCurrent}>{row.index + 1}</span>
                  {/if}
                </td>
                <td class="col-title">
                  <div class="title-cell">
                    {#if t.image}
                      <img class="cover" src={t.image} alt="" width="40" height="40" loading="lazy" decoding="async" draggable="false" />
                    {:else}
                      <div class="cover placeholder" aria-hidden="true">
                        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                          <path d="M9 18V6l10-2v12" />
                          <circle cx="6" cy="18" r="3" />
                          <circle cx="16" cy="16" r="3" />
                        </svg>
                      </div>
                    {/if}
                    <div class="title-text">
                      <span class="track-name">{t.name}</span>
                      <span class="track-artists">{t.artists}</span>
                    </div>
                  </div>
                </td>
                <td class="col-album"><span class="album-name">{t.album}</span></td>
                <td class="col-dur">{mmss(t.duration_ms)}</td>
                <td class="col-more">
                  <button
                    type="button"
                    class="more-btn"
                    aria-label="Track options"
                    aria-haspopup="menu"
                    aria-expanded={menu?.index === row.index}
                    onpointerdown={(e) => e.stopPropagation()}
                    onclick={(e) => handleMoreClick(e, row)}
                  >
                    <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" stroke="currentColor" stroke-width="1.75" aria-hidden="true">
                      <circle cx="5" cy="12" r="1" />
                      <circle cx="12" cy="12" r="1" />
                      <circle cx="19" cy="12" r="1" />
                    </svg>
                  </button>
                </td>
              </tr>
            {/each}
          {/if}
        </tbody>
      </table>
    {/if}
  </div>

  {#if menu}
    {@const m = menu}
    <div
      class="menu"
      role="menu"
      bind:this={menuEl}
      style:left="{m.x}px"
      style:top="{m.y}px"
    >
      <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onplay(m.index))}>
        Play
      </button>
      <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onqueue(m.track))}>
        Add to queue
      </button>
      <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onlike(m.track))}>
        Like / Unlike
      </button>
      <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onaddtoplaylist(m.track))}>
        Add to playlist…
      </button>
      {#if m.track.album_uri}
        <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onopenalbum(m.track))}>
          Go to album
        </button>
      {/if}
      <button type="button" role="menuitem" class="menu-item" onclick={() => runMenuAction(() => onopenartist(m.track))}>
        Go to artist
      </button>
      {#if onremove}
        <div class="menu-sep" role="separator"></div>
        <button type="button" role="menuitem" class="menu-item danger" onclick={() => runMenuAction(() => onremove?.(m.track))}>
          Remove from this playlist
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .tracklist {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg);
    color: var(--text);
  }

  .header {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 20px 24px 16px;
    border-bottom: 1px solid var(--border);
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 16px;
    min-width: 0;
  }

  .play-btn {
    flex-shrink: 0;
    width: 42px;
    height: 42px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: transform 120ms ease, filter 120ms ease, opacity 120ms ease;
  }

  .play-btn:hover:not(:disabled) {
    filter: brightness(1.08);
    transform: scale(1.03);
  }

  .play-btn:active:not(:disabled) {
    transform: scale(0.97);
  }

  .play-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .title-group {
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--text-dim);
  }

  .filter-box {
    position: relative;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    width: 220px;
  }

  .filter-icon {
    position: absolute;
    left: 10px;
    color: var(--text-dim);
    pointer-events: none;
  }

  .filter-input {
    width: 100%;
    height: 34px;
    padding: 0 28px 0 32px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    font-size: 13px;
    transition: border-color 120ms ease, background 120ms ease;
  }

  .filter-input::placeholder {
    color: var(--text-dim);
  }

  .filter-input:hover {
    background: var(--surface-2);
  }

  .filter-input:focus {
    outline: none;
    border-color: var(--accent);
    background: var(--surface-2);
  }

  .clear-btn {
    position: absolute;
    right: 6px;
    width: 22px;
    height: 22px;
    border-radius: var(--radius-sm);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    transition: color 120ms ease, background 120ms ease;
  }

  .clear-btn:hover {
    color: var(--text);
    background: var(--border);
  }

  .table-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 16px 16px;
  }

  .empty {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    font-size: 14px;
  }

  .table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }

  thead th {
    position: sticky;
    top: 0;
    z-index: 2;
    background: var(--bg);
    padding: 10px 8px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-dim);
    text-align: left;
    border-bottom: 1px solid var(--border);
  }

  .col-num {
    width: 44px;
    text-align: center;
  }

  thead th.col-num {
    text-align: center;
  }

  .col-title {
    width: 46%;
  }

  .col-album {
    width: 32%;
  }

  .col-dur {
    width: 76px;
    text-align: right;
    font-variant-numeric: tabular-nums;
    color: var(--text-dim);
    font-size: 13px;
  }

  thead th.col-dur {
    text-align: right;
    font-size: 11px;
  }

  .col-more {
    width: 44px;
    text-align: right;
  }

  .row td,
  .skel-row td {
    padding: 7px 8px;
    vertical-align: middle;
  }

  .row {
    border-radius: var(--radius-sm);
    transition: background 120ms ease;
    cursor: default;
  }

  .row:hover,
  .row.menu-open {
    background: var(--surface);
  }

  .row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
    background: var(--surface);
  }

  .num {
    color: var(--text-dim);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .num.accent {
    color: var(--accent);
    font-weight: 600;
  }

  .eq {
    color: var(--accent);
    display: inline-block;
    vertical-align: middle;
  }

  .eq line {
    transform-origin: center 19px;
    animation: eq-bounce 750ms ease-in-out infinite alternate;
  }

  .eq-b2 {
    animation-delay: -260ms;
    animation-duration: 620ms;
  }

  .eq-b3 {
    animation-delay: -480ms;
    animation-duration: 840ms;
  }

  @keyframes eq-bounce {
    0% { transform: scaleY(0.35); }
    100% { transform: scaleY(1); }
  }

  .title-cell {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .cover {
    flex-shrink: 0;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-sm);
    object-fit: cover;
    background: var(--surface-2);
  }

  .cover.placeholder {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
  }

  .title-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .track-name {
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .row.current .track-name {
    color: var(--accent);
  }

  .track-artists {
    font-size: 12px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .album-name {
    display: block;
    color: var(--text-dim);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .more-btn {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-sm);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
    opacity: 0;
    transition: opacity 120ms ease, background 120ms ease, color 120ms ease;
  }

  .row:hover .more-btn,
  .row:focus-within .more-btn,
  .row.menu-open .more-btn {
    opacity: 1;
  }

  .more-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  /* Skeleton loading */
  .skel {
    display: inline-block;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--surface) 25%, var(--surface-2) 50%, var(--surface) 75%);
    background-size: 200% 100%;
    animation: shimmer 1.3s ease-in-out infinite;
  }

  .skel-num { width: 16px; height: 12px; }
  .skel-art { width: 40px; height: 40px; border-radius: var(--radius-sm); flex-shrink: 0; }
  .skel-line { width: 160px; height: 13px; max-width: 100%; }
  .skel-line.short { width: 100px; height: 11px; margin-top: 6px; }
  .skel-line.mid { width: 120px; height: 12px; }
  .skel-dur { width: 34px; height: 12px; }

  @keyframes shimmer {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }

  /* Context menu */
  .menu {
    position: absolute;
    z-index: 20;
    min-width: 208px;
    padding: 6px;
    border-radius: var(--radius);
    background: var(--surface-2);
    border: 1px solid var(--border);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .menu-item {
    width: 100%;
    text-align: left;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    font-size: 13px;
    color: var(--text);
    transition: background 120ms ease, color 120ms ease;
  }

  .menu-item:hover {
    background: var(--surface);
  }

  .menu-item.danger {
    color: var(--danger);
  }

  .menu-item.danger:hover {
    background: rgba(248, 113, 113, 0.12);
  }

  .menu-sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--border);
  }
</style>
