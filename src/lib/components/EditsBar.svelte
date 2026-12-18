<script lang="ts">
  import { FilePen, X, LoaderCircle, CircleCheck, TriangleAlert, Upload, Download, ExternalLink } from "@lucide/svelte";
  import { api, type EditInfo } from "$lib/api";
  import { edits } from "$lib/edits.svelte";
  import { locale, t } from "$lib/i18n.svelte";

  let { sessionId, onerror }: { sessionId: string; onerror: (e: unknown) => void } = $props();

  const mine = $derived(edits.items.filter((e) => e.session_id === sessionId));
  const timeFmt = $derived(new Intl.DateTimeFormat(locale(), { hour: "2-digit", minute: "2-digit", second: "2-digit" }));

  function status(e: EditInfo) {
    switch (e.state) {
      case "uploading":
        return t("uploading…");
      case "uploaded":
        return t("saved to server · {time}", { time: timeFmt.format(new Date(e.at)) });
      case "conflict":
        return e.message ?? t("conflict");
      case "error":
        return e.message ?? t("error");
      default:
        return e.message ?? (e.uploads ? t("saved {n}×", { n: e.uploads }) : t("watching · save in your editor"));
    }
  }

  const act = (p: Promise<unknown>) => p.catch(onerror);
</script>

{#if mine.length}
  <div class="bar">
    {#each mine as e (e.id)}
      <div class="ed" class:conflict={e.state === "conflict"} class:error={e.state === "error"} title={e.remote_path}>
        <span class="ic">
          {#if e.state === "uploading"}<LoaderCircle size={15} class="spin" color="var(--ink2)" />
          {:else if e.state === "uploaded"}<CircleCheck size={15} color="var(--granite)" />
          {:else if e.state === "conflict" || e.state === "error"}<TriangleAlert size={15} color="currentColor" />
          {:else}<FilePen size={15} color="var(--ink2)" />{/if}
        </span>
        <span class="t"><b>{e.name}</b><small>{status(e)}</small></span>
        {#if e.state === "conflict"}
          <button class="pill up" onclick={() => act(api.editForce(e.id))}><Upload size={13} />{t("Upload anyway")}</button>
          <button class="pill down" onclick={() => act(api.editReload(e.id))}><Download size={13} />{t("Get server version")}</button>
        {:else}
          <button class="ic-btn" title={t("Open in editor again")} aria-label={t("Open in editor again")} onclick={() => act(api.editOpen(e.session_id, e.remote_path))}>
            <ExternalLink size={14} />
          </button>
        {/if}
        <button class="ic-btn" title={t("Stop watching")} aria-label={t("Stop watching")} onclick={() => act(edits.stop(e.id))}><X size={14} /></button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 0 28px 12px;
  }
  .ed {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    max-width: 100%;
    padding: 7px 8px 7px 16px;
    border-radius: 999px;
    background: var(--paper);
  }
  .ed.conflict {
    background: var(--amber-t);
    color: var(--amber-ink);
  }
  .ed.error {
    background: var(--danger-t);
    color: var(--danger);
  }
  .ic {
    display: grid;
    flex: none;
  }
  .t {
    min-width: 0;
  }
  .t b {
    display: block;
    font-weight: 700;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t small {
    display: block;
    font-size: 11.5px;
    color: var(--lichen);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .conflict .t small,
  .error .t small {
    color: inherit;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 14px;
    border-radius: 999px;
    font-size: 12.5px;
    font-weight: 700;
    white-space: nowrap;
    flex: none;
  }
  /* Uploading is the accent; getting the server's version comes down, so it is ink. */
  .pill.up {
    background: var(--accent);
    color: var(--on-accent);
  }
  .pill.up:hover {
    background: var(--accent-hover);
  }
  .pill.down {
    background: var(--inverse);
    color: var(--on-inverse);
  }
  .pill.down:hover {
    opacity: 0.88;
  }
  .ic-btn {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: inherit;
    opacity: 0.7;
    flex: none;
  }
  .ic-btn:hover {
    opacity: 1;
    background: color-mix(in srgb, currentColor 14%, transparent);
  }
  @container main (max-width: 760px) {
    .bar {
      padding: 0 12px 10px;
    }
  }
</style>
