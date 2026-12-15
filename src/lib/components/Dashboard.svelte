<script lang="ts">
  import { Spinner } from '@codecora/ui';
  import { system, memory as memoryApi, utekeServer } from '../ts/ipc';
  import { getStats, getNamespaces } from '../stores/cache.svelte';
  import ActivityTimeline from './ActivityTimeline.svelte';
  import { isWebMode } from '../ts/transport';
  import { authorClass } from '../utils/author';
  import { relativeTime } from '../utils/format';
  import { User, Bot, Pin } from 'lucide-svelte';
  import type {
    StatsResponse,
    MemoryEntry,
  } from '../ts/types';
  import { kbdCombo } from '../utils/platform';

  interface Props {
    namespace: string | null;
    onmemoryclick: (id: string) => void;
    onquicksearch: (query: string) => void;
    onnewmemory: () => void;
  }

  let { namespace, onmemoryclick, onquicksearch, onnewmemory }: Props = $props();

  // ─── Uteke stats + recent memories ─────────────────────────────────
  let stats = $state<StatsResponse | null>(null);
  // Heatmap collapsed by default — the overview card stays compact; the
  // boxes are one "Show activity heatmap" click away.
  let showHeatmap = $state(false);
  let recent = $state<MemoryEntry[]>([]);
  let activity = $state<MemoryEntry[]>([]);
  let searchQuery = $state('');
  let loading = $state(true);
  let serverOnline = $state(false);
  let namespacesList = $state<string[]>([]);

  async function loadData() {
    loading = true;
    try {
      const [s, status, nss] = await Promise.all([
        getStats(),
        utekeServer.status().catch(() => ({ available: false })),
        getNamespaces().catch(() => [] as string[]),
      ]);
      namespacesList = nss;
      stats = s;
      serverOnline = status.available;

      if (serverOnline) {
        recent = await utekeServer
          .recent({ namespace, limit: 10 })
          .catch(() => []);
        activity = await utekeServer
          .recent({ namespace, limit: 500 })
          .catch(() => []);
      } else if (namespace) {
        recent = await memoryApi
          .list({ namespace, limit: 10 })
          .catch(() => []);
        activity = await memoryApi
          .list({ namespace, limit: 500 })
          .catch(() => []);
      } else {
        recent = await memoryApi.list({ limit: 10 }).catch(() => []);
        activity = await memoryApi.list({ limit: 500 }).catch(() => []);
      }
    } catch {
      // store not initialized yet
    } finally {
      loading = false;
    }
  }

  // Load on mount + reload when namespace changes
  $effect(() => {
    namespace;
    loadData();
  });

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1048576).toFixed(1)} MB`;
  }
</script>

<div class="dashboard">
  <!-- Quick search -->
  <div class="quick-search">
    <input
      type="text"
      placeholder="Search memories... (Enter)"
      value={searchQuery}
      oninput={(e) => (searchQuery = e.currentTarget.value)}
      onkeydown={(e) => {
        if (e.key === 'Enter' && searchQuery.trim())
          onquicksearch(searchQuery.trim());
      }}
    />
    <button
      onclick={() => searchQuery.trim() && onquicksearch(searchQuery.trim())}
    >
      Search
    </button>
  </div>

  <div class="scroll-area">
    {#if loading}
    <div class="loading"><Spinner /> Loading...</div>
  {:else}
    <!-- Overview: store stats + activity heatmap, one glanceable card -->
    <section class="stats-section">
      <h2 class="section-title">Overview</h2>
      <div class="overview-card">
        <div class="stats-grid">
          <div class="stat-card primary">
            <div class="stat-value">{stats?.total_memories ?? 0}</div>
            <div class="stat-label">Memories</div>
          </div>
          <div class="stat-card">
            <div class="stat-value">{stats?.total_namespaces ?? 0}</div>
            <div class="stat-label">Namespaces</div>
          </div>
          <div class="stat-card">
            <div class="stat-value">{stats?.total_tags ?? 0}</div>
            <div class="stat-label">Tags</div>
          </div>
          <div class="stat-card">
            <div class="stat-value">{formatBytes(stats?.db_size_bytes ?? 0)}</div>
            <div class="stat-label">DB Size</div>
          </div>
        </div>
        <button class="heatmap-toggle" onclick={() => (showHeatmap = !showHeatmap)}>
          <span class="heatmap-chev">{showHeatmap ? '▾' : '▸'}</span>
          {showHeatmap ? 'Hide activity heatmap' : 'Show activity heatmap'}
        </button>
        {#if showHeatmap}
          <div class="heatmap-wrap">
            <ActivityTimeline memories={activity} />
          </div>
        {/if}
      </div>
    </section>

    <!-- Recent memories -->
    <div class="recent-section">
      <h2 class="section-title">Recent Memories</h2>
      {#if recent.length === 0}
        <div class="empty-state">
          <p>No memories yet.</p>
          <button class="empty-cta" onclick={onnewmemory}>Create your first memory</button>
          {#if !isWebMode}
            <p class="empty-hint">or press <kbd>{kbdCombo('N')}</kbd></p>
          {/if}
        </div>
      {:else}
        <div class="recent-list">
          {#each recent as m}
            <div
              class="memory-item"
              role="button"
              tabindex="0"
              onclick={() => onmemoryclick(m.id)}
              onkeydown={(e) => e.key === 'Enter' && onmemoryclick(m.id)}
            >
              <div class="memory-head">
                {#if authorClass(m) === 'human'}
                  <span class="author-badge human" title="Written by a human"><User size={11} strokeWidth={2.25} /> Human</span>
                {:else}
                  <span class="author-badge" title="Written by an agent"><Bot size={11} strokeWidth={2.25} /> Agent</span>
                {/if}
                {#if m.pinned}
                  <span class="card-pin" title="Pinned"><Pin size={11} strokeWidth={2.5} /></span>
                {/if}
                {#if m.created_at}<span class="card-time">{relativeTime(m.created_at)}</span>{/if}
              </div>
              <div class="memory-content">
                {m.content.slice(0, 120)}
              </div>
              <div class="memory-meta">
                {#each m.tags.slice(0, 3) as tag}
                  <span class="tag">{tag}</span>
                {/each}
                {#if m.namespace}
                  <span class="namespace">{m.namespace}</span>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
  </div>
</div>

<style>
  .dashboard {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 24px 28px;
  }

  .scroll-area {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    padding-right: 16px;
  }

  .section-title {
    font-size: 1rem;
    color: var(--text-secondary);
    margin-bottom: 12px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  /* ─── Quick search ──────────────────────────────────────────────── */
  .quick-search {
    display: flex;
    gap: 8px;
    margin-bottom: 24px;
  }

  .quick-search input {
    flex: 1;
    padding: 10px 14px;
    background: var(--bg-tertiary);
    color: var(--text-primary);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    font-size: 0.95rem;
    outline: none;
  }

  .quick-search input:focus {
    border-color: var(--accent);
  }

  .quick-search button {
    padding: 10px 20px;
    background: var(--accent);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--radius-md);
    font-weight: 600;
    cursor: pointer;
  }

  .quick-search button:hover {
    opacity: 0.85;
  }

  /* ─── Stats ─────────────────────────────────────────────────────── */
  .stats-section {
    margin-bottom: 28px;
  }

  .overview-card {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 16px 18px;
  }

  .heatmap-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    font-size: 0.78rem;
    cursor: pointer;
    padding: 4px 0;
  }
  .heatmap-toggle:hover { color: var(--accent); }
  .heatmap-chev { font-size: 0.6rem; }
  .heatmap-wrap { margin-top: 10px; }

  .overview-card .stats-grid {
    margin-bottom: 14px;
  }

  .stats-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 12px;
  }

  .stat-card {
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 16px;
    text-align: center;
  }

  .stat-value {
    font-size: 1.8rem;
    font-weight: 700;
    color: var(--teal);
  }

  /* Single accent metric (Memories) leads the row; the rest stay neutral. */
  .stat-card:not(.primary) .stat-value {
    color: var(--text-primary);
  }

  .stat-label {
    font-size: 0.8rem;
    color: var(--text-muted);
    margin-top: 4px;
  }

  /* ─── Recent memories ───────────────────────────────────────────── */
  .recent-section {
    margin-bottom: 28px;
  }

  .recent-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .memory-item {
    padding: 12px 16px;
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: border-color 0.1s;
  }

  .memory-item:hover {
    border-color: var(--accent);
  }

  .memory-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  .author-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-hover);
    color: var(--text-muted);
    font-size: 0.68rem;
    flex-shrink: 0;
  }

  .author-badge.human {
    background: var(--color-blue-bg);
    color: var(--accent);
  }

  .card-pin { color: var(--accent); display: inline-flex; align-items: center; flex-shrink: 0; }
  .card-time { margin-left: auto; font-size: 0.7rem; color: var(--text-muted); font-family: var(--font-mono); }

  .memory-content {
    font-size: 0.9rem;
    color: var(--text-primary);
    margin-bottom: 6px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    line-clamp: 2;
  }

  .memory-meta {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .tag {
    font-size: 0.7rem;
    padding: 2px 6px;
    background: var(--bg-hover);
    color: var(--text-secondary);
    border-radius: var(--radius-sm);
  }

  .namespace {
    font-size: 0.7rem;
    padding: 2px 6px;
    background: var(--color-blue-bg);
    color: var(--accent);
    border-radius: var(--radius-sm);
  }

  .empty-state {
    text-align: center;
    padding: 40px;
    color: var(--text-muted);
  }

  .empty-cta {
    margin-top: 10px;
    padding: 8px 16px;
    background: var(--accent);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--radius-md);
    font-weight: 600;
    cursor: pointer;
  }

  .empty-cta:hover { opacity: 0.9; }

  .empty-hint {
    margin-top: 8px;
    font-size: 0.8rem;
  }

  .loading {
    text-align: center;
    padding: 40px;
    color: var(--text-muted);
  }

  kbd {
    padding: 2px 6px;
    background: var(--bg-hover);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: 0.8rem;
  }
</style>
