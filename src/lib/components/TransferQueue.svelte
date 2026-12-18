<script lang="ts">
  import { ArrowUp, ArrowDown, ArrowUpDown, Pause, Play, X, CircleCheck, TriangleAlert, Ban, ChevronDown, ChevronUp, ArchiveRestore, LoaderCircle, FolderSync } from "@lucide/svelte";
  import { api, type Progress } from "$lib/api";
  import { formatSize } from "$lib/format";
  import { transfers, isFinished, canPause } from "$lib/transfers.svelte";
  import { t } from "$lib/i18n.svelte";
  import { tick } from "svelte";
  import Modal from "./Modal.svelte";

  let {
    sessionId,
    onrestore,
    onerror,
  }: { sessionId: string; onrestore: (backupId: string) => void; onerror: (e: unknown) => void } = $props();

  let open = $state(true);
  const jobs = $derived(transfers.jobs.filter((j) => j.session_id === sessionId));
  const active = $derived(jobs.filter((j) => !isFinished(j)));
  const pausable = $derived(active.filter(canPause));
  const totals = $derived({
    files: active.reduce((n, j) => n + j.files_total, 0),
    bytes: active.reduce((n, j) => n + j.bytes_total, 0),
  });

  let confirming = $state<Progress | null>(null);
  let listEl = $state<HTMLDivElement>();

  // Rows stay where they are (oldest first, new jobs at the end), so a click aimed at one
  // row can't land on another. The list only follows new jobs while nobody is pointing at it.
  let seen = 0;
  $effect(() => {
    const n = jobs.length;
    if (n > seen && listEl && !listEl.matches(":hover")) tick().then(() => listEl?.scrollTo({ top: listEl.scrollHeight }));
    seen = n;
  });

  const norm = (p: string) => p.replace(/\/+$/, "");
  const overlaps = (a: string, b: string) => {
    [a, b] = [norm(a), norm(b)];
    return a === b || a.startsWith(b + "/") || b.startsWith(a + "/");
  };
  /** The unfinished job (if any) writing to the same place a restore of `j` would touch. */
  const running = (j: Progress) => active.find((a) => a.id !== j.id && overlaps(a.dest, j.dest));

  function askRestore(j: Progress) {
    if (!running(j)) confirming = j;
  }

  function confirmRestore() {
    const id = confirming?.backup_id;
    confirming = null;
    if (id) onrestore(id);
  }

  function pct(j: Progress) {
    if (j.state === "done") return 100;
    return j.bytes_total ? Math.min(100, (j.bytes_done / j.bytes_total) * 100) : 0;
  }

  function eta(j: Progress) {
    if (!j.speed || !j.bytes_total) return "";
    const s = Math.round((j.bytes_total - j.bytes_done) / j.speed);
    return s < 60 ? t("{s} s left", { s }) : t("{m} min left", { m: Math.round(s / 60) });
  }

  function stateLabel(j: Progress) {
    switch (j.state) {
      case "queued":
        return t("queued");
      case "scanning":
        return t("scanning…");
      case "paused":
        return t("paused");
      case "done":
        return j.skipped ? t("done · {n} skipped", { n: j.skipped }) : t("done");
      case "failed":
        return t("failed");
      case "cancelled":
        return t("cancelled");
      default:
        return eta(j);
    }
  }

  const act = (p: Promise<unknown>) => p.catch(onerror);
</script>

