<script lang="ts">
  import { ChevronRight, Pencil, Plus, Search } from "@lucide/svelte";
  import { modKey } from "$lib/keys";
  import type { ServerProfile, Workspace } from "$lib/api";
  import { colorOf } from "$lib/workspaces";
  import { authChipOf } from "$lib/serverLabels";
  import { locale, t, tn } from "$lib/i18n.svelte";

  let {
    servers,
    connected,
    connecting,
    recent,
    workspaces,
    activeWorkspace,
    counts,
    onopen,
    onnew,
    onedit,
    onimport,
    onswitch,
    onmanage,
  }: {
    /** The connections of the active workspace. */
    servers: ServerProfile[];
    /** Server ids with an open tab. */
    connected: Set<string>;
    connecting: ReadonlySet<string>;
    /** Ids of recently opened connections on this machine, newest first. */
    recent: string[];
    workspaces: Workspace[];
    activeWorkspace: Workspace | null;
    /** Connections per workspace id. */
    counts: Record<string, number>;
    onopen: (s: ServerProfile) => void;
    /** New connection, in a group when given. */
    onnew: (group?: string) => void;
    onedit: (s: ServerProfile) => void;
    /** Open the import dialog (Cyberduck, FileZilla, Transmit). */
    onimport: () => void;
    onswitch: (id: string) => void;
    /** Edit a workspace, or create one with null. */
    onmanage: (ws: Workspace | null) => void;
  } = $props();

  let query = $state("");

  // Folded groups are remembered per machine (a convenience, so storage may fail).
  const FOLD_KEY = "kade.foldedGroups";
  let folded = $state<Set<string>>(
    (() => {
      try {
        return new Set<string>(JSON.parse(localStorage.getItem(FOLD_KEY) ?? "[]"));
      } catch {
        return new Set<string>();
      }
    })(),
  );

  function toggle(group: string) {
    const next = new Set(folded);
    next.has(group) ? next.delete(group) : next.add(group);
    folded = next;
    try {
      localStorage.setItem(FOLD_KEY, JSON.stringify([...next]));
    } catch {
      /* not persisted; fine */
    }
  }

  const q = $derived(query.trim().toLowerCase());
  const shown = $derived(
    q ? servers.filter((s) => [s.name, s.host, s.user, s.group].some((v) => v.toLowerCase().includes(q))) : servers,
  );

  /** [display name, the group as stored, its connections]. The stored name is "" for ungrouped. */
  const groups = $derived.by(() => {
    const map = new Map<string, ServerProfile[]>();
    for (const s of shown) {
      const g = s.group.trim();
      map.set(g, [...(map.get(g) ?? []), s]);
    }
    for (const list of map.values()) list.sort((a, b) => a.name.localeCompare(b.name, locale()));
    return [...map.entries()]
      .map(([g, items]) => [g || t("Other"), g, items] as const)
      .sort(([a], [b]) => a.localeCompare(b, locale()));
  });

  // Recent only earns its space once the list is long enough to need it.
  const recentServers = $derived(
    servers.length > 6
      ? recent
          .map((id) => servers.find((s) => s.id === id))
          .filter((s): s is ServerProfile => !!s)
          .slice(0, 5)
      : [],
  );

  const wsColor = $derived(colorOf(activeWorkspace));
  const groupHasActivity = (items: ServerProfile[]) => items.some((s) => connected.has(s.id));

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Escape") query = "";
    // Enter opens the only match.
    if (e.key === "Enter" && shown.length === 1) onopen(shown[0]);
  }
</script>

