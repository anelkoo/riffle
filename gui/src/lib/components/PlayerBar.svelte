<script lang="ts">
  import { mmss, type NowPlaying } from "$lib/api";

  interface Props {
    now: NowPlaying | null;
    oncontrol: (action: string, value?: number) => void;
    onqueue: () => void;
    ondevices: () => void;
  }

  let { now, oncontrol, onqueue, ondevices }: Props = $props();

  let draggingProgress = $state<number | null>(null);
  let draggingVolume = $state<number | null>(null);
  let lastVolume = $state(50);

  const disabled = $derived(now === null);
  const track = $derived(now?.track ?? null);
  const duration = $derived(track?.duration_ms ?? 0);
  const progress = $derived(
    draggingProgress ?? Math.min(now?.progress_ms ?? 0, duration || 0)
  );
  const progressPct = $derived(
    duration > 0 ? Math.min(100, Math.max(0, (progress / duration) * 100)) : 0
  );

  const volume = $derived(draggingVolume ?? now?.volume ?? 50);

  $effect(() => {
    if (!now) {
      draggingProgress = null;
      draggingVolume = null;
    } else if (now.volume !== null && now.volume > 0) {
      lastVolume = now.volume;
    }
  });

  function handleSeekInput(e: Event & { currentTarget: HTMLInputElement }) {
    draggingProgress = Number(e.currentTarget.value);
  }

  function handleSeekChange(e: Event & { currentTarget: HTMLInputElement }) {
    const val = Number(e.currentTarget.value);
    draggingProgress = null;
    oncontrol("seek", val);
  }

  function handleVolumeInput(e: Event & { currentTarget: HTMLInputElement }) {
    draggingVolume = Number(e.currentTarget.value);
  }

  function handleVolumeChange(e: Event & { currentTarget: HTMLInputElement }) {
    const val = Number(e.currentTarget.value);
    if (val > 0) lastVolume = val;
    draggingVolume = null;
    oncontrol("volume", val);
  }

  function toggleMute() {
    if (!now) return;
    if (volume > 0) {
      lastVolume = volume;
      oncontrol("volume", 0);
    } else {
      oncontrol("volume", lastVolume > 0 ? lastVolume : 50);
    }
  }
</script>

