<script lang="ts">
  import { Button, Dialog, Spinner, toast } from '@codecora/ui';
  import { theme } from '../stores/theme.svelte';
  import { consolidateMemories } from '../ts/ipc';
  import { capabilities } from '../stores/capabilities.svelte';
  import {
    Copy,
    RefreshCw,
    Search,
    CheckCircle2,
    AlertTriangle,
    ArrowRight,
    Trash2,
  } from 'lucide-svelte';

  interface Props {
    namespace: string | null;
  }

  let { namespace }: Props = $props();

  // ─── State ─────────────────────────────────────────────────────────
  let threshold = $state(0.85);
  let pairs = $state<SimilarPairUI[] | null>(null);
  let scanning = $state(false);
  let merging = $state(false);
  let mergeResult = $state<ConsolidationResultUI | null>(null);
  let showConfirmMerge = $state(false);
  let error = $state<string | null>(null);

  interface SimilarPairUI {
    id_a: string;
    content_a: string;
    id_b: string;
    content_b: string;
    similarity: number;
  }

  interface ConsolidationResultUI {
    duplicates_found: number;
    merged: number;
    removed_ids: string[];
    kept_ids: string[];
  }

  // ─── Actions ───────────────────────────────────────────────────────
  async function findDuplicates() {
    scanning = true;
    error = null;
    pairs = null;
    mergeResult = null;
    try {
      const raw = (await consolidateMemories({
        threshold,
        dryRun: true,
        namespace: namespace ?? undefined,
      })) as SimilarPairUI[];
      pairs = Array.isArray(raw) ? raw : [];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      scanning = false;
    }
  }

  async function mergeAll() {
    showConfirmMerge = false;
    merging = true;
    try {
      const raw = (await consolidateMemories({
        threshold,
        dryRun: false,
        namespace: namespace ?? undefined,
      })) as ConsolidationResultUI;
      mergeResult = raw;
      toast.success(`Removed ${raw.merged} duplicate pair${raw.merged === 1 ? '' : 's'}`);
      pairs = null;
    } catch (e) {
      toast.error(`Dedup removal failed: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      merging = false;
    }
  }

  function resetScan() {
    pairs = null;
    mergeResult = null;
    error = null;
  }

  // ─── Helpers ───────────────────────────────────────────────────────
  function similarityPercent(sim: number): string {
    return `${(sim * 100).toFixed(0)}%`;
  }

  function similarityClass(sim: number): string {
    if (sim >= 0.95) return 'sim-high';
    if (sim >= 0.9) return 'sim-mid';
    return 'sim-low';
  }
</script>

<div class="consolidate-panel">
  {#if capabilities().caps === null}
    <!-- Flags not fetched yet: hide the destructive scan until known
         (Cora review round 3 — null must not default to available). -->
    <div class="gated-banner">
      <AlertTriangle size={18} strokeWidth={1.75} />
      <span>Checking backend capabilities…</span>
    </div>
  {:else if !capabilities().features?.consolidate}
    <div class="gated-banner">
      <AlertTriangle size={18} strokeWidth={1.75} />
      <span>
        Duplicate detection is not available on the connected backend (no consolidate API). Switch
        to a local uteke connection in Settings → Connections.
      </span>
    </div>
  {:else}
  <div class="section-header">
    <Trash2 size={18} strokeWidth={1.75} />
    <h2>Duplicate Detector</h2>
    {#if pairs}
      <span class="badge">{pairs.length} pairs</span>
    {/if}
  </div>
  <p class="section-desc">
    Find near-duplicate memories via cosine similarity. Preview first — review every pair before
    removing duplicates.
  </p>

  {#if error}
    <div class="error-banner">
      <AlertTriangle size={18} />
      <span>{error}</span>
    </div>
  {/if}

  {#if mergeResult}
    <div class="dedup-result-banner">
      <CheckCircle2 size={18} />
      <span>
        Dedup complete: <strong>{mergeResult.removed_ids.length}</strong> duplicate
        pair{mergeResult.removed_ids.length === 1 ? '' : 's'} removed,
        <strong>{mergeResult.kept_ids.length}</strong> kept
      </span>
      <Button variant="secondary" class="banner-action" onclick={resetScan}>
        <RefreshCw size={13} />
        <span>New Scan</span>
      </Button>
    </div>
  {/if}

  <!-- ─── Controls ─────────────────────────────────────────────── -->
  <div class="controls">
    <div class="threshold-control">
      <label for="threshold-slider">
        Similarity threshold: <strong>{threshold.toFixed(2)}</strong>
      </label>
      <input
        id="threshold-slider"
        type="range"
        min="0.5"
        max="0.95"
        step="0.05"
        bind:value={threshold}
        disabled={scanning || merging || pairs !== null}
        title={pairs !== null ? 'Rescan to change threshold' : ''}
      />
      <div class="threshold-scale">
        <span>0.50 (loose)</span>
        <span>0.95 (strict)</span>
      </div>
    </div>
    {#if !pairs}
      <Button variant="primary" onclick={findDuplicates} disabled={scanning || merging}>
        {#if scanning}
          <span class="spinning"><RefreshCw size={15} /></span>
          <span>Scanning…</span>
        {:else}
          <Search size={15} />
          <span>Find Duplicates</span>
        {/if}
      </Button>
    {:else}
      <div class="scan-actions">
        <Button variant="secondary" onclick={resetScan} disabled={merging}>
          <RefreshCw size={15} />
          <span>Rescan</span>
        </Button>
        <Button
          variant="primary"
          onclick={() => (showConfirmMerge = true)}
          disabled={merging}
        >
          {#if merging}
            <span class="spinning"><RefreshCw size={15} /></span>
            <span>Removing…</span>
          {:else}
            <Trash2 size={15} />
            <span>Remove All ({pairs.length})</span>
          {/if}
        </Button>
      </div>
    {/if}
  </div>

  {#if scanning}
    <div class="loading-state">
      <Spinner />
      <p>Scanning for duplicates at threshold {threshold.toFixed(2)}…</p>
    </div>
  {:else if pairs}
    {#if pairs.length === 0}
      <div class="empty-state">
        <CheckCircle2 size={28} strokeWidth={1.5} />
        <p>No duplicates found at this threshold.</p>
      </div>
    {:else}
      <div class="summary-line">
        <Copy size={14} />
        <span>{pairs.length} duplicate pair{pairs.length === 1 ? '' : 's'} found</span>
      </div>
      <div class="pairs-list">
        {#each pairs as pair (pair.id_a + pair.id_b)}
          <div class="pair-card">
            <div class="pair-header">
              <span class="similarity-badge {similarityClass(pair.similarity)}">
                {similarityPercent(pair.similarity)} cosine
              </span>
            </div>
            <div class="pair-contents">
              <div class="pair-side">
                <span class="side-label">Removed (older)</span>
                <p class="side-text">{pair.content_a}</p>
                <code class="side-id">{pair.id_a.slice(0, 12)}…</code>
              </div>
              <div class="pair-divider">
                <ArrowRight size={14} strokeWidth={2} />
              </div>
              <div class="pair-side">
                <span class="side-label">Kept (newer)</span>
                <p class="side-text">{pair.content_b}</p>
                <code class="side-id">{pair.id_b.slice(0, 12)}…</code>
              </div>
            </div>
          </div>
        {/each}
      </div>
      <p class="dedup-note">
        <AlertTriangle size={14} />
        Removal is all-or-nothing at this threshold: in each pair the newer memory is kept as-is
        and the older one is removed (deprecated, restorable from Lifecycle). If some pairs should
        survive, use a higher threshold and re-scan.
      </p>
    {/if}
  {/if}

  <!-- ─── Confirm Removal Modal ───────────────────────────────────── -->
  <Dialog
    bind:open={showConfirmMerge}
    title="Remove {pairs?.length ?? 0} duplicate pair{(pairs?.length ?? 0) === 1 ? '' : 's'}?"
    description="In every duplicate pair found at threshold {threshold.toFixed(2)} the newer memory is kept as-is and the older one is removed — all-or-nothing. Removed memories are deprecated and can be restored from the Lifecycle view."
    tone="danger"
    theme={theme.name}
  >
    <p class="confirm-warn">To keep some pairs, cancel, raise the threshold, and re-scan.</p>
    {#snippet footer()}
      <Button variant="ghost" onclick={() => (showConfirmMerge = false)}>Cancel</Button>
      <Button variant="danger" disabled={merging} onclick={mergeAll}>{merging ? 'Removing…' : `Remove ${pairs?.length ?? 0}`}</Button>
    {/snippet}
  </Dialog>
  {/if}
</div>

<style>
  .consolidate-panel {
    margin-top: 2rem;
  }

  .gated-banner {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.85rem 1rem;
    background: var(--surface-raised, rgba(250, 179, 135, 0.08));
    border: 1px solid var(--border-strong, rgba(250, 179, 135, 0.25));
    border-radius: var(--radius-md);
    color: var(--text-secondary);
    font-size: 0.85rem;
  }

  .section-header {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-bottom: 0.35rem;
  }

  .section-header h2 {
    font-size: 1.05rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .section-desc {
    font-size: 0.8rem;
    color: var(--text-muted);
    margin: 0 0 1rem 0;
  }

  .badge {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--bg-secondary, #eee);
    border-radius: var(--radius-pill);
    padding: 0.15rem 0.6rem;
  }

  .error-banner {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.75rem 1rem;
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, #d93f0b 8%, transparent);
    border: 1px solid color-mix(in srgb, #d93f0b 25%, transparent);
    color: #d93f0b;
    font-size: 0.85rem;
    margin-bottom: 1rem;
  }

  .dedup-result-banner {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.75rem 1rem;
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, #0d7a4f 8%, transparent);
    border: 1px solid color-mix(in srgb, #0d7a4f 25%, transparent);
    color: #0d7a4f;
    font-size: 0.85rem;
    margin-bottom: 1rem;
  }

  .dedup-result-banner :global(.banner-action) {
    margin-left: auto;
  }

  /* ─── Controls ────────────────────────────────────────────────── */
  .controls {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1.5rem;
    flex-wrap: wrap;
    padding: 1rem;
    border-radius: var(--radius-lg);
    background: var(--bg-secondary, #f5f5f5);
    margin-bottom: 1.25rem;
  }

  .threshold-control {
    flex: 1;
    min-width: 240px;
  }

  .threshold-control label {
    font-size: 0.8rem;
    color: var(--text-secondary, #555);
    display: block;
    margin-bottom: 0.4rem;
  }

  .threshold-control input[type='range'] {
    width: 100%;
    accent-color: var(--accent, #0d7377);
  }

  .threshold-scale {
    display: flex;
    justify-content: space-between;
    font-size: 0.68rem;
    color: var(--text-muted, #999);
    margin-top: 0.2rem;
  }

  .scan-actions {
    display: flex;
    gap: 0.5rem;
  }

  /* ─── States ──────────────────────────────────────────────────── */
  .loading-state,
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.6rem;
    padding: 2rem 1rem;
    color: var(--text-muted, #999);
    font-size: 0.85rem;
  }

  .empty-state {
    border: 1px dashed var(--border-color, #ddd);
    border-radius: var(--radius-lg);
  }

  .summary-line {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.78rem;
    color: var(--text-muted);
    margin-bottom: 0.75rem;
  }

  /* ─── Pair cards ──────────────────────────────────────────────── */
  .pairs-list {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .pair-card {
    border: 1px solid var(--border-color, #ddd);
    border-radius: var(--radius-lg);
    padding: 0.85rem 1rem;
  }

  .pair-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.7rem;
  }

  .similarity-badge {
    font-size: 0.72rem;
    font-weight: 600;
    padding: 0.18rem 0.6rem;
    border-radius: var(--radius-pill);
  }

  .sim-high {
    background: color-mix(in srgb, #0d7a4f 12%, transparent);
    color: #0d7a4f;
  }

  .sim-mid {
    background: color-mix(in srgb, #b8860b 14%, transparent);
    color: #8a6508;
  }

  .sim-low {
    background: color-mix(in srgb, #555 12%, transparent);
    color: var(--text-secondary, #555);
  }

  .pair-contents {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 0.75rem;
    align-items: stretch;
  }

  .pair-side {
    background: var(--bg-secondary, #fafafa);
    border-radius: var(--radius-lg);
    padding: 0.6rem 0.75rem;
    min-width: 0;
  }

  .side-label {
    display: block;
    font-size: 0.65rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted, #999);
    margin-bottom: 0.3rem;
  }

  .side-text {
    font-size: 0.8rem;
    color: var(--text-primary, #222);
    margin: 0 0 0.35rem 0;
    display: -webkit-box;
    -webkit-line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
    word-break: break-word;
  }

  .side-id {
    font-size: 0.65rem;
    color: var(--text-muted, #aaa);
  }

  .pair-divider {
    display: flex;
    align-items: center;
    color: var(--text-muted, #bbb);
  }

  .dedup-note {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.75rem;
    color: var(--text-muted);
    margin-top: 0.9rem;
  }

  /* ─── Confirm dialog extras ───────────────────────────────────── */
  .confirm-warn {
    font-size: 0.78rem;
    color: var(--yellow);
    background: rgba(184, 134, 11, 0.1);
    border-radius: var(--radius-sm);
    padding: 0.5rem 0.75rem;
    margin: 0;
    text-align: left;
  }

  .spinning {
    display: inline-flex;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
