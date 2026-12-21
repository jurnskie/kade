<script lang="ts">
  import type { Snippet } from "svelte";
  import { Activity, Cable, Columns2, SquareTerminal, TriangleAlert } from "@lucide/svelte";
  import { tabs, type Tab } from "$lib/tabs.svelte";
  import { t } from "$lib/i18n.svelte";
  import OnePasswordIcon from "./OnePasswordIcon.svelte";

  let { tab, hero }: { tab: Tab; /** The main action of the current view, right of the title. */ hero?: Snippet } = $props();
  /** A key file shows by its name; the full path stays in the tooltip. */
  const shortAuth = $derived(tab.authLabel.replace(/\/(?:[^/]+\/)*([^/]+)$/, "$1"));
</script>

<div class="head">
  <div class="id">
    <h1 class="title" title={tab.server.name}>{tab.server.name}</h1>
    <div class="line">
      <span class="conn" title={tab.authLabel}><span class="dot"></span>{t("Connected")}</span>
      <span class="meta" title={tab.authLabel}>
        {t("{protocol} as {user}", { protocol: tab.server.protocol.toUpperCase(), user: tab.server.user })} ·
        {#if tab.authLabel.startsWith("1Password")}<OnePasswordIcon size={14} />{/if}
        {shortAuth}
      </span>
      {#if tab.server.protocol === "ftp"}
        <span class="warn" title={t("Password and files travel over the network in plain text. Use FTPS if the server supports it.")}>
          <TriangleAlert size={13} />{t("Unencrypted")}
        </span>
      {/if}
      <button class="disc" title={t("Disconnect")} onclick={() => tabs.close(tab)}>{t("Disconnect")}</button>
    </div>
  </div>
  {#if hero}<div class="hero">{@render hero()}</div>{/if}
</div>

<div class="modes">
  <div class="track">
    <button class:on={tab.view === "files"} disabled={!tab.hasFiles} title={tab.hasFiles ? "" : t("This server doesn't offer file transfer")} onclick={() => tabs.setView(tab, "files")}>
      <Columns2 size={16} /><span class="txt">{t("Files")}</span>
    </button>
    <button
      class:on={tab.view === "terminal"}
      disabled={!tab.hasTerminal}
      title={tab.hasTerminal ? "Terminal (Ctrl+`)" : t("FTP has no terminal; that needs SSH")}
      onclick={() => tabs.setView(tab, "terminal")}
    >
      <SquareTerminal size={16} /><span class="txt">Terminal</span>
    </button>
    <button
      class:on={tab.view === "tunnels"}
      disabled={!tab.hasTerminal}
      title={tab.hasTerminal ? t("Tunnels") : t("Tunnels need SSH")}
      onclick={() => tabs.setView(tab, "tunnels")}
    >
      <Cable size={16} /><span class="txt">{t("Tunnels")}</span>
      {#if tab.server.tunnels?.length}<span class="count">{tab.server.tunnels.length}</span>{/if}
    </button>
    <button
      class:on={tab.view === "status"}
      disabled={!tab.hasTerminal}
      title={tab.hasTerminal ? t("CPU, memory and disks of the server") : t("Status needs SSH")}
      onclick={() => tabs.setView(tab, "status")}
    >
      <Activity size={16} /><span class="txt">{t("Status")}</span>
    </button>
  </div>
</div>

<style>
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    padding: 26px 28px 0;
    flex: none;
  }
  .id {
    min-width: 0;
  }
  .title {
    font-size: 64px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.035em;
    line-height: 0.92;
    padding-bottom: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 14px;
    margin-top: 8px;
    font-size: 14.5px;
    min-width: 0;
  }
  .conn {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--online);
    font-weight: 700;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--online);
  }
  .meta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--ink2);
    min-width: 0;
  }
  .warn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--amber-t);
    color: var(--amber-ink);
    font-weight: 700;
    font-size: 12px;
  }
  .disc {
    font-weight: 700;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .disc:hover {
    color: var(--danger);
  }
  .hero {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .modes {
    display: flex;
    align-items: center;
    padding: 18px 28px 14px;
    flex: none;
  }
  .track {
    display: flex;
    gap: 2px;
    padding: 4px;
    border-radius: 999px;
    background: var(--mist2);
  }
  .track > button {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    padding: 0 18px;
    border-radius: 999px;
    font-weight: 700;
    color: var(--ink2);
  }
  .track > button:hover:not(:disabled):not(.on) {
    color: var(--granite);
  }
  .track > button.on {
    background: var(--raised);
    color: var(--granite);
    box-shadow: var(--shadow-sm);
  }
  .track .count {
    font-size: 11px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--mist);
    color: var(--ink2);
  }
  .track > button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  @container main (max-width: 900px) {
    .title {
      font-size: 48px;
    }
  }
  @container main (max-width: 760px) {
    .head {
      padding: 18px 12px 0;
    }
    .modes {
      padding: 14px 12px 10px;
    }
    .title {
      font-size: 36px;
    }
    .track .txt {
      display: none;
    }
    .track > button {
      padding: 0 13px;
    }
  }
</style>
