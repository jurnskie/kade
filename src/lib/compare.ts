import type { Entry } from "./api";

/** Folders only say where they exist; files also say which copy is newer. */
export type FileStatus = "only-local" | "only-remote" | "local-newer" | "remote-newer" | "same" | "differs";
export type DirStatus = "both" | "only-local" | "only-remote";

export type Move = "upload" | "download";

interface Base {
  name: string;
  local: Entry | null;
  remote: Entry | null;
  /** The transfer that would bring the other side up to date; null when nothing is suggested. */
  move: Move | null;
}
export type Row = (Base & { kind: "file"; status: FileStatus }) | (Base & { kind: "dir"; status: DirStatus });

export type Status = Row["status"];

export interface CompareOptions {
  /** Modification times closer than this many seconds count as equal (FTP has coarse clocks). */
  toleranceSec: number;
  showHidden: boolean;
}

/** Seconds of mtime difference that still count as the same time, per protocol. */
export function toleranceFor(protocol: string): number {
  return protocol === "ftp" || protocol === "ftps" ? 60 : 2;
}

function fileStatus(local: Entry | null, remote: Entry | null, tol: number): FileStatus {
  if (!local) return "only-remote";
  if (!remote) return "only-local";
  const sameSize = local.size === remote.size;
  if (local.modified == null || remote.modified == null) return sameSize ? "same" : "differs";
  const diff = local.modified - remote.modified;
  if (Math.abs(diff) <= tol) return sameSize ? "same" : "differs";
  return diff > 0 ? "local-newer" : "remote-newer";
}

function moveFor(status: Status): Move | null {
  if (status === "only-local" || status === "local-newer") return "upload";
  if (status === "only-remote" || status === "remote-newer") return "download";
  return null;
}

/**
 * Join two folder listings by name, one level deep. A name that is a folder on one
 * side and a file on the other gives two rows, each present on one side only.
 * Folders sort first, then by name.
 */
export function compare(local: Entry[], remote: Entry[], opts: CompareOptions): Row[] {
  const keep = (e: Entry) => opts.showHidden || !e.name.startsWith(".");
  const key = (e: Entry) => `${e.is_dir ? "d" : "f"}:${e.name}`;
  const pairs = new Map<string, { local: Entry | null; remote: Entry | null }>();
  for (const e of local.filter(keep)) pairs.set(key(e), { local: e, remote: null });
  for (const e of remote.filter(keep)) {
    const pair = pairs.get(key(e));
    if (pair) pair.remote = e;
    else pairs.set(key(e), { local: null, remote: e });
  }
  const rows: Row[] = [];
  for (const { local: l, remote: r } of pairs.values()) {
    const name = (l ?? r)!.name;
    if ((l ?? r)!.is_dir) {
      const status: DirStatus = l && r ? "both" : l ? "only-local" : "only-remote";
      rows.push({ kind: "dir", name, status, local: l, remote: r, move: moveFor(status) });
    } else {
      const status = fileStatus(l, r, opts.toleranceSec);
      rows.push({ kind: "file", name, status, local: l, remote: r, move: moveFor(status) });
    }
  }
  return rows.sort((a, b) => Number(b.kind === "dir") - Number(a.kind === "dir") || a.name.localeCompare(b.name));
}

export type Filter = "all" | "differences" | "only-local" | "only-remote" | "same";

const isDifference = (s: Status) => s === "local-newer" || s === "remote-newer" || s === "differs";
const isSame = (s: Status) => s === "same" || s === "both";

export function matches(row: Row, filter: Filter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "differences":
      return isDifference(row.status);
    case "only-local":
      return row.status === "only-local";
    case "only-remote":
      return row.status === "only-remote";
    case "same":
      return isSame(row.status);
  }
}

export const FILTERS: Filter[] = ["all", "differences", "only-local", "only-remote", "same"];

export function counts(rows: Row[]): Record<Filter, number> {
  return Object.fromEntries(FILTERS.map((f) => [f, rows.filter((r) => matches(r, f)).length])) as Record<Filter, number>;
}

/** Local paths to upload and server paths to download, for the hero action. */
export function pending(rows: Row[]): { upload: string[]; download: string[] } {
  return {
    upload: rows.filter((r) => r.move === "upload").map((r) => r.local!.path),
    download: rows.filter((r) => r.move === "download").map((r) => r.remote!.path),
  };
}
