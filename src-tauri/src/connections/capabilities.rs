//! Per-connection feature capabilities, discovered from `GET /routes`.
//!
//! Uteke OSS and uteke-cloud share the route-table contract (`/routes`
//! returns `{method, path, ...}` entries) but expose different route sets:
//! graph, dream, lifecycle, orphans, import and store-wide consolidate are
//! OSS-only; core memory/room/doc surface exists on both. Version-based
//! gating (semver from `/health`) cannot express that — a cloud server at
//! the same version still 404s those endpoints — so capability truth comes
//! from the live route table of the connection, fetched with its own token.
//!
//! The uteke-cloud registry carries a `tier` field (CORE = compat-guaranteed
//! with Corin, LAB = OSS-side lab surface); both serialize as `{method,
//! path}`, which is all this module consumes.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::uteke_client::UtekeClient;

/// Feature flags the Corin UI gates per active backend.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCapabilities {
    /// Graph view + edge editing (`/graph`, `/graph/edge`, `/edges`).
    pub graph: bool,
    /// Dream maintenance cycle (`POST /dream`).
    pub dream: bool,
    /// Lifecycle status/cycle/promote/deprecated (`/lifecycle/*`).
    pub lifecycle: bool,
    /// Orphan detection (`/orphans`).
    pub orphans: bool,
    /// Data import (`POST /import`).
    pub import: bool,
    /// Store-wide consolidation (`POST /consolidate`; `/consolidate/pair`
    /// alone does not suffice — the panel drives the store-wide run).
    pub consolidate: bool,
    /// Auth state observed while discovering: server reachable.
    pub reachable: bool,
    /// Auth state observed while discovering: 401/403 (bad/expired token).
    pub unauthorized: bool,
}

impl BackendCapabilities {
    /// Assume OSS route set. Used only when `/routes` itself is missing
    /// (uteke older than the route-table contract) on a LOCAL connection —
    /// local servers are the OSS build, so the OSS-only features are real.
    fn assume_local_oss() -> Self {
        Self {
            graph: true,
            dream: true,
            lifecycle: true,
            orphans: true,
            import: true,
            consolidate: true,
            reachable: true,
            unauthorized: false,
        }
    }

    /// Unknown-state default for remote servers whose routes cannot be read:
    /// core surface only, nothing gated off gets silently attempted.
    fn core_only(reachable: bool, unauthorized: bool) -> Self {
        Self {
            graph: false,
            dream: false,
            lifecycle: false,
            orphans: false,
            import: false,
            consolidate: false,
            reachable,
            unauthorized,
        }
    }
}

/// Map a route-path set onto feature flags.
fn flags_from_paths(paths: &HashSet<&str>) -> (bool, bool, bool, bool, bool, bool) {
    let has = |p: &str| paths.contains(p);
    (
        has("/graph") && has("/edges"),
        has("/dream"),
        has("/lifecycle/status") && has("/lifecycle/cycle"),
        has("/orphans"),
        has("/import"),
        // Store-wide consolidate. Clouds expose only /consolidate/pair, so
        // the bare /consolidate route is the discriminator.
        has("/consolidate"),
    )
}

/// Discover capabilities for one connection (its URL + token, not the
/// currently-active client). Never panics; degraded states are expressed as
/// flags (`reachable`, `unauthorized`) rather than errors, so the UI can
/// always render something sensible.
pub async fn discover(client: &UtekeClient, is_local: bool) -> BackendCapabilities {
    match client.routes().await {
        Ok(paths) => {
            let set: HashSet<&str> = paths.iter().map(String::as_str).collect();
            let (graph, dream, lifecycle, orphans, import, consolidate) = flags_from_paths(&set);
            BackendCapabilities {
                graph,
                dream,
                lifecycle,
                orphans,
                import,
                consolidate,
                reachable: true,
                unauthorized: false,
            }
        }
        Err(err) => {
            // routes() types its errors: `unauthorized:<code>`, `not-found:<code>`,
            // `http:<code>`, `request failed: …` — never sniff free-form text.
            let unauthorized = err.contains("unauthorized:");
            let answered = err.contains("not-found:") || unauthorized;
            // The OSS-assumption fallback is only safe when the server
            // ANSWERED (404 — /routes not implemented on an older OSS build).
            // An unreachable local server (connection refused/timeout) must
            // report reachable:false, not a fully-enabled phantom backend.
            if is_local && answered {
                let mut caps = BackendCapabilities::assume_local_oss();
                caps.unauthorized = unauthorized;
                caps
            } else {
                // "request failed" = no HTTP response at all (refused/timeout).
                let reachable = !unauthorized && !err.contains("request failed");
                BackendCapabilities::core_only(reachable, unauthorized)
            }
        }
    }
}

/// Cache entry: flags are stable per server deployment; refresh lazily.
/// A generation counter increments on every invalidate, so a discovery that
/// started before the invalidation can detect and discard its stale result.
pub struct CapabilitiesCache {
    entry: Option<(BackendCapabilities, Instant)>,
    ttl: Duration,
    generation: u64,
}

impl CapabilitiesCache {
    pub fn new() -> Self {
        Self {
            entry: None,
            ttl: Duration::from_secs(60),
            generation: 0,
        }
    }

    /// Monotonic id of the cache contents; changes on every invalidate.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Cached value if fresh, else `None` (caller discovers and stores).
    pub fn get(&self) -> Option<BackendCapabilities> {
        let (caps, at) = self.entry.as_ref()?;
        (at.elapsed() < self.ttl).then(|| caps.clone())
    }

    pub fn put(&mut self, caps: BackendCapabilities) {
        self.entry = Some((caps, Instant::now()));
        self.generation += 1;
    }

    pub fn invalidate(&mut self) {
        self.entry = None;
        self.generation += 1;
    }
}

impl Default for CapabilitiesCache {
    fn default() -> Self {
        Self::new()
    }
}
