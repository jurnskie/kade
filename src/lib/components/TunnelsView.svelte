<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { Plus, Pencil, Trash2, Copy, Check, ArrowRight, TriangleAlert, Laptop, Server } from "@lucide/svelte";
  import { api, errorMessage, type ServerProfile, type Tunnel, type TunnelState } from "$lib/api";
  import { t, tn } from "$lib/i18n.svelte";
  import { store } from "$lib/store.svelte";
  import Prompt from "./Prompt.svelte";

  let {
    sessionId,
    server,
    onsave,
    onerror,
  }: {
    sessionId: string;
    server: ServerProfile;
    /** Save the profile with changed tunnels; resolves to the saved profile. */
    onsave: (profile: ServerProfile) => Promise<ServerProfile | null>;
    onerror: (e: unknown) => void;
  } = $props();

  const PRESETS = [
    { name: "MySQL", port: 3306 },
    { name: "PostgreSQL", port: 5432 },
    { name: "Redis", port: 6379 },
    { name: "Web (8080)", port: 8080 },
  ];

  let running = $state<Record<string, TunnelState>>({});
  let busy = $state<string | null>(null);
  /** Ports stay empty (null) until typed in. */
  type TunnelForm = Omit<Tunnel, "local_port" | "remote_port"> & { local_port: number | null; remote_port: number | null };
  let form = $state<TunnelForm | null>(null);
  let formError = $state<string | null>(null);
  let copied = $state<string | null>(null);
  /** The tunnel waiting for the user to confirm its deletion. */
  let deleting = $state<Tunnel | null>(null);

  const tunnels = $derived(server.tunnels ?? []);

  async function refresh() {
    const list = await api.tunnelsList(sessionId);
    running = Object.fromEntries(list.map((s) => [s.tunnel_id, s]));
  }

  onMount(() => {
    refresh().catch(onerror);
    const off = listen<string>("tunnels-changed", ({ payload }) => {
      if (payload === sessionId) refresh().catch(() => {});
    });
    return () => void off.then((f) => f());
  });

  async function toggle(tun: Tunnel) {
    busy = tun.id;
    try {
      if (running[tun.id]) await api.tunnelStop(sessionId, tun.id);
      else await api.tunnelStart(sessionId, tun.id);
      await refresh();
    } catch (e) {
      onerror(e);
    } finally {
      busy = null;
    }
  }

  /** First free local port at or above `port` among this connection's tunnels. */
  function freePort(port: number, except?: string) {
    const taken = new Set(tunnels.filter((x) => x.id !== except).map((x) => x.local_port));
    while (taken.has(port)) port++;
    return port;
  }

  function startNew(preset?: { name: string; port: number }) {
    formError = null;
    form = {
      id: "",
      name: preset?.name ?? "",
      local_port: preset ? freePort(preset.port) : null,
      remote_host: "127.0.0.1",
      remote_port: preset?.port ?? null,
      auto_start: false,
    };
  }

  /** The profile as stored now; saving from the tab's copy would undo changes synced in meanwhile. */
  function currentProfile(): ServerProfile {
    const current = store.servers.find((s) => s.id === server.id);
    if (!current) throw { kind: "other", message: t("This connection no longer exists, so the tunnels can't be saved.") };
    return $state.snapshot(current);
  }

  async function saveForm() {
    if (!form) return;
    formError = null;
    const snap = $state.snapshot(form);
    const f: Tunnel = { ...snap, local_port: snap.local_port ?? 0, remote_port: snap.remote_port ?? 0 };
    try {
      const profile = currentProfile();
      const existing = profile.tunnels ?? [];
      const list = f.id ? existing.map((x) => (x.id === f.id ? f : x)) : [...existing, f];
      const saved = await onsave({ ...profile, tunnels: list });
      if (!saved) return;
      // A running tunnel picks up new ports after a restart.
      if (f.id && running[f.id]) {
        await api.tunnelStop(sessionId, f.id);
        await api.tunnelStart(sessionId, f.id).catch(onerror);
        await refresh();
      }
      form = null;
    } catch (e) {
      formError = errorMessage(e);
    }
  }

  async function remove(tun: Tunnel) {
    deleting = null;
    try {
      const profile = currentProfile();
      if (running[tun.id]) await api.tunnelStop(sessionId, tun.id);
      await onsave({ ...profile, tunnels: (profile.tunnels ?? []).filter((x) => x.id !== tun.id) });
      await refresh();
    } catch (e) {
      onerror(e);
    }
  }

  function label(tun: Tunnel) {
    return tun.name || `${tun.remote_host}:${tun.remote_port}`;
  }

  async function copy(tun: Tunnel) {
    await navigator.clipboard.writeText(`127.0.0.1:${tun.local_port}`).catch(() => {});
    copied = tun.id;
    setTimeout(() => (copied = null), 1500);
  }

  function statusText(tun: Tunnel) {
    const s = running[tun.id];
    if (!s) return t("Off");
    if (s.open > 0) return tn(s.open, "{n} connection", "{n} connections");
    return t("Listening");
  }

  const portOk = (p: number | null): p is number => p != null && Number.isInteger(p) && p >= 1 && p <= 65535;
  const formValid = $derived(!!form && portOk(form.local_port) && portOk(form.remote_port) && form.remote_host.trim() !== "");
