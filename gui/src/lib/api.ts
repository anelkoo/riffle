// Typed wrappers around the Rust commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type Track = {
  name: string;
  album_uri: string | null;
  image: string | null;
  artists: string;
  album: string;
  uri: string;
  duration_ms: number;
};

export type NowPlaying = {
  track: Track | null;
  is_playing: boolean;
  progress_ms: number;
  device: string;
  volume: number | null;
  shuffle: boolean;
  /** "off" | "context" | "track" */
  repeat: string;
};

export type Playlist = { id: string; name: string; total: number; image: string | null };
export type Device = { id: string; name: string; active: boolean };

/** What the track list shows. `arg`: playlist ID, album URI, artist name or search text. */
export type ListKind = "liked" | "recent" | "top" | "playlist" | "album" | "artist" | "search";
export type ListRef = { kind: ListKind; arg?: string; label: string };

export const api = {
  me: () => invoke<string>("me"),
  playlists: () => invoke<Playlist[]>("playlists"),
  tracks: (l: ListRef) => invoke<Track[]>("tracks", { kind: l.kind, arg: l.arg ?? null, label: l.label }),
  nowPlaying: () => invoke<NowPlaying | null>("now_playing"),
  /** Plays song `index` of `tracks`; playlists and albums keep their order for next/previous. */
  play: (l: ListRef, tracks: Track[], index: number) =>
    invoke<void>("play", {
      kind: l.kind,
      context: l.kind === "playlist" || l.kind === "album" ? l.arg : null,
      uris: tracks.map((t) => t.uri),
      index,
    }),
  /** action: pause | resume | next | previous | volume | seek | shuffle | repeat.
   *  value: volume 0-100, seek ms, shuffle 0/1, repeat = current state 0 off / 1 context / 2 track */
  control: (action: string, value?: number) => invoke<void>("control", { action, value: value ?? null }),
  addToQueue: (uri: string) => invoke<void>("add_to_queue", { uri }),
  queue: () => invoke<Track[]>("queue"),
  /** Returns true if liked afterwards. */
  toggleLike: (uri: string) => invoke<boolean>("toggle_like", { uri }),
  addToPlaylist: (playlist: string, uri: string) => invoke<void>("add_to_playlist", { playlist, uri }),
  removeFromPlaylist: (playlist: string, uri: string) => invoke<void>("remove_from_playlist", { playlist, uri }),
  createPlaylist: (name: string) => invoke<void>("create_playlist", { name }),
  devices: () => invoke<Device[]>("devices"),
  transfer: (id: string) => invoke<void>("transfer", { id }),
};

export const mmss = (ms: number) => {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