<div class="browser">
  <div class="top">
    <div class="wss" role="tablist" aria-label={t("Switch workspace")}>
      {#each workspaces as w, i (w.id)}
        {@const c = colorOf(w)}
        {@const on = w.id === activeWorkspace?.id}
        <button
          class="ws"
          class:on
          role="tab"
          aria-selected={on}
          title={i < 9 ? `${w.name} (${modKey} ${i + 1})` : w.name}
          style:--ws={c.color}
          onclick={() => onswitch(w.id)}
        >
          <span class="wdot"></span>{w.name}<span class="n">{counts[w.id] ?? 0}</span>
        </button>
      {/each}
      <button class="ws plus" title={t("New workspace")} aria-label={t("New workspace")} onclick={() => onmanage(null)}>
        <Plus size={15} />
      </button>
    </div>

    <div class="titlerow">
      <h1 class="title" style:--ws={wsColor.color}>
        {activeWorkspace?.name ?? t("Servers")}
        {#if activeWorkspace}
          <button class="edit-ws" title={t("Edit workspace")} aria-label={t("Edit workspace")} onclick={() => onmanage(activeWorkspace)}>
            <Pencil size={15} />
          </button>
        {/if}
      </h1>
      <div class="actions">
        <button class="pill light" onclick={onimport}>{t("Import")}</button>
        <button class="pill dark" onclick={() => onnew()}>{t("New connection")}</button>
      </div>
    </div>

    <div class="findrow">
      <label class="find">
        <Search size={17} />
        <input bind:value={query} placeholder={t("Find a server by name or host")} onkeydown={onSearchKey} />
      </label>
      {#if recentServers.length && !q}
        <div class="recent">
          <span class="rl">{t("Recent")}</span>
          {#each recentServers as s (s.id)}
            <button class="chipbtn" onclick={() => onopen(s)}>
              {#if connected.has(s.id)}<span class="dot"></span>{/if}{s.name}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="groups">
    {#each groups as [display, group, items] (group)}
      {@const isFolded = folded.has(group) && !q}
      <section>
        <button class="gh" aria-expanded={!isFolded} onclick={() => toggle(group)}>
          <ChevronRight size={14} class={isFolded ? "chev" : "chev open"} />
          <b>{display}</b>
          <span class="gc">{items.length}</span>
          {#if isFolded && groupHasActivity(items)}<span class="dot"></span>{/if}
        </button>
        {#if !isFolded}
          <div class="grid">
            {#each items as s (s.id)}
              {@const open = connected.has(s.id)}
              {@const busy = connecting.has(s.id)}
              <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
              <article
                class="card"
                title={s.remote_path ? `${s.remote_path}` : ""}
                role="button"
                tabindex="0"
                onclick={() => onopen(s)}
                onkeydown={(e) => {
                  // Keys on the nested buttons belong to them.
                  if (e.target !== e.currentTarget) return;
                  if (e.key === "Enter" || e.key === " ") (e.preventDefault(), onopen(s));
                }}
              >
                <div class="ctop">
                  <span class="chip proto">{s.protocol.toUpperCase()}</span>
                  {#if open}<span class="intab"><span class="dot"></span>{t("Open in a tab")}</span>{/if}
                </div>
                <h3>{s.name}</h3>
                <p class="host">{s.user}@{s.host}</p>
                <div class="chips">
                  <span class="chip line">{authChipOf(s)}</span>
                  {#if s.tunnels?.length}
                    <span class="chip line">{tn(s.tunnels.length, "{n} tunnel", "{n} tunnels")}</span>
                  {/if}
                </div>
                <div class="cact">
                  {#if open}
                    <button class="pill light" onclick={(e) => (e.stopPropagation(), onopen(s))}>{t("Open")}</button>
                  {:else}
                    <button class="pill dark" disabled={busy} onclick={(e) => (e.stopPropagation(), onopen(s))}>
                      {busy ? t("Connecting…") : t("Connect")}
                    </button>
                  {/if}
                  <button class="link" onclick={(e) => (e.stopPropagation(), onedit(s))}>{t("Edit")}</button>
                </div>
              </article>
            {/each}
            <button class="card add" onclick={() => onnew(group)}>
              <Plus size={20} />
              <span>{t("Add to {group}", { group: display })}</span>
            </button>
          </div>
        {/if}
      </section>
    {/each}

    {#if !servers.length}
      <div class="empty">
        <p>{t("No connections in this workspace yet.")}</p>
        <div class="actions">
          <button class="pill dark" onclick={() => onnew()}>{t("New connection")}</button>
          <button class="pill light" onclick={onimport}>{t("Import existing connections…")}</button>
        </div>
      </div>
    {:else if !shown.length}
      <div class="empty"><p>{t("No connection matches “{query}”.", { query: query.trim() })}</p></div>
    {/if}
  </div>
</div>

<style>
  .browser {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 28px 28px 32px;
  }
  .top {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .wss {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .ws {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 36px;
    padding: 0 7px 0 16px;
    border-radius: 999px;
    background: var(--paper);
    font-weight: 700;
    white-space: nowrap;
  }
  .ws.plus {
    padding: 0;
    width: 36px;
    justify-content: center;
    color: var(--ink2);
  }
  .ws:hover:not(.on) {
    background: var(--mist2);
  }
  .ws.on {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .wdot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ws);
    flex: none;
    margin-left: -2px;
  }
  .n {
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    font-size: 11.5px;
    background: var(--mist2);
    color: var(--ink2);
  }
  .ws.on .n {
    background: var(--paper);
    color: var(--granite);
  }
  .titlerow {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .title {
    font-size: 64px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.035em;
    line-height: 0.92;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding-bottom: 4px;
  }
  .edit-ws {
    display: inline-grid;
    place-items: center;
    vertical-align: middle;
    width: 30px;
    height: 30px;
    margin-left: 8px;
    border-radius: 50%;
    color: var(--lichen);
    opacity: 0;
  }
  .title:hover .edit-ws,
  .edit-ws:focus-visible {
    opacity: 1;
  }
  .edit-ws:hover {
    background: var(--paper);
    color: var(--granite);
  }
  .actions {
    display: flex;
    gap: 8px;
    flex: none;
  }
  .pill {
    height: 36px;
    padding: 0 17px;
    border-radius: 999px;
    font-weight: 700;
    white-space: nowrap;
  }
  .pill.light {
    background: var(--paper);
    color: var(--granite);
  }
  .pill.light:hover {
    background: var(--mist2);
  }
  .pill.dark {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .pill.dark:hover {
    opacity: 0.88;
  }
  .pill:disabled {
    opacity: 0.6;
    cursor: progress;
  }
  .findrow {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
  .find {
    flex: 1 1 360px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 48px;
    padding: 0 20px;
    border-radius: 999px;
    background: var(--paper);
    color: var(--lichen);
    cursor: text;
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    font-size: 14.5px;
  }
  .find input::placeholder {
    color: var(--lichen);
  }
  .find:focus-within {
    outline: 2px solid var(--pine);
    outline-offset: 1px;
  }
  .recent {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .rl {
    color: var(--lichen);
    font-weight: 600;
    margin-right: 2px;
  }
  .chipbtn {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 16px;
    border-radius: 999px;
    background: var(--paper);
    font-weight: 700;
  }
  .chipbtn:hover {
    background: var(--mist2);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--online);
    flex: none;
  }
  .groups {
    margin-top: 26px;
    display: flex;
    flex-direction: column;
    gap: 26px;
  }
  .gh {
    display: flex;
    align-items: center;
    gap: 7px;
    margin: 0 0 12px 2px;
    font-size: 15px;
  }
  .gh :global(.chev) {
    transition: transform 0.15s;
    color: var(--lichen);
  }
  .gh :global(.chev.open) {
    transform: rotate(90deg);
  }
  .gc {
    color: var(--lichen);
    font-weight: 500;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr));
    gap: 12px;
  }
  .card {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 200px;
    padding: 18px;
    border-radius: 24px;
    background: var(--paper);
    text-align: left;
    cursor: pointer;
  }
  .card:hover {
    box-shadow: var(--shadow-md);
  }
  .ctop {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 24px;
  }
  .chip {
    font-size: 11.5px;
    font-weight: 700;
    padding: 3px 10px;
    border-radius: 999px;
    white-space: nowrap;
  }
  .chip.proto {
    background: var(--mist2);
    letter-spacing: 0.04em;
  }
  .chip.line {
    border: 1px solid var(--line-strong);
    color: var(--ink2);
    font-weight: 600;
  }
  .intab {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--online);
    font-size: 12px;
    font-weight: 700;
  }
  h3 {
    margin-top: 14px;
    font-size: 22px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.02em;
    line-height: 1.1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .host {
    margin-top: 3px;
    color: var(--lichen);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 12px;
  }
  .cact {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-top: auto;
    padding-top: 16px;
  }
  .link {
    color: var(--lichen);
    font-weight: 600;
  }
  .link:hover {
    color: var(--granite);
    text-decoration: underline;
  }
  .card.add {
    align-items: center;
    justify-content: center;
    gap: 8px;
    background: transparent;
    border: 1.5px dashed var(--line-strong);
    color: var(--ink2);
    font-weight: 600;
  }
  .card.add:hover {
    background: var(--paper);
    box-shadow: none;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 56px 0;
    color: var(--lichen);
  }
  @media (max-width: 760px) {
    .browser {
      padding: 20px 12px 24px;
    }
    .title {
      font-size: 40px;
    }
  }
</style>
