<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { TriangleAlert } from "@lucide/svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { listen } from "@tauri-apps/api/event";
  import { api, type ServerProfile, type Workspace } from "$lib/api";
  import TopBar from "$lib/components/TopBar.svelte";
  import ServerBrowser from "$lib/components/ServerBrowser.svelte";
  import ConnectionHeader from "$lib/components/ConnectionHeader.svelte";
  import FilesHero from "$lib/components/FilesHero.svelte";
  import TabView from "$lib/components/TabView.svelte";
  import ConnectDialog from "$lib/components/ConnectDialog.svelte";
  import SettingsPage from "$lib/components/SettingsPage.svelte";
  import BackupsView from "$lib/components/BackupsView.svelte";
  import ImportDialog from "$lib/components/ImportDialog.svelte";
  import QuickSwitcher from "$lib/components/QuickSwitcher.svelte";
  import WorkspaceDialog from "$lib/components/WorkspaceDialog.svelte";
  import ConflictPrompt from "$lib/components/ConflictPrompt.svelte";
  import ConnectPrompt from "$lib/components/ConnectPrompt.svelte";
  import Prompt from "$lib/components/Prompt.svelte";
  import Toasts from "$lib/components/Toasts.svelte";
  import DragGhost from "$lib/components/DragGhost.svelte";
  import { workspaceIdOf } from "$lib/workspaces";
  import { BACKUPS, SERVERS, type Screen } from "$lib/screen";
  import { i18n, syncBackendLanguage, t, tn } from "$lib/i18n.svelte";
  import { edits } from "$lib/edits.svelte";
  import { transfers } from "$lib/transfers.svelte";
  import { drag, targetAt } from "$lib/drag.svelte";
  import { modalOpen } from "$lib/modals";
  import { store } from "$lib/store.svelte";
  import { tabs } from "$lib/tabs.svelte";
  import { showError, toasts } from "$lib/toasts.svelte";

  let dialog = $state<{ initial: ServerProfile | null; group?: string; key: number } | null>(null);
  let wsDialog = $state<{ initial: Workspace | null; key: number } | null>(null);
  /** The settings page, open on a section (null: the top). */
  let settings = $state<{ section: string | null } | null>(null);
  let importOpen = $state(false);
  let switcherOpen = $state(false);
  /** The connection waiting for the user to confirm its deletion. */
  let deleting = $state<ServerProfile | null>(null);

  /** What the main area shows. The settings page is an overlay on top of it. */
  let screen = $state<Screen>(SERVERS);

  const newConnection = (group?: string) => (dialog = { initial: null, group, key: Date.now() });

  /** The screen the Backups button returns to when pressed again. */
  let beforeBackups: Screen = SERVERS;
  const toggleBackups = () => {
    const overSettings = !!settings;
    settings = null;
    if (screen.kind !== "backups") {
      beforeBackups = screen;
      screen = BACKUPS;
    } else if (!overSettings) {
      const gone = beforeBackups.kind === "tab" && !tabs.find(beforeBackups.sessionId);
      screen = gone ? SERVERS : beforeBackups;
    }
  };

  const showServers = () => {
    settings = null;
    screen = SERVERS;
  };
  const showTab = (sessionId: string) => {
    settings = null;
    tabs.activeId = sessionId;
    screen = { kind: "tab", sessionId };
  };
  /** Open a connection: its tab when it has one, otherwise connect (the tab shows once it is up). */
  const openServer = (s: ServerProfile) => {
    settings = null;
    tabs.open(s);
    const tab = tabs.list.find((t) => t.server.id === s.id);
    if (tab) screen = { kind: "tab", sessionId: tab.sessionId };
  };

  // Follow the tabs: a finished connection or a closed tab changes the active one.
  // A connection that finishes brings its tab up, leaving an open settings page alone.
  // Closing a tab while the server browser is showing keeps the browser.
  $effect(() => {
    const id = tabs.activeId;
    const byConnect = tabs.takeConnectActivation();
    const onTab = untrack(() => screen.kind === "tab");
    if (!id) {
      if (onTab) screen = SERVERS;
    } else if (byConnect || onTab) screen = { kind: "tab", sessionId: id };
  });

  /** The tab on screen, if any. */
  const shownTab = $derived(screen.kind === "tab" ? (tabs.find(screen.sessionId) ?? null) : null);

  // Keep <html lang> in step with the chosen language (screen readers, hyphenation).
  $effect(() => {
    document.documentElement.lang = i18n.lang;
  });

  onMount(() => {
    // Another machine changed kade.json through the sync folder; an AI assistant
    // asked (via MCP) to open a connection; files dropped from the OS file
    // manager onto a server pane get uploaded.
    const unlisten = [
      listen("store-changed", () => store.reload().catch(showError)),
      listen<string>("mcp-open", async ({ payload: id }) => {
        await store.reload().catch(showError);
        const server = store.servers.find((s) => s.id === id);
        if (server) openServer(server);
      }),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type !== "drop") return;
        const dpr = window.devicePixelRatio || 1;
        const target = targetAt(e.payload.position.x / dpr, e.payload.position.y / dpr);
        const tab = tabs.find(target?.sessionId);
        if (target?.side === "remote" && tab) tabs.send(tab, "upload", e.payload.paths, target.dir);
      }),
    ];

    // Quietly look for a newer release once the window is up.
    const updateTimer = setTimeout(async () => {
      const u = await api.updateCheck().catch(() => null);
      if (u?.newer && u.install.kind !== "other") toasts.update = u.latest;
    }, 4000);

    (async () => {
      tabs.localHome = await api.localHome().catch((e) => (showError(e), tabs.localHome));
      syncBackendLanguage();
      await store.reload().catch(showError);
    })();

    return () => {
      clearTimeout(updateTimer);
      clearTimeout(failTimer);
      for (const t of refreshTimers.values()) clearTimeout(t);
      for (const off of unlisten) off.then((f) => f());
    };
  });

  // Drag between the panes of one tab: local → server uploads, server → local downloads.
  drag.onDrop = (from, to) => {
    const tab = tabs.find(to.sessionId);
    if (!tab || from.sessionId !== to.sessionId) return;
    tabs.send(tab, from.side === "local" ? "upload" : "download", from.paths, to.dir);
  };

  // Refresh the destination pane when a transfer ends. Every source path is its own
  // job, so a big drop would reload the listing once per file; wait for a quiet moment.
  const SETTLE_MS = 300;
  const refreshTimers = new Map<string, ReturnType<typeof setTimeout>>();
  let failed: { name: string; error: string }[] = [];
  let failTimer: ReturnType<typeof setTimeout>;

  function refreshSoon(sessionId: string, side: "local" | "remote") {
    const key = `${sessionId}:${side}`;
    clearTimeout(refreshTimers.get(key));
    refreshTimers.set(
      key,
      setTimeout(() => {
        refreshTimers.delete(key);
        const tab = tabs.find(sessionId);
        if (!tab) return;
        if (side === "remote") tab.remoteRefresh++;
        else tab.localRefresh++;
      }, SETTLE_MS),
    );
  }

  /** One toast for a batch of failures, instead of each replacing the last. */
  function reportFailures() {
    const list = failed;
    failed = [];
    if (!list.length) return;
    const first = `${list[0].name}: ${list[0].error}`;
    showError({
      kind: "other",
      message: list.length === 1 ? first : `${tn(list.length, "{n} transfer failed", "{n} transfers failed")}. ${first}`,
    });
  }

  transfers.onFinished = (job) => {
    if (!tabs.find(job.session_id)) return;
    refreshSoon(job.session_id, job.direction === "upload" ? "remote" : "local");
    if (job.state === "failed") {
      failed.push({ name: job.name, error: job.error ?? "" });
      clearTimeout(failTimer);
      failTimer = setTimeout(reportFailures, SETTLE_MS);
    }
  };

  // After the editor saved a file, show the new size/date in the server pane.
  edits.onUploaded = (e) => {
    const tab = tabs.find(e.session_id);
    if (tab) tab.remoteRefresh++;
  };

  async function restoreBackup(id: string) {
    try {
      const tx = (await api.backupsList()).find((t) => t.id === id);
      if (!tx) throw { kind: "other", message: t("Backup not found") };
      await api.backupRestore(id, tx.side === "remote" ? tabs.sessionFor(tx.server_id) : null);
      toasts.undo = null;
      tabs.refreshAll();
    } catch (e) {
      showError(e);
    }
  }

  async function save(profile: ServerProfile, andConnect: boolean) {
    try {
      const saved = await tabs.saveServer(profile);
      dialog = null;
      if (andConnect) tabs.open(saved);
    } catch (e) {
      showError(e);
    }
  }

  async function remove(profile: ServerProfile) {
    deleting = null;
    try {
      for (const t of tabs.list.filter((t) => t.server.id === profile.id)) await tabs.close(t);
      await api.deleteServer(profile.id);
      store.servers = await api.listServers();
      dialog = null;
    } catch (e) {
      showError(e);
    }
  }

  function onKey(e: KeyboardEvent) {
    // Ctrl/Cmd + 1…9 switches workspace.
    if ((e.ctrlKey || e.metaKey) && /^[1-9]$/.test(e.key) && !e.shiftKey && !e.altKey) {
      const ws = store.workspaces[Number(e.key) - 1];
      if (ws) {
        e.preventDefault();
        store.switchWorkspace(ws.id);
      }
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      // The switcher itself counts as an open modal; any other one keeps it closed.
      if (switcherOpen) switcherOpen = false;
      else if (!modalOpen()) switcherOpen = true;
      return;
    }
    // Ctrl+` toggles between files and terminal, like most editors.
    const active = shownTab;
    if (active && !settings && e.ctrlKey && e.key === "`" && !modalOpen()) {
      e.preventDefault();
      tabs.setView(active, active.view === "files" ? "terminal" : "files");
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="win">
  <TopBar
    {screen}
    settingsOpen={!!settings}
    onservers={showServers}
    onselect={showTab}
    onsearch={() => (switcherOpen = true)}
    onbackups={toggleBackups}
    onsettings={() => (settings = settings ? null : { section: null })}
  />

  <main class="main">
    <!-- Kept mounted while the server browser shows, so terminals and transfers carry on. -->
    <div class="stage" class:hidden={!shownTab}>
      {#if shownTab}
        <ConnectionHeader tab={shownTab}>
          {#snippet hero()}<FilesHero tab={shownTab} />{/snippet}
        </ConnectionHeader>
      {/if}
      {#each tabs.list as tab, i (tab.sessionId)}
        <TabView bind:tab={tabs.list[i]} onrestore={restoreBackup} />
      {/each}
    </div>

    {#if screen.kind === "backups"}
      <BackupsView
        retentionDays={store.settings.backup_retention_days}
        sessionFor={tabs.sessionFor}
        onrestored={() => tabs.refreshAll()}
        onsettings={() => (settings = { section: "backups" })}
      />
    {:else if screen.kind === "servers"}
      <ServerBrowser
        servers={store.visibleServers}
        connected={tabs.connectedIds}
        connecting={tabs.connecting}
        recent={store.recent}
        workspaces={store.workspaces}
        activeWorkspace={store.activeWorkspace}
        counts={store.counts}
        onopen={openServer}
        onnew={newConnection}
        onedit={(s) => (dialog = { initial: s, key: Date.now() })}
        onimport={() => (importOpen = true)}
        onswitch={(id) => store.switchWorkspace(id)}
        onmanage={(ws) => (wsDialog = { initial: ws, key: Date.now() })}
      />
    {/if}
  </main>

  {#if settings}
    <!-- Over the main area, so the tabs (and their terminals) stay as they are. -->
    <SettingsPage
      settings={store.settings}
      section={settings.section}
      onchange={() => store.reload().catch(showError)}
      onimport={() => ((settings = null), (importOpen = true))}
      onclose={() => (settings = null)}
    />
  {/if}
</div>

{#if dialog}
  {#key dialog.key}
    <ConnectDialog
      initial={dialog.initial}
      defaultGroup={dialog.group}
      groups={store.groups}
      workspaces={store.workspaces}
      defaultWorkspace={store.activeWorkspace}
      onsave={save}
      oncancel={() => (dialog = null)}
      ondelete={(p) => (deleting = p)}
    />
  {/key}
{/if}

{#if wsDialog}
  {#key wsDialog.key}
    <WorkspaceDialog
      initial={wsDialog.initial}
      workspaces={store.workspaces}
      counts={store.counts}
      onsaved={async (ws) => {
        wsDialog = null;
        await store.reload();
        store.switchWorkspace(ws.id);
      }}
      ondeleted={async (movedTo) => {
        wsDialog = null;
        store.switchWorkspace(movedTo);
        await store.reload();
      }}
      onclose={() => (wsDialog = null)}
    />
  {/key}
{/if}

{#if switcherOpen}
  <QuickSwitcher
    servers={store.servers}
    recent={store.recent}
    workspaces={store.workspaces}
    activeWorkspace={store.activeWorkspace?.id ?? ""}
    connected={tabs.connectedIds}
    onopen={(s) => {
      // Opening something from another workspace switches to it.
      if (workspaceIdOf(s) !== store.activeWorkspace?.id) store.switchWorkspace(workspaceIdOf(s));
      openServer(s);
    }}
    onnew={() => newConnection()}
    onclose={() => (switcherOpen = false)}
  />
{/if}

{#if deleting}
  {@const profile = deleting}
  <Prompt icon={TriangleAlert} color="var(--danger)" title={t("Delete “{name}”?", { name: profile.name })} onclose={() => (deleting = null)}>
    {#snippet message()}
      {t("Its open tabs close and the connection is removed.")}
    {/snippet}
    {#snippet actions()}
      <button class="btn ghost" onclick={() => (deleting = null)}>{t("Cancel")}</button>
      <button class="btn pri del" onclick={() => remove(profile)}>{t("Delete")}</button>
    {/snippet}
  </Prompt>
{/if}

{#if tabs.conflict}
  <ConflictPrompt ask={tabs.conflict} />
{/if}

{#if importOpen}
  <ImportDialog
    workspaces={store.workspaces}
    defaultWorkspace={store.activeWorkspace}
    onimported={async (ws, n) => {
      importOpen = false;
      await store.reload().catch(showError);
      store.switchWorkspace(ws);
      toasts.showNotice(tn(n, "Imported {n} connection", "Imported {n} connections"));
    }}
    onclose={() => (importOpen = false)}
  />
{/if}

{#if tabs.prompt}
  {#key tabs.prompt}
    <ConnectPrompt
      prompt={tabs.prompt}
      onclose={() => (tabs.prompt = null)}
      onconnect={(server, password, fingerprint) => tabs.connect(server, password, fingerprint)}
    />
  {/key}
{/if}

<Toasts onundo={restoreBackup} onupdate={() => (settings = { section: "about" })} />
<DragGhost />

<style>
  .win {
    height: 100vh;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--ground);
  }
  .btn.del {
    background: var(--danger);
    border-color: var(--danger);
  }
  .main,
  .win > :global(.page) {
    grid-area: 2 / 1;
  }
  /* Settings share the main area's grid cell. Isolating the main area keeps the
     sticky headers and xterm layers inside it from painting over the page. */
  .win > :global(.page) {
    position: relative;
    z-index: 1;
  }
  .main {
    isolation: isolate;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    container: main / inline-size;
  }
  .stage {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .stage.hidden {
    display: none;
  }
</style>
