import { SvelteSet } from "svelte/reactivity";
import { api, errorMessage, type AppError, type ConflictPolicy, type Direction, type ServerProfile, type Side } from "./api";
import { edits } from "./edits.svelte";
import { store } from "./store.svelte";
import { t } from "./i18n.svelte";
import { showError, toasts } from "./toasts.svelte";

export interface Tab {
  sessionId: string;
  server: ServerProfile;
  authLabel: string;
  remotePath: string;
  localPath: string;
  hasFiles: boolean;
  hasTerminal: boolean;
  view: "files" | "terminal" | "tunnels" | "status";
  /** The profile was deleted elsewhere (sync) while this tab stayed open. */
  serverGone: boolean;
  /** Mount the terminal lazily, then keep it alive across view/tab switches. */
  terminalStarted: boolean;
  localRefresh: number;
  remoteRefresh: number;
  /** Files shows the two panes (browse) or one joined list (compare); per tab, not remembered. */
  filesMode: "browse" | "compare";
  /** What Compare would transfer, kept here for the hero action; written by the compare list. */
  comparePending: { upload: string[]; download: string[] };
  /** What is selected in each pane (reported by FilePane), and the pane that changed last. */
  selection: { local: string[]; remote: string[]; last: Side };
  /** A remembered folder being tried for the first time, with the folder to use if it fails. */
  restoring: { local?: { tried: string; fallback: string }; remote?: { tried: string; fallback: string } };
}

/** A connection that needs the user first: an unknown host key, or a password. */
export type ConnectPrompt =
  | { kind: "hostkey"; server: ServerProfile; fingerprint: string; algorithm: string; password?: string }
  | { kind: "password"; server: ServerProfile; acceptFingerprint?: string };

/** Files that already exist where a transfer is going, waiting for the user's choice. */
export interface ConflictAsk {
  names: string[];
  dest: string;
  resolve: (p: ConflictPolicy | null) => void;
}

/** The open connections, one tab each. */
class Tabs {
  list = $state<Tab[]>([]);
  activeId = $state<string | null>(null);
  /** Server ids of the connections being set up. */
  connecting = new SvelteSet<string>();
  /** This computer's home folder; local panes start there unless the profile links another folder. */
  localHome = $state("");
  /** Set when a connection finishing (not the user) changed the active tab. */
  private connectActivated = false;
  prompt = $state<ConnectPrompt | null>(null);
  conflict = $state<ConflictAsk | null>(null);

  active = $derived(this.list.find((t) => t.sessionId === this.activeId) ?? null);
  connectedIds = $derived(new Set(this.list.map((t) => t.server.id)));

  find(sessionId: string | null | undefined) {
    return this.list.find((t) => t.sessionId === sessionId);
  }

  /** True once per activation caused by a finished connection. */
  takeConnectActivation() {
    const was = this.connectActivated;
    this.connectActivated = false;
    return was;
  }

  sessionFor = (serverId: string | null): string | null => {
    return this.list.find((t) => t.server.id === serverId)?.sessionId ?? null;
  };

  refreshAll() {
    for (const t of this.list) {
      t.localRefresh++;
      t.remoteRefresh++;
    }
  }

  setView(tab: Tab, view: Tab["view"]) {
    if (view === "files" && !tab.hasFiles) return;
    if (view !== "files" && !tab.hasTerminal) return;
    if (view === "terminal") tab.terminalStarted = true;
    tab.view = view;
  }

