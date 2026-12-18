<script lang="ts">
  import { tabs, type Tab } from "$lib/tabs.svelte";
  import { t } from "$lib/i18n.svelte";

  let { tab }: { tab: Tab } = $props();

  /** The pane whose selection the action names: the one touched last, else the other if it has one. */
  const side = $derived.by(() => {
    const { local, remote, last } = tab.selection;
    const mine = last === "local" ? local : remote;
    if (mine.length) return last;
    if (local.length) return "local";
    return remote.length ? "remote" : null;
  });
  const paths = $derived(side ? tab.selection[side] : []);
  const upload = $derived(side === "local");

  const base = (p: string) => p.replace(/\/+$/, "").split("/").pop() || p;
  const subject = $derived(paths.length === 1 ? base(paths[0]) : "");
  const label = $derived(
    upload
      ? paths.length === 1
        ? t("Upload {name}", { name: subject })
        : t("Upload {n} items", { n: paths.length })
      : paths.length === 1
        ? t("Download {name}", { name: subject })
        : t("Download {n} items", { n: paths.length }),
  );
  /** Where it goes: the other pane's folder; this computer's home shows as ~. */
  const dest = $derived.by(() => {
    if (upload) return tab.remotePath;
    const home = tabs.localHome;
    return home && (tab.localPath === home || tab.localPath.startsWith(home + "/")) ? "~" + tab.localPath.slice(home.length) : tab.localPath;
  });
</script>

{#if tab.view === "files" && tab.hasFiles && tab.filesMode === "compare"}
  {@const down = tab.comparePending.download}
  {@const up = tab.comparePending.upload}
  {#if down.length}
    <button class="pill" onclick={() => tabs.send(tab, "download", [...down])}>
      <span class="txt">{t("Download {n} from server", { n: down.length })}</span>
    </button>
  {/if}
  {#if up.length}
    <button class="pill up" onclick={() => tabs.send(tab, "upload", [...up])}>
      <span class="txt">{t("Upload {n} newer items", { n: up.length })}</span>
    </button>
  {/if}
{:else if tab.view === "files" && tab.hasFiles && side && paths.length}
  <span class="into" title={dest}>{t("into {path}", { path: dest })}</span>
  <button class="pill" class:up={upload} title={label} onclick={() => tabs.send(tab, upload ? "upload" : "download", [...paths])}>
    <span class="txt">{label}</span>
  </button>
{/if}

<style>
  .into {
    color: var(--lichen);
    font-size: 13.5px;
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pill {
    height: 40px;
    padding: 0 22px;
    border-radius: 999px;
    background: var(--inverse);
    color: var(--on-inverse);
    font-weight: 700;
    max-width: 340px;
    white-space: nowrap;
  }
  .pill.up {
    background: var(--accent);
    color: var(--on-accent);
  }
  .pill:hover {
    opacity: 0.9;
  }
  .txt {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
