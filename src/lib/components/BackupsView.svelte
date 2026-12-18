<script lang="ts">
  import { onMount } from "svelte";
  import { Trash2, Laptop, Server, LoaderCircle } from "@lucide/svelte";
  import { api, errorMessage, type Transaction } from "$lib/api";
  import { locale, t, tn } from "$lib/i18n.svelte";

  let {
    retentionDays,
    sessionFor,
    onrestored,
    onsettings,
  }: {
    retentionDays: number;
    /** Session id of an open tab for this server, if any. */
    sessionFor: (serverId: string | null) => string | null;
    onrestored: (tx: Transaction) => void;
    /** Open the settings page on its Backups section (where the retention is set). */
    onsettings: () => void;
  } = $props();

  let txs = $state<Transaction[]>([]);
  let loading = $state(true);
  let busy = $state<string | null>(null);
  let error = $state<string | null>(null);
  let confirmDelete = $state<string | null>(null);

  async function reload() {
    try {
      txs = await api.backupsList();
    } finally {
      loading = false;
    }
  }
  onMount(() => void reload().catch((e) => (error = errorMessage(e))));

  const timeFmt = $derived(new Intl.DateTimeFormat(locale(), { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }));

  function expires(tx: Transaction) {
    const left = Math.ceil((tx.created + retentionDays * 86_400_000 - Date.now()) / 86_400_000);
    return left <= 0 ? t("expires at the next clean-up") : tn(left, "kept for {n} more day", "kept for {n} more days");
  }

  /** Server-side data needs that server's connection; local data never does. */
  function needsSession(tx: Transaction) {
    return tx.side === "remote";
  }

  function sessionOf(tx: Transaction) {
    return needsSession(tx) ? sessionFor(tx.server_id) : null;
  }

  async function restore(tx: Transaction) {
    busy = tx.id;
    error = null;
    try {
      await api.backupRestore(tx.id, sessionOf(tx));
      onrestored(tx);
      await reload();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = null;
    }
  }

  async function remove(tx: Transaction) {
    busy = tx.id;
    error = null;
    try {
      const storedRemotely = tx.entries.some((e) => e.stored_on === "remote");
      await api.backupDelete(tx.id, storedRemotely ? sessionOf(tx) : null);
      confirmDelete = null;
      await reload();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = null;
    }
  }

  const opLabel = $derived({ delete: t("Deleted"), overwrite: t("Overwritten"), restore: t("Before restore") });
</script>

