<script lang="ts">
  import { Anchor, History, Search, Settings, X } from "@lucide/svelte";
  import { modKey } from "$lib/keys";
  import { tabs } from "$lib/tabs.svelte";
  import { store } from "$lib/store.svelte";
  import { workspaceIdOf } from "$lib/workspaces";
  import { t } from "$lib/i18n.svelte";
  import type { Screen } from "$lib/screen";

  let {
    screen,
    settingsOpen,
    onservers,
    onselect,
    onsearch,
    onbackups,
    onsettings,
  }: {
    screen: Screen;
    settingsOpen: boolean;
    onservers: () => void;
    /** Show an open connection's tab. */
    onselect: (sessionId: string) => void;
    onsearch: () => void;
    onbackups: () => void;
    onsettings: () => void;
  } = $props();

  // With the settings page open, the settings button is the active screen.
  const onServers = $derived(!settingsOpen && screen.kind === "servers");
  const onBackups = $derived(!settingsOpen && screen.kind === "backups");
  const activeSession = $derived(!settingsOpen && screen.kind === "tab" ? screen.sessionId : null);
</script>

<header class="bar">
  <span class="mark" aria-hidden="true"><Anchor size={18} /></span>
  <button class="pill servers" class:on={onServers} onclick={onservers}>{t("Servers")}</button>
  <span class="sep"></span>
  <nav class="tabs" aria-label={t("Open connections")}>
    {#each tabs.list as tab (tab.sessionId)}
      {@const ws = store.workspaces.find((w) => w.id === workspaceIdOf(tab.server))}
      <div class="tab" class:on={tab.sessionId === activeSession}>
        <button class="tab-btn" title={ws?.name} onclick={() => onselect(tab.sessionId)}>
          <span class="dot"></span>{tab.server.name}
        </button>
        <button class="close" aria-label={t("Close {name}", { name: tab.server.name })} onclick={() => tabs.close(tab)}>
          <X size={12} />
        </button>
      </div>
    {/each}
  </nav>
  <span class="grow"></span>
  {#if screen.kind === "tab"}
    <button class="search" onclick={onsearch}>
      <Search size={15} />
      <span>{t("Search or open a connection")}</span>
      <kbd>{modKey} K</kbd>
    </button>
  {/if}
  <button class="round" class:on={onBackups} title="Backups" aria-label="Backups" onclick={onbackups}><History size={17} /></button>
  <button class="round" class:on={settingsOpen} title={t("Settings")} aria-label={t("Settings")} onclick={onsettings}>
    <Settings size={17} />
  </button>
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px 24px 0;
    flex: none;
  }
  .mark {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--inverse);
    color: var(--on-inverse);
    display: grid;
    place-items: center;
    flex: none;
  }
  .pill {
    height: 36px;
    padding: 0 17px;
    border-radius: 999px;
    background: var(--paper);
    font-weight: 700;
    white-space: nowrap;
    flex: none;
  }
  .pill.on {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .sep {
    width: 1px;
    height: 20px;
    background: var(--line-strong);
    margin: 0 4px;
    flex: none;
  }
  .tabs {
    display: flex;
    gap: 8px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tab {
    display: flex;
    align-items: center;
    height: 36px;
    border-radius: 999px;
    background: var(--mist2);
    font-weight: 700;
    flex: none;
  }
  .tab.on {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .tab-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 100%;
    padding: 0 6px 0 16px;
    max-width: 220px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--online);
    flex: none;
  }
  /* Close shows on hover or focus only; it takes no room until then. */
  .close {
    display: grid;
    place-items: center;
    width: 0;
    height: 22px;
    margin-right: 0;
    border-radius: 50%;
    overflow: hidden;
    opacity: 0;
  }
  .tab:hover .close,
  .close:focus-visible {
    width: 22px;
    margin-right: 7px;
    opacity: 0.7;
  }
  .close:hover {
    opacity: 1;
    background: color-mix(in srgb, currentColor 18%, transparent);
  }
  .tab:not(:hover) .tab-btn {
    padding-right: 16px;
  }
  .grow {
    flex: 1;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 340px;
    max-width: 34vw;
    height: 36px;
    padding: 0 7px 0 14px;
    border-radius: 999px;
    background: var(--paper);
    color: var(--lichen);
    text-align: left;
    flex: 0 1 auto;
  }
  .search span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .search kbd {
    font: 600 10.5px var(--sans);
    background: var(--mist2);
    color: var(--ink2);
    border-radius: 999px;
    padding: 4px 9px;
  }
  .round {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--paper);
    display: grid;
    place-items: center;
    flex: none;
  }
  .round.on {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .pill:not(.on):hover,
  .round:not(.on):hover,
  .search:hover {
    background: var(--mist2);
  }
  .tab:not(.on):hover {
    background: var(--mist);
  }
  @media (max-width: 760px) {
    .bar {
      padding: 12px 12px 0;
    }
    .search span,
    .search kbd {
      display: none;
    }
    .search {
      width: 36px;
      padding: 0;
      justify-content: center;
    }
  }
</style>
