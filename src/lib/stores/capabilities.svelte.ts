// Backend capability store — per-connection feature flags from GET /routes.
//
// The route table is the only truth that separates uteke OSS from uteke
// cloud (semver can't: same version, different feature set — issue #369).
// Views read `caps` to gate Graph / dream / lifecycle / orphans / import /
// consolidate surfaces instead of firing requests that 404.
//
// Cache + epoch: flags are cached for 60s; `bumpEpoch()` (wired into the
// connections store's setPrimary/reconnect/disconnect) forces a re-fetch so
// a backend switch is reflected without a view remount.

import { connection, type BackendCapabilities } from '../ts/ipc';
import { untrack } from 'svelte';

const TTL_MS = 60_000;

let caps = $state<BackendCapabilities | null>(null);
let loading = $state(false);
/** True when the last fetch failed: distinct from "still loading" so the UI
 *  can render an unreachable/error state instead of spinning forever
 *  (Cora review round 4, PR #374). Cleared on the next attempt. */
let failed = $state(false);
let epoch = $state(0);
let fetchedAt = 0;
let inflight: Promise<BackendCapabilities | null> | null = null;
/** Monotonic fetch id: only the newest fetch may write state (bumpEpoch
 *  force-starts a new one; a stale in-flight response must be discarded). */
let fetchSeq = 0;

/** Feature-flag view over one BackendCapabilities object. */
export function featuresOf(c: BackendCapabilities) {
  return {
    graph: c.graph,
    dream: c.dream,
    lifecycle: c.lifecycle,
    orphans: c.orphans,
    import: c.import,
    consolidate: c.consolidate,
  } as const;
}

/** Feature flags of the active backend (null while unknown). */
export interface CapabilitiesStore {
  readonly caps: BackendCapabilities | null;
  readonly loading: boolean;
  /** Last fetch failed and no flags are known — render an error state. */
  readonly failed: boolean;
  /** Monotonic counter; bumps whenever the active backend may have changed. */
  readonly epoch: number;
  readonly features: {
    graph: boolean;
    dream: boolean;
    lifecycle: boolean;
    orphans: boolean;
    import: boolean;
    consolidate: boolean;
  } | null;
  refresh(force?: boolean): Promise<BackendCapabilities | null>;
  bumpEpoch(): void;
}

export function getCapabilitiesStore(): CapabilitiesStore {
  /**
   * Fetch (or reuse cached) flags of the active backend. A forced refresh
   * ignores the cache AND any in-flight fetch started against a previous
   * backend — otherwise a stale response could be stored as the new
   * backend's flags (Cora review, PR #374).
   *
   * Called from `$effect`s as a fire-and-forget initializer: every signal
   * read here (caps, fetchedAt) is wrapped in `untrack` so the CALLER's
   * effect does not subscribe to capability changes and re-run its whole
   * data load when flags update (Cora review round 7).
   */
  async function refresh(force = false): Promise<BackendCapabilities | null> {
    return untrack(() => {
      if (!force && caps && Date.now() - fetchedAt < TTL_MS) return caps;
      if (!force && inflight) return inflight;
      loading = true;
      const fetchId = ++fetchSeq;
      inflight = connection
        .backendCapabilities()
        .then((next) => {
          // Only the newest forced fetch may write state.
          if (fetchId === fetchSeq) {
            caps = next;
            // A fresh attempt — success or not — clears the stale failure
            // banner; bumpEpoch's immediate retry previously kept "Could not
            // reach the backend" up through the whole retry (Cora round 5).
            failed = false;
            // Mirror the Rust cache: only healthy results set fetchedAt —
            // degraded results (unreachable/unauthorized) expire immediately
            // so a recovered server or fixed token takes effect at once
            // instead of gating the UI for the TTL (Cora review round 8).
            fetchedAt = next !== null && next.reachable && !next.unauthorized ? Date.now() : 0;
          }
          return next;
        })
        .catch(() => {
          // Mark the newest fetch failed so the UI leaves "Checking…" state.
          if (fetchId === fetchSeq) {
            failed = true;
          }
          return null;
        })
        .finally(() => {
          if (fetchId === fetchSeq) {
            loading = false;
            inflight = null;
          }
        });
      return inflight;
    });
  }

  /** Backend changed (primary switch / reconnect / disconnect) — refetch.
   *  Also drops the previous backend's flags immediately: until the new
   *  fetch resolves the UI must show "unknown", never the old backend's
   *  feature set (Cora review round 2, PR #374). */
  function bumpEpoch() {
    epoch++;
    caps = null;
    fetchedAt = 0;
    void refresh(true);
  }

  return {
    get caps() {
      return caps;
    },
    get loading() {
      return loading;
    },
    get failed() {
      return failed;
    },
    get epoch() {
      return epoch;
    },
    refresh,
    bumpEpoch,
    /** Feature flags of the active backend (null while unknown). */
    get features() {
      return caps ? featuresOf(caps) : null;
    },
  };
}

let singleton: CapabilitiesStore | null = null;

/** App-wide singleton — views share one cache/epoch. */
export function capabilities(): CapabilitiesStore {
  singleton ??= getCapabilitiesStore();
  return singleton;
}