  /** Remembered paths not yet written: server id → sides that changed. */
  private pendingFolders = new Map<string, { local?: string; remote?: string }>();
  /** What the store last saw per tab, so only real changes are written. */
  private seenFolders = new Map<string, { local: string; remote: string }>();
  private folderTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    // One watcher for every tab: paths changing schedule a single debounced write.
    $effect.root(() => {
      $effect(() => {
        for (const tab of this.list) this.noteFolders(tab, tab.localPath, tab.remotePath);
      });
    });
  }

  private noteFolders(tab: Tab, local: string, remote: string) {
    const id = tab.server.id;
    const seen = this.seenFolders.get(tab.sessionId);
    this.seenFolders.set(tab.sessionId, { local, remote });
    if (!seen) return;
    const change: { local?: string; remote?: string } = this.pendingFolders.get(id) ?? {};
    if (seen.local !== local) {
      change.local = local;
      if (tab.restoring.local && tab.restoring.local.tried !== local) delete tab.restoring.local;
    }
    if (seen.remote !== remote) {
      change.remote = remote;
      if (tab.restoring.remote && tab.restoring.remote.tried !== remote) delete tab.restoring.remote;
    }
    if (change.local === undefined && change.remote === undefined) return;
    this.pendingFolders.set(id, change);
    clearTimeout(this.folderTimer);
    this.folderTimer = setTimeout(() => this.flushFolders(), 600);
  }

  private flushFolders() {
    const pending = [...this.pendingFolders];
    this.pendingFolders.clear();
    for (const [id, c] of pending) api.rememberFolders(id, c.local ?? null, c.remote ?? null).catch(() => {});
  }

  /**
   * A pane's listing failed. When that was a remembered folder on its first try,
   * go to the linked folder / home instead; the new path is remembered in its place.
   */
  listingFailed(tab: Tab, side: Side, path: string) {
    const r = tab.restoring[side];
    if (!r || r.tried !== path) return;
    delete tab.restoring[side];
    if (side === "local") tab.localPath = r.fallback;
    else tab.remotePath = r.fallback;
  }

  /** `~` in a linked folder stands for this computer's home. */
  expandHome(p: string | null): string {
    if (!p) return this.localHome;
    return p.startsWith("~") ? this.localHome + p.slice(1) : p;
  }

  /** The inverse: a path under home written with `~`, as the connection form shows it. */
  collapseHome(p: string): string {
    const h = this.localHome;
    if (h && p === h) return "~";
    return h && p.startsWith(h + "/") ? "~" + p.slice(h.length) : p;
  }

  /** Point the connection's linked folder at the tab's current local folder. */
  linkLocalFolder = async (tab: Tab) => {
    const folder = tab.localPath;
    const saved = await this.saveServer({ ...tab.server, local_path: this.collapseHome(folder) });
    toasts.showNotice(t("Linked {folder} to {name}", { folder: this.collapseHome(folder), name: saved.name }));
  };

  async connect(server: ServerProfile, password?: string, acceptFingerprint?: string) {
    this.connecting.add(server.id);
    try {
      const c = await api.connect(server.id, password, acceptFingerprint);
      // Last visited folder first, then the linked/start folder, then home; a
      // folder that no longer lists falls back (see listingFailed).
      const last = await api.lastFolders(server.id).catch(() => ({ local: null, remote: null }));
      const localStart = this.expandHome(server.local_path);
      const remoteStart = c.home;
      const restoring: Tab["restoring"] = {};
      if (last.local && last.local !== localStart) restoring.local = { tried: last.local, fallback: localStart };
      if (last.remote && last.remote !== remoteStart) restoring.remote = { tried: last.remote, fallback: remoteStart };
      this.list.push({
        sessionId: c.session_id,
        server,
        authLabel: c.auth_label,
        remotePath: last.remote ?? remoteStart,
        localPath: last.local ?? localStart,
        restoring,
        hasFiles: c.has_files,
        hasTerminal: c.has_terminal,
        view: c.has_terminal && (server.protocol === "ssh" || !c.has_files) ? "terminal" : "files",
        terminalStarted: c.has_terminal && (server.protocol === "ssh" || !c.has_files),
        serverGone: false,
        localRefresh: 0,
        remoteRefresh: 0,
        filesMode: "browse",
        comparePending: { upload: [], download: [] },
        selection: { local: [], remote: [], last: "local" },
      });
      this.connectActivated = true;
      this.activeId = c.session_id;
      // Tunnels marked "start automatically" come up with the connection.
      if (c.has_terminal) {
        for (const tun of server.tunnels ?? []) {
          if (tun.auto_start) api.tunnelStart(c.session_id, tun.id).catch(showError);
        }
      }
    } catch (e) {
      const err = e as AppError;
      if (err?.kind === "host_key_unknown") {
        this.prompt = { kind: "hostkey", server, fingerprint: err.fingerprint, algorithm: err.algorithm, password };
      } else if (err?.kind === "password_required") {
        this.prompt = { kind: "password", server, acceptFingerprint };
      } else {
        showError(t("Couldn't connect to {name}: {error}", { name: server.name, error: errorMessage(e) }), {
          label: t("Retry"),
          // Without the typed password, so it isn't kept in memory; Kade asks for it again.
          run: () => this.connect(server, undefined, acceptFingerprint),
        });
      }
    } finally {
      this.connecting.delete(server.id);
    }
  }

  /** Switch to the server's tab, or connect when there is none. */
  open = (server: ServerProfile) => {
    store.remember(server.id);
    const existing = this.list.find((t) => t.server.id === server.id);
    if (existing) this.activeId = existing.sessionId;
    else if (!this.connecting.has(server.id)) this.connect(server);
  };

  async close(tab: Tab) {
    const i = this.list.indexOf(tab);
    this.list.splice(i, 1);
    this.seenFolders.delete(tab.sessionId);
    if (this.activeId === tab.sessionId) this.activeId = this.list[Math.max(0, i - 1)]?.sessionId ?? null;
    edits.dropSession(tab.sessionId);
    await api.disconnect(tab.sessionId).catch(showError);
  }

  /** Point open tabs at the fresh profiles; a tab whose profile is gone keeps its last one. */
  syncServers(servers: ServerProfile[]) {
    for (const t of this.list) {
      const fresh = servers.find((s) => s.id === t.server.id);
      if (fresh) t.server = fresh;
      t.serverGone = !fresh;
    }
  }

  /** Save a profile and keep open tabs pointing at the result; errors go to the caller. */
  saveServer = async (profile: ServerProfile): Promise<ServerProfile> => {
    const saved = await api.saveServer(profile);
    store.servers = await api.listServers();
    this.syncServers(store.servers);
    return saved;
  };

  /** Upload or download, asking first when that would overwrite something. */
  async send(tab: Tab, direction: Direction, paths: string[], destDir?: string) {
    const dest = destDir || (direction === "upload" ? tab.remotePath : tab.localPath);
    try {
      const names = await api.transferConflicts(tab.sessionId, direction, paths, dest);
      let policy: ConflictPolicy = "overwrite";
      if (names.length) {
        const choice = await new Promise<ConflictPolicy | null>((resolve) => (this.conflict = { names, dest, resolve }));
        this.conflict = null;
        if (!choice) return;
        policy = choice;
      }
      await api.transferStart(tab.sessionId, direction, paths, dest, policy);
    } catch (e) {
      showError(e);
    }
  }
}

export const tabs = new Tabs();
// Sync changes (store-changed) reach open tabs too; set here since tabs imports the store.
store.onServersLoaded = (servers) => tabs.syncServers(servers);
