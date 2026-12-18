<script lang="ts">
  import type { Snippet } from "svelte";
  import { ArrowDown, ArrowUp, File, Folder, Laptop, Server } from "@lucide/svelte";
  import { api, errorMessage, type Entry } from "$lib/api";
  import { compare, counts, FILTERS, matches, pending, toleranceFor, type Filter, type Row } from "$lib/compare";
  import { formatDate, formatSize, parentPath, tildify } from "$lib/format";
  import { store } from "$lib/store.svelte";
  import { tabs, type Tab } from "$lib/tabs.svelte";
  import { t, tn } from "$lib/i18n.svelte";

  let { tab, switcher }: { tab: Tab; /** The Browse / Compare switch, shown left of the filters. */ switcher: Snippet } = $props();

  let local = $state<Entry[]>([]);
  let remote = $state<Entry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let filter = $state<Filter>("all");

  // Both folders reload when either path changes or a transfer/edit bumps a refresh tick
  // (the same ticks the panes use). Only while this list is on screen.
  const active = $derived(tab.view === "files" && tab.sessionId === tabs.activeId);
  $effect(() => {
    if (!active) return;
    const lp = tab.localPath;
    const rp = tab.remotePath;
    void tab.localRefresh;
    void tab.remoteRefresh;
    let cancelled = false;
    loading = true;
    Promise.all([api.localList(lp), api.remoteList(tab.sessionId, rp)])
      .then(([l, r]) => {
        if (cancelled) return;
        local = l;
        remote = r;
        error = null;
      })
      .catch((e) => !cancelled && (error = errorMessage(e)))
      .finally(() => !cancelled && (loading = false));
    return () => (cancelled = true);
  });

  const rows = $derived(compare(local, remote, { toleranceSec: toleranceFor(tab.server.protocol), showHidden: store.settings.show_hidden }));
  const count = $derived(counts(rows));
  const shown = $derived(rows.filter((r) => matches(r, filter)));
  // The hero action transfers everything suggested, whatever the filter hides.
  $effect(() => {
    tab.comparePending = pending(rows);
  });

  const filterLabel: Record<Filter, string> = {
    all: "All",
    differences: "Differences",
    "only-local": "Only here",
    "only-remote": "Only on server",
    same: "Same",
  };

  function chip(row: Row): string {
    switch (row.status) {
      case "only-local":
        return t("Only here");
      case "only-remote":
        return t("Only on server");
      case "local-newer":
        return t("Newer here");
      case "remote-newer":
        return t("Newer on server");
      case "differs":
        return t("Differs");
      case "both":
        return t("In both");
      case "same":
        return t("Same");
    }
  }

  /** A folder on both sides opens on both; a one-sided folder only has a move. */
  function open(row: Row) {
    if (row.kind !== "dir" || !row.local || !row.remote) return;
    tab.localPath = row.local.path;
    tab.remotePath = row.remote.path;
  }

  function up() {
    tab.localPath = parentPath(tab.localPath);
    tab.remotePath = parentPath(tab.remotePath);
  }

  function move(row: Row) {
    if (row.move === "upload" && row.local) tabs.send(tab, "upload", [row.local.path]);
    else if (row.move === "download" && row.remote) tabs.send(tab, "download", [row.remote.path]);
  }

  const side = (e: Entry | null) => (e ? { date: formatDate(e.modified), size: e.is_dir ? "—" : formatSize(e.size) } : null);
</script>