<footer class="player-bar">
  <div class="left">
    {#if track}
      {#if track.image}
        <img class="cover" src={track.image} alt={`${track.album} cover`} />
      {:else}
        <div class="cover placeholder" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 18V5l12-2v13" />
            <circle cx="6" cy="18" r="3" />
            <circle cx="18" cy="16" r="3" />
          </svg>
        </div>
      {/if}
      <div class="meta">
        <div class="title" title={track.name}>{track.name}</div>
        <div class="artists" title={track.artists}>{track.artists}</div>
      </div>
    {:else}
      <span class="empty">Nothing playing — double-click a song</span>
    {/if}
  </div>

  <div class="center" class:disabled>
    <div class="transport">
      <button
        type="button"
        class="icon-btn"
        class:active={now?.shuffle ?? false}
        {disabled}
        aria-label="Shuffle"
        aria-pressed={now?.shuffle ?? false}
        onclick={() => now && oncontrol("shuffle", now.shuffle ? 0 : 1)}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M16 3h5v5" />
          <path d="M4 20 21 3" />
          <path d="M21 16v5h-5" />
          <path d="M15 15 21 21" />
          <path d="M4 4l5 5" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-btn"
        {disabled}
        aria-label="Previous track"
        onclick={() => oncontrol("previous")}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polygon points="19 20 9 12 19 4 19 20" />
          <line x1="5" y1="19" x2="5" y2="5" />
        </svg>
      </button>

      <button
        type="button"
        class="play-btn"
        {disabled}
        aria-label={now?.is_playing ? "Pause" : "Play"}
        onclick={() => now && oncontrol(now.is_playing ? "pause" : "resume")}
      >
        {#if now?.is_playing}
          <svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="6" y="5" width="4" height="14" rx="1" />
            <rect x="14" y="5" width="4" height="14" rx="1" />
          </svg>
        {:else}
          <svg class="play-icon" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polygon points="6 4 20 12 6 20 6 4" />
          </svg>
        {/if}
      </button>

      <button
        type="button"
        class="icon-btn"
        {disabled}
        aria-label="Next track"
        onclick={() => oncontrol("next")}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polygon points="5 4 15 12 5 20 5 4" />
          <line x1="19" y1="5" x2="19" y2="19" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-btn repeat-btn"
        class:active={Boolean(now && now.repeat !== "off")}
        {disabled}
        aria-label={now?.repeat === "track" ? "Repeat one" : now?.repeat === "context" ? "Repeat all" : "Repeat off"}
        onclick={() =>
          now &&
          oncontrol(
            "repeat",
            now.repeat === "context" ? 1 : now.repeat === "track" ? 2 : 0
          )}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="m17 2 4 4-4 4" />
          <path d="M3 11v-1a4 4 0 0 1 4-4h14" />
          <path d="m7 22-4-4 4-4" />
          <path d="M21 13v1a4 4 0 0 1-4 4H3" />
        </svg>
        {#if now?.repeat === "track"}
          <span class="badge" aria-hidden="true">1</span>
        {/if}
      </button>
    </div>

    <div class="progress-row">
      <span class="time">{mmss(progress)}</span>
      <input
        type="range"
        class="range"
        min={0}
        max={duration || 1}
        value={progress}
        {disabled}
        style:--pct="{progressPct}%"
        aria-label="Seek"
        oninput={handleSeekInput}
        onchange={handleSeekChange}
      />
      <span class="time">{mmss(duration)}</span>
    </div>
  </div>

  <div class="right" class:disabled>
    <button
      type="button"
      class="icon-btn"
      {disabled}
      aria-label="Up next queue"
      title="Up next"
      onclick={onqueue}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <line x1="8" y1="6" x2="21" y2="6" />
        <line x1="8" y1="12" x2="21" y2="12" />
        <line x1="8" y1="18" x2="21" y2="18" />
        <line x1="3" y1="6" x2="3.01" y2="6" />
        <line x1="3" y1="12" x2="3.01" y2="12" />
        <line x1="3" y1="18" x2="3.01" y2="18" />
      </svg>
    </button>

    <button
      type="button"
      class="icon-btn device-btn"
      {disabled}
      aria-label={now?.device ? `Device: ${now.device}` : "Choose device"}
      title={now?.device || "Choose device"}
      onclick={ondevices}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="4" y="2" width="16" height="20" rx="2" />
        <circle cx="12" cy="14" r="4" />
        <line x1="12" y1="6" x2="12.01" y2="6" />
      </svg>
      {#if now?.device}
        <span class="device-name">{now.device}</span>
      {/if}
    </button>

    <div class="volume-wrap">
      <button
        type="button"
        class="icon-btn"
        {disabled}
        aria-label={volume === 0 ? "Unmute" : "Mute"}
        onclick={toggleMute}
      >
        {#if volume === 0}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <line x1="22" y1="9" x2="16" y2="15" />
            <line x1="16" y1="9" x2="22" y2="15" />
          </svg>
        {:else if volume < 50}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
            <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
          </svg>
        {/if}
      </button>

      <input
        type="range"
        class="range volume-range"
        min={0}
        max={100}
        value={volume}
        {disabled}
        style:--pct="{volume}%"
        aria-label="Volume"
        oninput={handleVolumeInput}
        onchange={handleVolumeChange}
      />
    </div>
  </div>
</footer>

<style>
  .player-bar {
    display: grid;
    grid-template-columns: 30% 40% 30%;
    align-items: center;
    height: 88px;
    width: 100%;
    padding: 0 18px;
    background: var(--surface);
    border-top: 1px solid var(--border);
    user-select: none;
  }

  .left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding-right: 12px;
  }

  .cover {
    width: 56px;
    height: 56px;
    border-radius: var(--radius-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }

  .placeholder {
    display: grid;
    place-items: center;
    color: var(--text-dim);
  }

  .placeholder svg {
    width: 22px;
    height: 22px;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artists,
  .empty {
    font-size: 12.5px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    transition: opacity 120ms ease;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .icon-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 6px;
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    transition: color 120ms ease, background-color 120ms ease, transform 120ms ease;
  }

  .icon-btn svg {
    width: 18px;
    height: 18px;
    flex-shrink: 0;
  }

  .icon-btn:hover {
    color: var(--text);
    background: var(--surface-2);
  }

  .icon-btn:active {
    transform: scale(0.94);
  }

  .icon-btn.active {
    color: var(--accent);
  }

  .play-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border-radius: 999px;
    background: var(--text);
    color: var(--bg);
    transition: transform 120ms ease, opacity 120ms ease;
  }

  .play-btn svg {
    width: 17px;
    height: 17px;
  }

  .play-btn .play-icon {
    transform: translateX(1px);
  }

  .play-btn:hover {
    transform: scale(1.06);
  }

  .play-btn:active {
    transform: scale(0.96);
  }

  .repeat-btn .badge {
    position: absolute;
    top: 2px;
    right: 2px;
    min-width: 12px;
    height: 12px;
    padding: 0 2px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 9px;
    font-weight: 700;
    line-height: 12px;
    text-align: center;
  }

  .progress-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    max-width: 480px;
  }

  .time {
    min-width: 36px;
    font-size: 11px;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    min-width: 0;
    padding-left: 12px;
    transition: opacity 120ms ease;
  }

  .device-btn {
    min-width: 0;
    max-width: 130px;
  }

  .device-name {
    font-size: 12px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .volume-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .range {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 4px;
    border-radius: 999px;
    background: linear-gradient(
      to right,
      var(--accent) var(--pct, 0%),
      var(--border) var(--pct, 0%)
    );
    cursor: pointer;
    transition: filter 120ms ease;
  }

  .volume-range {
    width: 88px;
  }

  .range::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 12px;
    height: 12px;
    border-radius: 999px;
    background: var(--text);
    border: 0;
    opacity: 0;
    transform: scale(0.75);
    transition: opacity 120ms ease, transform 120ms ease;
  }

  .range:hover::-webkit-slider-thumb,
  .range:focus-visible::-webkit-slider-thumb {
    opacity: 1;
    transform: scale(1);
  }

  .range::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border-radius: 999px;
    background: var(--text);
    border: 0;
    opacity: 0;
    transform: scale(0.75);
    transition: opacity 120ms ease, transform 120ms ease;
  }

  .range:hover::-moz-range-thumb,
  .range:focus-visible::-moz-range-thumb {
    opacity: 1;
    transform: scale(1);
  }

  .disabled {
    opacity: 0.4;
    pointer-events: none;
  }
</style>