<div class="view">
  <div class="head">
    <div class="id">
      <h1>{t("Backups")}</h1>
      <p>
        {tn(retentionDays, "Everything Kade deletes or overwrites is kept for {n} day.", "Everything Kade deletes or overwrites is kept for {n} days.")}
        {t("On servers they're kept in ~/.cache/kade/backups, on this computer in Kade's data folder. Old backups on a server are cleaned up the next time you connect to it.")}
      </p>
    </div>
    <button class="pill" onclick={onsettings}>{t("Change in Settings")}</button>
  </div>

  {#if error}<div class="err">{error}</div>{/if}

  <div class="card">
    {#if loading}
      <div class="empty"><LoaderCircle size={18} class="spin" /></div>
    {:else if txs.length === 0}
      <div class="empty">{t("No backups yet. As soon as you delete or overwrite something, it shows up here.")}</div>
    {/if}
    {#each txs as tx (tx.id)}
      {@const offline = needsSession(tx) && !sessionOf(tx)}
      {@const added = tx.entries.filter((e) => e.created).length}
      {@const back = tx.entries.length - added}
      <div class="tx" class:done={tx.restored}>
        <div class="ic">
          {#if tx.side === "remote"}<Server size={17} />{:else}<Laptop size={17} />{/if}
        </div>
        <div class="t">
          <div class="top">
            <span class="op" class:ov={tx.op === "overwrite"} class:rs={tx.op === "restore"}>{opLabel[tx.op]}</span>
            <b>{tx.summary}</b>
          </div>
          <small>
            {timeFmt.format(new Date(tx.created))} · {tx.server_name ?? t("this computer")} ·
            {tn(tx.entries.length, "{n} item", "{n} items")} ·
            {tx.restored ? t("restored") : expires(tx)}
          </small>
          <small class="mono paths" title={tx.entries.map((e) => e.original).join("\n")}>
            {tx.entries.slice(0, 3).map((e) => e.original).join(", ")}{tx.entries.length > 3 ? ", …" : ""}
          </small>
        </div>
        {#if confirmDelete === tx.id}
          <div class="acts">
            <button class="pill ghost" onclick={() => (confirmDelete = null)}>{t("No")}</button>
            <button class="pill danger" disabled={busy === tx.id} onclick={() => remove(tx)}>{t("Delete permanently")}</button>
          </div>
        {:else}
          <div class="acts">
            {#if !tx.restored}
              <span class="hint">
                {#if offline}
                  {t("Connect to {name} first", { name: tx.server_name ?? "" })}
                {:else if added > 0}
                  {back > 0
                    ? t("Restore puts {back} replaced or deleted back and moves {added} added aside. Both can be undone.", { back, added })
                    : t("Restore moves the {added} added aside. That can be undone.", { added })}
                {:else}
                  {t("Put the items back where they were")}
                {/if}
              </span>
            {/if}
            <button
              class="pill restore"
              disabled={busy != null || offline || tx.restored}
              title={tx.restored
                ? t("Already restored")
                : offline
                  ? t("Connect to {name} first", { name: tx.server_name ?? "" })
                  : t("Put the items back where they were")}
              onclick={() => restore(tx)}
            >
              {#if busy === tx.id}<LoaderCircle size={14} class="spin" />{/if}
              {tx.restored ? t("Already restored") : t("Restore")}
            </button>
            <button
              class="ib"
              aria-label={t("Delete backup")}
              title={offline ? t("Connect to {name} first", { name: tx.server_name ?? "" }) : t("Delete backup")}
              disabled={busy != null || (offline && tx.entries.some((e) => e.stored_on === "remote"))}
              onclick={() => (confirmDelete = tx.id)}
            >
              <Trash2 size={15} />
            </button>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .view {
    height: 100%;
    overflow-y: auto;
    padding: 26px 28px 24px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 24px;
    flex: none;
  }
  h1 {
    font-size: 64px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.035em;
    line-height: 0.92;
    padding-bottom: 4px;
  }
  .id p {
    margin-top: 10px;
    max-width: 62ch;
    color: var(--ink2);
    font-size: 14px;
    line-height: 1.45;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 36px;
    padding: 0 18px;
    border-radius: 999px;
    background: var(--paper);
    font-weight: 700;
    white-space: nowrap;
    flex: none;
  }
  .pill:hover:not(:disabled) {
    background: var(--mist);
  }
  /* Restore brings the files back down: ink. */
  .pill.restore {
    height: 40px;
    padding: 0 24px;
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .pill.restore:hover:not(:disabled) {
    background: var(--inverse);
    opacity: 0.88;
  }
  .pill.restore:disabled {
    background: var(--mist2);
    color: var(--faint);
    cursor: not-allowed;
  }
  .pill.ghost {
    background: transparent;
    color: var(--ink2);
  }
  .pill.danger {
    background: var(--danger);
    color: var(--on-danger);
  }
  .pill.danger:hover:not(:disabled) {
    background: var(--danger-hover);
  }
  .err {
    padding: 10px 16px;
    border-radius: 999px;
    background: var(--danger-t);
    color: var(--danger);
    font-size: 12.5px;
    flex: none;
  }
  .card {
    background: var(--paper);
    border-radius: 24px;
    overflow: hidden;
    flex: none;
  }
  .empty {
    padding: 48px 20px;
    text-align: center;
    color: var(--lichen);
  }
  .tx {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 14px 20px;
    min-height: 73px;
  }
  .tx + .tx {
    border-top: 1px solid var(--mist2);
  }
  .tx.done .t,
  .tx.done .ic {
    opacity: 0.6;
  }
  .ic {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--mist2);
    color: var(--granite);
    display: grid;
    place-items: center;
    flex: none;
  }
  .t {
    flex: 1;
    min-width: 0;
  }
  .top {
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
  }
  .top b {
    font-weight: 800;
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .op {
    font-size: 12px;
    font-weight: 700;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--danger-t);
    color: var(--danger);
    flex: none;
  }
  .op.ov {
    background: var(--amber-t);
    color: var(--amber-ink);
  }
  .op.rs {
    background: var(--mist2);
    color: var(--ink2);
  }
  small {
    display: block;
    color: var(--lichen);
    font-size: 12px;
    margin-top: 3px;
  }
  .paths {
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    display: flex;
    gap: 10px;
    flex: none;
    align-items: center;
    max-width: 55%;
  }
  .hint {
    color: var(--ink2);
    font-size: 12px;
    text-align: right;
    line-height: 1.35;
    min-width: 0;
  }
  .ib {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--ink2);
    flex: none;
  }
  .ib:hover:not(:disabled) {
    background: var(--mist2);
    color: var(--granite);
  }
  .ib:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  @container main (max-width: 760px) {
    .view {
      padding: 18px 12px 12px;
    }
    h1 {
      font-size: 36px;
    }
    .head {
      flex-direction: column;
      align-items: flex-start;
      gap: 12px;
    }
    .hint {
      display: none;
    }
  }
</style>
