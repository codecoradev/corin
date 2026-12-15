<script lang="ts">
  import type { View } from '../ts/types';
  import { utekeServer } from '../ts/ipc';
  import { theme } from '../stores/theme.svelte';
  import { getConnectionsStore } from '../stores/connections.svelte';
  import { kbdCombo } from '../utils/platform';
  import {
    LayoutDashboard,
    Brain,
    FileText,
    Settings,
    PanelLeftClose,
    PanelLeftOpen,
    Plus,
    Sun,
    Moon,
    Database,
    Cloud,
    Server,
    ChevronUp,
  } from 'lucide-svelte';

  interface Props {
    activeView: View;
    collapsed: boolean;
    onnavigate: (view: View) => void;
    onnewmemory: () => void;
    oncollapse: () => void;
  }

  let { activeView, collapsed, onnavigate, onnewmemory, oncollapse }: Props = $props();

  // Backend quick-switch pill (issue #372). Lists connections; one click sets
  // the primary (which rebuilds the live backend and bumps the capabilities
  // epoch → active view refetches).
  const connectionsStore = getConnectionsStore();
  let switcherOpen = $state(false);
  let switching = $state<string | null>(null);

  async function switchBackend(id: string) {
    switching = id;
    try {
      await connectionsStore.setPrimary(id);
      switcherOpen = false;
    } catch (e) {
      console.error('switchBackend failed', e);
    } finally {
      switching = null;
    }
  }

  const primaryConn = $derived(connectionsStore.connections.find((c) => c.is_primary) ?? null);

  /** Host of a connection URL ('' when absent). */
  function hostOf(url: string): string {
    return url.replace(/^https?:\/\//, '').split(/[/:]/)[0];
  }

  function isLocalUrl(url: string): boolean {
    const host = hostOf(url);
    return (
      host === '127.0.0.1' ||
      host === 'localhost' ||
      host === '0.0.0.0' ||
      host === ''
    );
  }

  /** Managed uteke cloud — the vendor domain, not any user-hosted server. */
  function isCloudUrl(url: string): boolean {
    const host = hostOf(url);
    return host === 'uteke.app' || host.endsWith('.uteke.app');
  }

  function closeOnOutside(e: MouseEvent) {
    if (!switcherOpen) return;
    const t = e.target as HTMLElement;
    if (!t.closest('.backend-pill') && !t.closest('.backend-switcher')) switcherOpen = false;
  }

  // Uteke server status — always visible in the rail
  let serverOnline = $state(false);
  let serverChecking = $state(true);

  async function checkServer() {
    try {
      const status = await utekeServer.status();
      serverOnline = status.available;
    } catch {
      serverOnline = false;
    } finally {
      serverChecking = false;
    }
  }

  // Check on mount + periodically
  $effect(() => {
    checkServer();
    void connectionsStore.refresh(); // backend pill data
    const interval = setInterval(checkServer, 30_000);
    return () => clearInterval(interval);
  });

  // IA decision (owner, 2026-09-06): 3 primary destinations only.
  // - Namespaces -> workspace/filter chip (read-only) — #297
  // - Graph      -> exploration mode inside Memories — #298
  // - Rooms      -> grouping dimension in the Memories hub panel — #293
  // - Lifecycle  -> Settings > Maintenance — #290
  // Routes remain reachable via hash for deep links.
  const navItems: { view: View; label: string; icon: IconComp }[] = [
    { view: 'dashboard', label: 'Home', icon: LayoutDashboard },
    { view: 'memories', label: 'Memories', icon: Brain },
    { view: 'documents', label: 'Documents', icon: FileText },
  ];

  type IconComp = typeof LayoutDashboard;
  const iconSize = 18;
</script>

<svelte:window onclick={closeOnOutside} />

<aside class="sidebar" class:collapsed>
  <div class="sidebar-header" class:hidden={collapsed}>
    {#if !collapsed}
      <div class="logo">
        <img src="/corin-logo.png" alt="CorIn" class="logo-img" />
        <span class="logo-text">CorIn</span>
      </div>
    {/if}
    {#if collapsed}
      <button class="rail-btn new-memory-rail" onclick={onnewmemory} title={`New Memory (${kbdCombo('N')})`} aria-label="New Memory">
        <Plus size={18} strokeWidth={2.25} />
      </button>
    {:else}
      <button class="new-memory-btn" onclick={onnewmemory}>
        <Plus size={16} strokeWidth={2.5} />
        <span>New Memory</span>
        <kbd>{kbdCombo('N')}</kbd>
      </button>
    {/if}
  </div>

  <nav class="nav" aria-label="Primary">
    {#each navItems as item (item.view)}
      <button
        class="nav-item"
        class:active={activeView === item.view}
        onclick={() => onnavigate(item.view)}
        title={collapsed ? item.label : ''}
        aria-label={item.label}
      >
        <span class="nav-icon">
          <item.icon size={iconSize} strokeWidth={1.75} />
        </span>
        {#if !collapsed}
          <span class="nav-label">{item.label}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="nav-bottom">
    <!-- Backend pill (issue #372): single row for backend identity + health.
         Replaces the old server-status row (dedup with the collapsed dot) —
         health state lives on the dot, details on the tooltip. -->
    {#if primaryConn}
      {@const multiple = connectionsStore.connections.length > 1}
      <div class="backend-wrap">
        {#if switcherOpen && multiple}
          <div class="backend-switcher" role="menu" aria-label="Switch backend">
            {#each connectionsStore.connections as c (c.id)}
              <button
                class="backend-option"
                class:active={c.is_primary}
                role="menuitem"
                disabled={switching !== null}
                onclick={() => switchBackend(c.id)}
              >
                <span class="backend-pill-icon">
                  {#if isLocalUrl(c.url)}
                    <Database size={13} strokeWidth={1.75} />
                  {:else if isCloudUrl(c.url)}
                    <Cloud size={13} strokeWidth={1.75} />
                  {:else}
                    <Server size={13} strokeWidth={1.75} />
                  {/if}
                </span>
                <span class="backend-name">{c.name}</span>
                {#if c.is_primary}
                  <span class="backend-current">active</span>
                {:else if switching === c.id}
                  <span class="backend-current">switching…</span>
                {/if}
              </button>
            {/each}
          </div>
        {/if}
        <button
          class="backend-pill"
          onclick={() => multiple && (switcherOpen = !switcherOpen)}
          title={`Backend: ${primaryConn.name} · ${serverChecking ? 'checking' : serverOnline ? 'semantic search active' : 'uteke-serve offline'}`}
          aria-expanded={switcherOpen && multiple}
          aria-haspopup={multiple ? 'menu' : undefined}
        >
          <span class="backend-pill-icon">
            {#if isLocalUrl(primaryConn.url)}
              <Database size={14} strokeWidth={1.75} />
            {:else if isCloudUrl(primaryConn.url)}
              <Cloud size={14} strokeWidth={1.75} />
            {:else}
              <Server size={14} strokeWidth={1.75} />
            {/if}
          </span>
          {#if !collapsed}
            <span class="backend-pill-label">{primaryConn.name}</span>
            <span class="status-dot" class:online={serverOnline} title={serverChecking ? 'Checking…' : serverOnline ? 'Semantic search active' : 'uteke-serve offline'}></span>
            {#if multiple}
              <ChevronUp size={13} strokeWidth={2} />
            {/if}
          {:else}
            <span class="status-dot" class:online={serverOnline}></span>
          {/if}
        </button>
      </div>
    {/if}

    <button
      class="rail-btn"
      onclick={() => theme.toggle()}
      title={theme.current === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      aria-label="Toggle theme"
    >
      {#if theme.current === 'dark'}
        <span class="nav-icon"><Sun size={iconSize} strokeWidth={1.75} /></span>
      {:else}
        <span class="nav-icon"><Moon size={iconSize} strokeWidth={1.75} /></span>
      {/if}
      {#if !collapsed}
        <span class="rail-btn-label">{theme.current === 'dark' ? 'Light theme' : 'Dark theme'}</span>
      {/if}
    </button>

    <button
      class="nav-item"
      class:active={activeView === 'settings'}
      onclick={() => onnavigate('settings')}
      title={collapsed ? 'Settings' : ''}
      aria-label="Settings"
    >
      <span class="nav-icon">
        <Settings size={iconSize} strokeWidth={1.75} />
      </span>
      {#if !collapsed}
        <span class="nav-label">Settings</span>
      {/if}
    </button>

    <button class="rail-btn" onclick={oncollapse} title={collapsed ? `Expand (${kbdCombo('B')})` : `Collapse (${kbdCombo('B')})`} aria-label="Toggle sidebar">
      {#if collapsed}
        <span class="nav-icon"><PanelLeftOpen size={iconSize} strokeWidth={1.75} /></span>
      {:else}
        <span class="nav-icon"><PanelLeftClose size={iconSize} strokeWidth={1.75} /></span>
      {/if}
      {#if !collapsed}
        <span class="rail-btn-label">Collapse</span>
      {/if}
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: 240px;
    display: flex;
    flex-direction: column;
    background: var(--bg-secondary);
    border-right: 1px solid var(--border);
    transition: width 0.15s var(--ease-out);
    overflow: hidden;
    flex-shrink: 0;
  }

  .sidebar.collapsed { width: 56px; }

  .sidebar-header {
    padding: 14px 16px 4px;
  }
  .sidebar-header.hidden {
    padding: 12px 0 4px;
    display: flex;
    justify-content: center;
  }

  .logo { display: flex; align-items: center; gap: 8px; }
  .logo-img { width: 24px; height: 24px; }
  .logo-text { font-size: 0.95rem; font-weight: 700; color: var(--text-primary); white-space: nowrap; }

  /* Compact rail CTA — mirrors mockup A (teal tile, 2+ changes on hover) */
  .new-memory-rail {
    width: 36px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: opacity 0.15s var(--ease-out), transform 0.15s var(--ease-out);
  }
  .new-memory-rail:hover { opacity: 0.85; }
  .new-memory-rail:active { transform: scale(0.98); }

  .new-memory-btn {
    margin-top: 10px;
    width: 100%;
    padding: 8px 12px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--accent);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--radius-md);
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
    transition: opacity 0.15s var(--ease-out);
  }
  .new-memory-btn:hover { opacity: 0.85; }
  kbd {
    margin-left: auto;
    font-size: 0.7rem;
    padding: 1px 4px;
    border: 1px solid currentColor;
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    opacity: 0.75;
  }

  .nav { flex: 1; padding: 10px 8px; display: flex; flex-direction: column; gap: 2px; }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: transparent;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text-secondary);
    font-size: 0.9rem;
    cursor: pointer;
    transition: background 0.15s var(--ease-out), color 0.15s var(--ease-out);
    text-align: left;
    width: 100%;
  }
  .nav-item:hover { background: var(--bg-hover); color: var(--text-primary); }
  /* Active = 2+ visual changes (ui-standards): tint bg + accent color + icon fill accent + left indicator */
  .nav-item.active {
    background: var(--color-teal-bg);
    color: var(--accent);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .nav-item.active :global(svg) { stroke: var(--accent); }
  .nav-icon {
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .nav-label { white-space: nowrap; flex: 1; }

  .nav-bottom {
    padding: 8px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  /* ─── Backend quick-switch pill (issue #372) ─────────────────────── */
  .backend-wrap {
    position: relative;
    padding: 0 8px;
  }
  .backend-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 12px;
    border: none;
    border-radius: var(--radius-md, 8px);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 0.8rem;
  }
  .backend-pill:hover {
    background: var(--bg-active, var(--bg-hover));
    color: var(--text-primary);
  }
  .backend-pill-icon {
    display: inline-flex;
    flex-shrink: 0;
  }
  .backend-pill-label {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .backend-switcher {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 8px;
    right: 8px;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px;
    background: var(--bg-elevated, var(--base));
    border: 1px solid var(--border, var(--surface0));
    border-radius: var(--radius-md, 8px);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  }
  .backend-option {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 9px;
    border: none;
    border-radius: var(--radius-sm, 6px);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 0.78rem;
    text-align: left;
  }
  .backend-option:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .backend-option.active {
    color: var(--text-primary);
    font-weight: 600;
  }
  .backend-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .backend-current {
    font-size: 0.68rem;
    opacity: 0.65;
    flex-shrink: 0;
  }

  /* 20px column so the label lines up with .nav-icon labels (12+20+10). */
  .status-dot {
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .status-dot::before {
    content: '';
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
  }
  /* Online state via the class on the dot itself. */
  .status-dot.online::before {
    background: var(--green);
    animation: pulse 2s infinite;
  }
  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.4; }
  }

  /* Rail utility buttons (theme toggle, collapse) — same row grid as
     .nav-item so the whole footer is left-aligned on one icon column. */
  .rail-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 12px;
    background: transparent;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text-muted);
    cursor: pointer;
    transition: background 0.15s var(--ease-out), color 0.15s var(--ease-out);
    text-align: left;
  }
  .rail-btn:hover { background: var(--bg-hover); color: var(--text-secondary); }
  .rail-btn-label { font-size: 0.8rem; white-space: nowrap; }

  /* Rail tiles (collapsed): uniform 36px rounded squares on radius-lg so
     every control reads as the same soft tile. The active view keeps the
     teal tint + accent icon but swaps the wide-mode left bar for a soft
     shadow — on a 36px tile the inset bar read as a harsh border. The
     backend pill joins the tile system so it matches (its inner dot takes
     the 20px icon column). */
  .sidebar.collapsed .nav-item,
  .sidebar.collapsed .rail-btn,
  .sidebar.collapsed .backend-pill {
    justify-content: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border-radius: var(--radius-lg);
  }
  .sidebar.collapsed .nav-item.active {
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.14);
  }
  .sidebar.collapsed .nav { padding: 10px 8px; align-items: center; }
  .sidebar.collapsed .nav-bottom { padding: 8px 8px; align-items: center; }
</style>