{#if jobs.length}
  <div class="q">
    <div class="qh">
      <ArrowUpDown size={16} />
      <b>{t("Transfers")}</b>
      <span class="meta">
        {#if active.length}{t("{n} active · {files} files · {size}", { n: active.length, files: totals.files, size: formatSize(totals.bytes) })}{:else}{t("all done")}{/if}
      </span>
      <div class="r">
        {#if pausable.length}
          <button class="lnk" onclick={() => pausable.forEach((j) => act(api.transferPause(j.id, j.state !== "paused")))}>
            {pausable.every((j) => j.state === "paused") ? t("Resume all") : t("Pause all")}
          </button>
        {/if}
        {#if jobs.length > active.length}
          <button class="lnk" onclick={() => transfers.clearFinished()}>{t("Clear finished")}</button>
        {/if}
        <button class="ic" aria-label={open ? t("Collapse") : t("Expand")} onclick={() => (open = !open)}>
          {#if open}<ChevronDown size={16} />{:else}<ChevronUp size={16} />{/if}
        </button>
      </div>
    </div>
    {#if open}
      <div class="list" bind:this={listEl}>
        {#each jobs as j (j.id)}
          <div class="qr" class:fail={j.state === "failed"}>
            <span class="dir">
              {#if j.state === "done"}<CircleCheck size={16} color="var(--ink2)" />
              {:else if j.state === "failed"}<TriangleAlert size={16} color="var(--danger)" />
              {:else if j.state === "cancelled"}<Ban size={16} color="var(--lichen)" />
              {:else if j.state === "scanning" || j.state === "queued"}<LoaderCircle size={16} class="spin" color="var(--lichen)" />
              {:else if j.kind === "sync"}<FolderSync size={16} color={j.direction === "upload" ? "var(--accent)" : "var(--granite)"} />
              {:else if j.direction === "upload"}<ArrowUp size={16} color="var(--accent)" />
              {:else}<ArrowDown size={16} color="var(--granite)" />{/if}
            </span>
            <div class="nm">
              <b>{j.name}</b>
              <small class="mono" class:warn={!j.error && j.warning} title={j.error ?? j.warning ?? j.dest}>
                {#if j.error}{j.error}{:else if j.warning}{j.warning}{:else}{j.direction === "upload" ? "→" : "←"} {j.dest}{/if}
              </small>
            </div>
            <div class="track"><i style:width="{pct(j)}%" class:up={j.direction === "upload"} class:dim={isFinished(j)}></i></div>
            <div class="num mono">
              {#if j.state === "running"}{formatSize(j.speed)}/s{:else}{formatSize(j.bytes_done)}{/if}
            </div>
            <div class="st">{stateLabel(j)}</div>
            <div class="acts">
              {#if !isFinished(j)}
                {#if canPause(j)}
                  <button class="ic" title={j.state === "paused" ? t("Resume") : t("Pause")} onclick={() => act(api.transferPause(j.id, j.state !== "paused"))}>
                    {#if j.state === "paused"}<Play size={15} />{:else}<Pause size={15} />{/if}
                  </button>
                {/if}
                <button class="ic" title={t("Cancel")} onclick={() => act(api.transferCancel(j.id))}><X size={15} /></button>
              {:else if j.backup_id}
                {@const busy = running(j)}
                <button
                  class="ic"
                  aria-disabled={busy ? "true" : undefined}
                  title={busy
                    ? t("A transfer to {dest} is still running. Restore once it has finished.", { dest: busy.dest })
                    : j.kind === "sync"
                      ? t("Restore files replaced or deleted by the sync")
                      : t("Restore overwritten files")}
                  onclick={() => askRestore(j)}
                >
                  <ArchiveRestore size={15} />
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if confirming}
  <Modal width={460} radius={24} pad="26px 28px 22px" gap={12} onclose={() => (confirming = null)}>
    <h3>{t("Restore files?")}</h3>
    <p>
      {#if confirming.kind === "sync"}
        {t("Restore puts the files that the sync of {name} replaced or deleted back in {dest}, and moves the files it added aside. You can undo this from Backups.", { name: confirming.name, dest: confirming.dest })}
      {:else}
        {t("Restore puts the files that {name} overwrote in {dest} back. You can undo this from Backups.", { name: confirming.name, dest: confirming.dest })}
      {/if}
    </p>
    <div class="ca">
      <button class="pill ghost" onclick={() => (confirming = null)}>{t("Cancel")}</button>
      <button class="pill ink" onclick={confirmRestore}>{t("Restore")}</button>
    </div>
  </Modal>
{/if}

<style>
  .q {
    margin: 0 28px 24px;
    background: var(--paper);
    border-radius: 24px;
    flex: none;
    overflow: hidden;
    container: queue / inline-size;
  }
  .qh {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 18px 12px 20px;
  }
  .qh b {
    font-weight: 850;
    font-stretch: 80%;
    font-size: 17px;
    letter-spacing: -0.01em;
  }
  .meta {
    color: var(--lichen);
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .r {
    margin-left: auto;
    display: flex;
    gap: 14px;
    align-items: center;
    color: var(--ink2);
    font-size: 12.5px;
    flex: none;
  }
  .lnk {
    font-weight: 700;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .lnk:hover {
    color: var(--granite);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--ink2);
  }
  .ic:hover {
    background: var(--mist2);
  }
  .ic[aria-disabled="true"] {
    opacity: 0.35;
    cursor: not-allowed;
  }
  .ic[aria-disabled="true"]:hover {
    background: none;
  }
  h3 {
    font-size: 22px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.02em;
  }
  p {
    color: var(--ink2);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .ca {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  .pill {
    height: 38px;
    padding: 0 20px;
    border-radius: 999px;
    font-weight: 700;
    white-space: nowrap;
  }
  .pill.ink {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .pill.ink:hover {
    opacity: 0.88;
  }
  .pill.ghost {
    color: var(--ink2);
  }
  .pill.ghost:hover {
    background: var(--mist2);
  }
  .list {
    max-height: 190px;
    overflow-y: auto;
    border-top: 1px solid var(--mist2);
  }
  .qr {
    display: grid;
    grid-template-columns: 22px minmax(0, 1.3fr) minmax(60px, 1.4fr) 84px 110px 62px;
    align-items: center;
    gap: 12px;
    padding: 8px 18px 8px 20px;
    font-size: 12.5px;
  }
  .qr + .qr {
    border-top: 1px solid var(--mist2);
  }
  .dir {
    display: grid;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    font-weight: 700;
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm small {
    display: block;
    color: var(--lichen);
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .qr.fail .nm small {
    color: var(--danger);
  }
  .nm small.warn {
    color: var(--amber-ink);
  }
  .track {
    height: 6px;
    border-radius: 999px;
    background: var(--mist2);
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    background: var(--inverse);
    border-radius: 999px;
    transition: width 0.15s linear;
  }
  /* Going up to the server is the accent; coming down is ink. */
  .track i.up {
    background: var(--accent);
  }
  .track i.dim {
    opacity: 0.35;
  }
  .num {
    font-size: 12px;
    color: var(--ink2);
    text-align: right;
  }
  .st {
    font-size: 12px;
    color: var(--lichen);
    text-align: right;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    display: flex;
    gap: 2px;
    justify-content: flex-end;
  }
  @container queue (max-width: 620px) {
    .qr {
      grid-template-columns: 22px minmax(0, 1fr) 70px 62px;
    }
    .track,
    .num {
      display: none;
    }
  }
  @container main (max-width: 760px) {
    .q {
      margin: 0 12px 12px;
    }
  }
</style>