</script>

<section class="tunnels">
  <div class="intro">
    <p>{t("Reach services on or behind {name} as if they ran on this computer.", { name: server.name })}</p>
    {#if tunnels.length && !form}
      <button class="add" onclick={() => startNew()}>{t("Add tunnel")}</button>
    {/if}
  </div>

  {#if tunnels.length}
    <div class="card" role="table" aria-label={t("Tunnels")}>
      <div class="cols head" role="row">
        <span role="columnheader">{t("Name")}</span>
        <span class="route" role="columnheader">
          <b><Laptop size={14} />{t("This Mac")}</b><ArrowRight size={13} /><b><Server size={14} />{server.name}</b>
        </span>
        <span role="columnheader">{t("Status")}</span>
        <span role="columnheader">{t("On")}</span>
        <span></span>
      </div>
      {#each tunnels as tun (tun.id)}
        {@const on = !!running[tun.id]}
        <div class="cols row" role="row">
          <div class="nm" role="cell">
            <b title={label(tun)}>{label(tun)}</b>
            {#if tun.auto_start}<small>{t("Starts on connect")}</small>{/if}
          </div>
          <span class="route" role="cell">
            <span class="end"><Laptop size={15} />127.0.0.1:{tun.local_port}</span><ArrowRight size={14} />
            <span class="end"><Server size={15} />{tun.remote_host}:{tun.remote_port}</span>
          </span>
          <span class="st" class:live={on} role="cell"><i></i>{statusText(tun)}</span>
          <span role="cell">
            <button
              class="switch"
              class:on
              role="switch"
              aria-checked={on}
              aria-label={on ? t("Stop tunnel") : t("Start tunnel")}
              disabled={busy === tun.id}
              onclick={() => toggle(tun)}
            ><span></span></button>
          </span>
          <span class="acts" role="cell">
            <button class="ib" title={t("Copy address")} aria-label={t("Copy address")} onclick={() => copy(tun)}>
              {#if copied === tun.id}<Check size={15} color="var(--online)" />{:else}<Copy size={15} />{/if}
            </button>
            <button class="ib" title={t("Edit")} aria-label={t("Edit")} onclick={() => ((formError = null), (form = { ...tun }))}><Pencil size={15} /></button>
            <button class="ib" title={t("Delete")} aria-label={t("Delete")} onclick={() => (deleting = tun)}><Trash2 size={15} /></button>
          </span>
        </div>
      {/each}
    </div>
  {:else if !form}
    <div class="card empty">
      <p>{t("No tunnels yet. Forward a port on the server to this computer, for a database client or an admin page that only listens locally.")}</p>
      <div class="presets">
        {#each PRESETS as p (p.port)}
          <button class="pill" onclick={() => startNew(p)}><Plus size={14} />{p.name}</button>
        {/each}
        <button class="pill ghost" onclick={() => startNew()}>{t("Other…")}</button>
      </div>
    </div>
  {/if}

  {#if form}
    <form class="card form" onsubmit={(e) => (e.preventDefault(), saveForm())}>
      <div class="fields">
        <label class="f name">
          <span>{t("Name")}</span>
          <input bind:value={form.name} placeholder={t("e.g. MySQL")} />
        </label>
        <label class="f">
          <span>{t("Local port")}</span>
          <input type="number" min="1" max="65535" placeholder="3307" bind:value={form.local_port} />
        </label>
        <span class="arrow"><ArrowRight size={16} color="var(--lichen)" /></span>
        <label class="f host">
          <span>{t("Host (from the server)")}</span>
          <input class="mono" bind:value={form.remote_host} spellcheck="false" />
        </label>
        <label class="f">
          <span>{t("Port")}</span>
          <input type="number" min="1" max="65535" placeholder="3306" bind:value={form.remote_port} />
        </label>
      </div>
      <label class="check"><input type="checkbox" bind:checked={form.auto_start} />{t("Start automatically when connecting")}</label>
      {#if form.local_port != null && form.local_port > 0 && form.local_port < 1024}
        <p class="hint">{t("Ports below 1024 usually need administrator rights; pick 1024 or higher.")}</p>
      {/if}
      {#if formError}<p class="err">{formError}</p>{/if}
      <div class="actions">
        <button type="button" class="pill ghost" onclick={() => (form = null)}>{t("Cancel")}</button>
        <button type="submit" class="pill ink" disabled={!formValid}>{form.id ? t("Save") : t("Add tunnel")}</button>
      </div>
    </form>
  {/if}
</section>

{#if deleting}
  {@const tun = deleting}
  <Prompt icon={TriangleAlert} color="var(--danger)" title={t("Delete tunnel “{name}”?", { name: label(tun) })} onclose={() => (deleting = null)}>
    {#snippet message()}
      {t("The tunnel is removed from this connection.")}
    {/snippet}
    {#snippet actions()}
      <button class="btn ghost" onclick={() => (deleting = null)}>{t("Cancel")}</button>
      <button class="btn pri del" onclick={() => remove(tun)}>{t("Delete")}</button>
    {/snippet}
  </Prompt>
{/if}

<style>
  .btn.del {
    background: var(--danger);
    border-color: var(--danger);
  }
  .tunnels {
    flex: 1;
    overflow-y: auto;
    padding: 0 28px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .intro {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 40px;
  }
  .intro p {
    color: var(--ink2);
    font-size: 13.5px;
  }
  .add,
  .pill.ink {
    height: 40px;
    padding: 0 22px;
    border-radius: 999px;
    background: var(--inverse);
    color: var(--on-inverse);
    font-weight: 700;
    flex: none;
  }
  .add:hover,
  .pill.ink:hover:not(:disabled) {
    opacity: 0.88;
  }
  .pill.ink:disabled {
    background: var(--mist2);
    color: var(--faint);
    cursor: not-allowed;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    padding: 0 18px;
    border-radius: 999px;
    background: var(--mist2);
    font-weight: 700;
    white-space: nowrap;
  }
  .pill:hover {
    background: var(--mist);
  }
  .pill.ghost {
    background: transparent;
    color: var(--ink2);
  }
  .pill.ink {
    height: 40px;
  }
  .card {
    background: var(--paper);
    border-radius: 24px;
    overflow: hidden;
    flex: none;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 2fr) 150px 56px 120px;
    align-items: center;
    gap: 16px;
    padding: 0 20px;
  }
  .head {
    height: 56px;
    color: var(--lichen);
    font-size: 12.5px;
    font-weight: 600;
    border-bottom: 1px solid var(--mist2);
  }
  .head b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--granite);
    font-weight: 700;
  }
  .row {
    min-height: 66px;
    padding-top: 10px;
    padding-bottom: 10px;
  }
  .row + .row {
    border-top: 1px solid var(--mist2);
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 19px;
    font-weight: 850;
    font-stretch: 80%;
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm small {
    display: block;
    color: var(--lichen);
    font-size: 12px;
  }
  .route {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    color: var(--lichen);
  }
  .end {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--granite);
    font-weight: 700;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-weight: 700;
    color: var(--lichen);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .st i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1.5px solid currentColor;
    flex: none;
  }
  .st.live {
    color: var(--online);
  }
  .st.live i {
    background: var(--online);
    border-color: var(--online);
  }
  .acts {
    display: flex;
    gap: 6px;
    justify-content: flex-end;
  }
  .ib {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--mist2);
    color: var(--ink2);
    display: grid;
    place-items: center;
    flex: none;
  }
  .ib:hover {
    background: var(--mist);
    color: var(--granite);
  }
  .switch {
    width: 40px;
    height: 24px;
    border-radius: 999px;
    background: var(--mist);
    position: relative;
    flex: none;
    display: block;
    transition: background 0.15s;
  }
  .switch span {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--paper);
    box-shadow: var(--shadow-sm);
    transition: transform 0.15s;
  }
  .switch.on {
    background: var(--inverse);
  }
  .switch.on span {
    transform: translateX(16px);
    background: var(--on-inverse);
  }
  .switch:disabled {
    opacity: 0.6;
  }
  .empty {
    padding: 28px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    align-items: flex-start;
  }
  .empty p {
    color: var(--ink2);
    max-width: 560px;
    line-height: 1.5;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .form {
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px;
  }
  .f {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 110px;
  }
  .f.name {
    flex: 1 1 100%;
    width: auto;
  }
  .f.host {
    flex: 1;
    min-width: 140px;
  }
  .f span {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink2);
  }
  .arrow {
    height: 40px;
    display: grid;
    place-items: center;
  }
  input:not([type="checkbox"]) {
    height: 40px;
    border: 1px solid transparent;
    border-radius: 999px;
    padding: 0 16px;
    background: var(--mist2);
    outline: 0;
    width: 100%;
  }
  input:not([type="checkbox"]):focus {
    border-color: var(--pine);
    box-shadow: 0 0 0 3px var(--pine-t);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink2);
  }
  .check input {
    accent-color: var(--inverse);
  }
  .hint {
    font-size: 12px;
    color: var(--amber-ink);
  }
  .err {
    font-size: 12.5px;
    color: var(--danger);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  @container main (max-width: 900px) {
    .cols {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr) 56px 112px;
    }
    .cols > :nth-child(3) {
      display: none;
    }
  }
  @container main (max-width: 760px) {
    .tunnels {
      padding: 0 12px 12px;
    }
    .intro p {
      display: none;
    }
    .cols {
      grid-template-columns: minmax(0, 1fr) 56px 112px;
    }
    .cols > :nth-child(2) {
      display: none;
    }
  }
</style>
