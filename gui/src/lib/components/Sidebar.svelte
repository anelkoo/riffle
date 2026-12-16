<script lang="ts">
  import type { ListRef, Playlist } from "$lib/api";

  type Props = {
    user: string;
    playlists: Playlist[];
    selected: ListRef | null;
    onselect: (l: ListRef) => void;
    onsearch: (text: string) => void;
    onnewplaylist: () => void;
    ondropsong?: (playlistId: string, uri: string) => void;
  };

  let { user, playlists, selected, onselect, onsearch, onnewplaylist, ondropsong }: Props = $props();
  let query = $state("");
  let dragOverId = $state<string | null>(null);

  const DRAG_TYPE = "application/x-riffle-uri";

  const libraryItems: { ref: ListRef; icon: "liked" | "recent" | "top" }[] = [
    { ref: { kind: "liked", label: "Liked Songs" }, icon: "liked" },
    { ref: { kind: "recent", label: "Recently Played" }, icon: "recent" },
    { ref: { kind: "top", label: "Top Tracks" }, icon: "top" },
  ];

  const isSelected = (kind: ListRef["kind"], arg?: string) =>
    selected?.kind === kind && (selected?.arg ?? undefined) === (arg ?? undefined);

  const initial = $derived(user.trim().charAt(0).toUpperCase() || "?");

  function handleSearchKeydown(e: KeyboardEvent) {
    if (e.key !== "Enter") return;
    const text = query.trim();
    if (text) onsearch(text);
  }

  function hasSongUri(dt: DataTransfer | null): boolean {
    return dt?.types.includes(DRAG_TYPE) ?? false;
  }

  function handleDragOver(e: DragEvent, playlistId: string) {
    if (!hasSongUri(e.dataTransfer)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    dragOverId = playlistId;
  }

  function handleDragLeave(e: DragEvent, playlistId: string) {
    // Ignore dragleave events fired when moving into child elements inside the row.
    const next = e.relatedTarget as Node | null;
    if (next && (e.currentTarget as HTMLElement).contains(next)) return;
    if (dragOverId === playlistId) dragOverId = null;
  }

  function handleDrop(e: DragEvent, playlistId: string) {
    dragOverId = null;
    if (!hasSongUri(e.dataTransfer)) return;
    e.preventDefault();
    const uri = e.dataTransfer?.getData(DRAG_TYPE);
    if (uri) ondropsong?.(playlistId, uri);
  }
</script>

<aside class="sidebar" aria-label="Sidebar navigation">
  <div class="top">
    <div class="brand">
      <span class="dot" aria-hidden="true"></span>
      <span class="brand-name">Riffle</span>
    </div>

    <div class="search-box">
      <svg class="icon search-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="m20 20-3.5-3.5" />
      </svg>
      <input
        type="text"
        bind:value={query}
        onkeydown={handleSearchKeydown}
        placeholder="Search songs"
        aria-label="Search songs"
      />
    </div>

    <section class="section" aria-label="Library">
      <h2 class="heading">Library</h2>
      <div class="nav-list">
        {#each libraryItems as item (item.ref.kind)}
          {@const active = isSelected(item.ref.kind)}
          <button
            type="button"
            class="row"
            class:active
            aria-current={active ? "page" : undefined}
            onclick={() => onselect(item.ref)}
          >
            <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              {#if item.icon === "liked"}
                <path d="M12 20.5s-7.5-4.6-7.5-10a4.3 4.3 0 0 1 7.5-2.8A4.3 4.3 0 0 1 19.5 10.5c0 5.4-7.5 10-7.5 10Z" />
              {:else if item.icon === "recent"}
                <circle cx="12" cy="12" r="8.5" />
                <path d="M12 7.5v4.5l3 1.8" />
              {:else}
                <path d="M4 17l6-6 4 4 6-7" />
                <path d="M15 8h5v5" />
              {/if}
            </svg>
            <span class="label">{item.ref.label}</span>
          </button>
        {/each}
      </div>
    </section>
  </div>

  <section class="playlists-section" aria-label="Playlists">
    <div class="playlists-header">
      <h2 class="heading">Playlists</h2>
      <button type="button" class="icon-btn" onclick={onnewplaylist} aria-label="New playlist" title="New playlist">
        <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </button>
    </div>

    <div class="playlists-scroll">
      {#each playlists as p (p.id)}
        {@const active = isSelected("playlist", p.id)}
        <button
          type="button"
          class="row playlist-row"
          class:active
          class:drag-over={dragOverId === p.id}
          aria-current={active ? "page" : undefined}
          onclick={() => onselect({ kind: "playlist", arg: p.id, label: p.name })}
          ondragover={(e) => handleDragOver(e, p.id)}
          ondragleave={(e) => handleDragLeave(e, p.id)}
          ondrop={(e) => handleDrop(e, p.id)}
        >
          {#if p.image}
            <img class="cover" src={p.image} alt="" />
          {:else}
            <div class="cover placeholder" aria-hidden="true">
              <svg class="note-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
                <path d="M9 18V6l10-2v12" />
                <circle cx="6.5" cy="18" r="2.5" />
                <circle cx="16.5" cy="16" r="2.5" />
              </svg>
            </div>
          {/if}
          <span class="playlist-meta">
            <span class="label">{p.name}</span>
            <span class="count">{p.total} {p.total === 1 ? "song" : "songs"}</span>
          </span>
        </button>
      {/each}
    </div>
  </section>

  <footer class="user-footer">
    <div class="avatar" aria-hidden="true">{initial}</div>
    <span class="user-name">{user}</span>
  </footer>
</aside>

<style>
  .sidebar {
    width: 260px;
    flex-shrink: 0;
    height: 100%;
    background: var(--surface);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    user-select: none;
  }

  .top {
    flex-shrink: 0;
    padding: 16px 12px 8px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 2px 6px;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }

  .brand-name {
    font-size: 16px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--text);
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
  }

  .search-icon {
    position: absolute;
    left: 10px;
    color: var(--text-dim);
    pointer-events: none;
  }

  .search-box input {
    width: 100%;
    height: 34px;
    padding: 0 10px 0 32px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text);
    font-size: 13px;
    transition: border-color 120ms ease, background-color 120ms ease;
  }

  .search-box input::placeholder {
    color: var(--text-dim);
  }

  .search-box input:hover {
    border-color: var(--text-dim);
  }

  .search-box input:focus {
    outline: none;
    border-color: var(--accent);
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .heading {
    margin: 0;
    padding: 0 8px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-dim);
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .icon {
    width: 17px;
    height: 17px;
    flex-shrink: 0;
  }

  .row {
    position: relative;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    text-align: left;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .row:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .row.active {
    background: var(--surface-2);
    color: var(--accent);
  }

  .row.active::before {
    content: "";
    position: absolute;
    left: 0;
    top: 6px;
    bottom: 6px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--accent);
  }

  .row:focus-visible {
    outline-offset: -2px;
  }

  .label {
    font-size: 13.5px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .playlists-section {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding-top: 8px;
  }

  .playlists-header {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px 6px;
  }

  .icon-btn {
    width: 26px;
    height: 26px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    transition: background-color 120ms ease, color 120ms ease;
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .playlists-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 2px 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .playlist-row {
    padding: 6px 8px;
  }

  .playlist-row.drag-over {
    background: color-mix(in srgb, var(--accent) 14%, var(--surface-2));
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }

  .cover {
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm);
    object-fit: cover;
    flex-shrink: 0;
  }

  .placeholder {
    background: var(--surface-2);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-dim);
  }

  .note-icon {
    width: 15px;
    height: 15px;
  }

  .playlist-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .playlist-row .label {
    color: var(--text);
  }

  .playlist-row.active .label {
    color: var(--accent);
  }

  .count {
    font-size: 11.5px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .user-footer {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-top: 1px solid var(--border);
  }

  .avatar {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 12px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .user-name {
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