<section class="compare">
  <div class="bar">
    {@render switcher()}
    <div class="filters">
      {#each FILTERS as f (f)}
        <button class="fp" class:on={filter === f} aria-pressed={filter === f} onclick={() => (filter = f)}>
          {t(filterLabel[f])}<span class="n">{count[f]}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="card">
    <div class="grid head">
      <span class="c-name">
        <button class="round" title={t("Up one folder")} aria-label={t("Up one folder")} onclick={up}><ArrowUp size={15} /></button>
        {t("Name")}
      </span>
      <span class="c-side" title={tab.localPath}><Laptop size={14} />{t("This Mac")}<em>{tildify(tab.localPath, tabs.localHome)}</em></span>
      <span class="c-mid">{t("Compared")}</span>
      <span class="c-side" title={tab.remotePath}><Server size={14} />{tab.server.name}<em>{tab.remotePath}</em></span>
      <span></span>
    </div>
    <div class="scroll" class:busy={loading}>
      {#if error}
        <div class="state err">{error}</div>
      {:else if shown.length === 0 && !loading}
        <div class="state">{rows.length === 0 ? t("Nothing to compare in these folders") : t("Nothing matches this filter")}</div>
      {/if}
      {#each shown as row (row.kind + row.name)}
        {@const l = side(row.local)}
        {@const r = side(row.remote)}
        <div class="grid row">
          <span class="c-name name">
            {#if row.kind === "dir" && row.status === "both"}
              <button class="open" title={t("Opens on both sides")} onclick={() => open(row)}>
                <Folder size={18} /><span>{row.name}</span>
              </button>
            {:else if row.kind === "dir"}
              <span class="open"><Folder size={18} /><span>{row.name}</span></span>
            {:else}
              <span class="open"><File size={18} /><span>{row.name}</span></span>
            {/if}
          </span>
          <span class="c-side cell">
            {#if l}<span class="date">{l.date}</span><span class="size">{l.size}</span>{:else}<span class="none">{t("Not on this Mac")}</span>{/if}
          </span>
          <span class="c-mid"><span class="chip {row.status}" title={row.status === "differs" ? t("Same size, but the contents may differ") : ""}>{chip(row)}</span></span>
          <span class="c-side cell">
            {#if r}<span class="date">{r.date}</span><span class="size">{r.size}</span>{:else}<span class="none">{t("Not on server")}</span>{/if}
          </span>
          <span class="act">
            {#if row.move}
              {@const upload = row.move === "upload"}
              {@const label = t(upload ? "Upload {name} to the server" : "Download {name} from the server", { name: row.name })}
              <button class="go" class:up={upload} title={label} aria-label={label} onclick={() => move(row)}>
                {#if upload}<ArrowUp size={16} />{:else}<ArrowDown size={16} />{/if}
              </button>
            {/if}
          </span>
        </div>
      {/each}
    </div>
    <footer>{tn(rows.length, "{n} item", "{n} items")}</footer>
  </div>
</section>

<style>
  .compare {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px 16px;
    padding: 0 28px 12px;
    flex: none;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .fp {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 16px;
    border-radius: 999px;
    background: var(--paper);
    color: var(--granite);
    font-weight: 700;
  }
  .fp:hover:not(.on) {
    background: var(--mist2);
  }
  .fp.on {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .fp .n {
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--mist2);
    color: var(--ink2);
    font-size: 12px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .fp.on .n {
    background: var(--paper);
    color: var(--granite);
  }
  .card {
    flex: 1;
    min-height: 0;
    margin: 0 28px 24px;
    background: var(--paper);
    border-radius: 24px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    container: cmp / inline-size;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(210px, 300px) 140px minmax(210px, 300px) 56px;
    align-items: center;
    column-gap: 12px;
    padding: 0 12px 0 20px;
  }
  .head {
    height: 48px;
    flex: none;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--lichen);
    border-bottom: 1px solid var(--mist);
  }
  .head .c-name {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .round {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--mist2);
    color: var(--granite);
  }
  .round:hover {
    background: var(--mist);
  }
  .c-side {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .head .c-side {
    color: var(--granite);
  }
  .head em {
    font-style: normal;
    font-weight: 400;
    color: var(--lichen);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
    min-width: 0;
  }
  .c-mid {
    text-align: center;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .scroll.busy {
    opacity: 0.7;
  }
  .row {
    height: 46px;
    border-bottom: 1px solid var(--mist2);
    font-size: 13.5px;
  }
  .row:hover {
    background: var(--mist2);
  }
  .name {
    min-width: 0;
  }
  .open {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    font-weight: 700;
    font-size: 14px;
    color: var(--granite);
  }
  .open span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button.open:hover span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .cell {
    justify-content: space-between;
    color: var(--ink2);
  }
  .size {
    text-align: right;
    min-width: 64px;
  }
  .none {
    color: var(--lichen);
  }
  .chip {
    display: inline-block;
    padding: 3px 12px;
    border-radius: 999px;
    font-size: 12.5px;
    font-weight: 700;
    white-space: nowrap;
    background: var(--mist2);
    color: var(--ink2);
  }
  .chip.local-newer {
    background: var(--accent-t);
    color: var(--accent);
  }
  .chip.remote-newer {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .chip.only-local {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--accent);
    color: var(--accent);
  }
  .chip.only-remote {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--inverse);
    color: var(--granite);
  }
  .chip.differs {
    background: var(--amber-t);
    color: var(--amber-ink);
  }
  .act {
    display: flex;
    justify-content: flex-end;
  }
  .go {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .go.up {
    background: var(--accent);
    color: var(--on-accent);
  }
  .go:hover {
    opacity: 0.88;
  }
  .state {
    padding: 40px 20px;
    text-align: center;
    color: var(--lichen);
  }
  .state.err {
    color: var(--danger);
  }
  footer {
    flex: none;
    padding: 12px 20px 14px;
    font-size: 12.5px;
    color: var(--lichen);
    border-top: 1px solid var(--mist);
  }
  /* Narrow window: both sides stay, without the sizes. */
  @container cmp (max-width: 900px) {
    .grid {
      grid-template-columns: minmax(0, 1fr) 110px 120px 110px 48px;
      column-gap: 8px;
    }
    .size,
    .head em {
      display: none;
    }
  }
</style>
