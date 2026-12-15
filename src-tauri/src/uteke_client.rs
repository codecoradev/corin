//! Uteke HTTP client — talks to uteke-serve (default: localhost:8767).
//!
//! The actual server URL is resolved dynamically by
//! [`crate::config::detect_uteke_serve_url`] from `~/.uteke/config.toml`,
//! falling back to [`DEFAULT_URL`] when the config is missing.
//!
//! Corin is a pure HTTP client to uteke-serve — no native uteke-core
//! dependency. All operations (memory CRUD, graph, rooms) go through
//! the HTTP API.
//!
//! Compatibility: verified against uteke 0.7.x–0.10.x (released + develop).
//! Note: uteke 0.10.1 migrated the default data dir from `~/.uteke` to
//! `~/.codecora/uteke`; `config.rs` resolves both (new first, legacy fallback).
//! The `/recall` (plain, no `search_type`) and `/search` endpoints return
//! the stable `[{memory, score}]` shape across these versions, so no
//! API-version prefix (`/api/v1/` / `/api/v2/`) is needed. `room_document`
//! prefers the canonical `/room/summary-document` route (#735, released in
//! uteke 0.9.0) with a legacy `/room/document` fallback for 0.8.0.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Default Uteke serve URL (used when `~/.uteke/config.toml` is unreadable).
pub const DEFAULT_URL: &str = "http://127.0.0.1:8767";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtekeMemory {
    pub id: String,
    pub content: String,
    pub tags: Vec<String>,
    pub namespace: String,
    pub importance: f32,
    pub memory_type: String,
    pub content_type: String,
    pub created_at: String,
    pub updated_at: String,
    pub pinned: bool,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallResult {
    pub memory: UtekeMemory,
    pub score: f32,
}

/// A unified search hit from `/recall` with `search_type` set (uteke ≥ 0.9.0).
///
/// Can be a memory or a document chunk — discriminate via `result_type`
/// (`"memory"` or "document"`). Document-specific fields (`doc_slug`,
/// `doc_title`, `chunk_*`) are populated only for document hits; memory
/// metadata (`memory_id`, `memory_type`, `importance`, …) only for memories.
/// Optional fields use `#[serde(default)]` so partial/varied payloads still
/// deserialize.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedSearchResult {
    #[serde(default)]
    pub result_type: String,
    pub score: f32,
    pub content: String,
    #[serde(default)]
    pub memory_id: Option<String>,
    #[serde(default)]
    pub doc_slug: Option<String>,
    #[serde(default)]
    pub doc_title: Option<String>,
    #[serde(default)]
    pub chunk_heading: Option<String>,
    #[serde(default)]
    pub chunk_snippet: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub memory_type: Option<String>,
    #[serde(default)]
    pub importance: Option<f64>,
    #[serde(default)]
    pub pinned: Option<bool>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtekeStats {
    pub total_memories: usize,
    pub unique_tags: usize,
    pub db_size_bytes: u64,
    pub hot: usize,
    pub warm: usize,
    pub cold: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    pub entity_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub relation: String,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphResponse {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub stats: GraphStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStats {
    pub node_count: usize,
    pub edge_count: usize,
    pub relation_types: Vec<String>,
}

/// A namespace with its memory count.
///
/// Returned by `/namespaces?with_counts=true` (uteke >= #527).
/// On older servers, `count` is `0` (unknown) — callers should treat 0 as
/// "count unavailable" rather than "empty".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamespaceCount {
    pub name: String,
    pub count: usize,
}

/// A tag with its usage count.
///
/// Returned by GET /tags.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagInfo {
    pub name: String,
    pub count: usize,
}

/// A single timeline event for a memory.
///
/// Returned by GET /timeline?id=...&limit=...
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: i64,
    pub memory_id: String,
    pub event_type: String,
    pub event_data: Option<String>,
    pub created_at: String,
}

/// A single edge between two memories.
///
/// Returned as part of EdgeList from GET /edges?id=...
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEdge {
    pub source_id: String,
    pub target_id: String,
    pub edge_type: String,
    pub created_at: String,
}

/// Edge list for a memory (outgoing + incoming).
///
/// Returned by GET /edges?id=...
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeList {
    pub memory_id: String,
    pub outgoing: Vec<MemoryEdge>,
    pub incoming: Vec<MemoryEdge>,
}

// ── Dream Cycle (maintenance pipeline) ──────────────────────────────

/// Result of a single dream phase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseResult {
    pub phase: String,
    pub status: String,
    pub summary: String,
    pub changes: usize,
    pub warnings: usize,
}

/// Full dream cycle report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DreamReport {
    pub phases: Vec<PhaseResult>,
    pub total_changes: usize,
    pub total_warnings: usize,
    pub total_errors: usize,
    pub dry_run: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtekeRoom {
    pub id: String,
    pub title: Option<String>,
    pub namespace: String,
    pub created_at: String,
    pub updated_at: String,
}

// ── Documents (uteke-serve /doc/*) ───────────────────────────────────

/// A document entry from uteke-serve.
///
/// Used for both `/doc/list` (returns `DocumentSummary`, metadata-only) and
/// `/doc/get` (returns full `Document` with content). Fields that are absent
/// in the list variant use `#[serde(default)]` so deserialization succeeds
/// for both response shapes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtekeDoc {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub title: String,
    /// Full markdown content — only populated by /doc/get.
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
    #[serde(default)]
    pub version: i64,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub parent_id: Option<String>,
    /// Materialized path string (e.g. "/uuid/uuid/") from uteke-core.
    /// Corin splits this into a Vec for the frontend breadcrumb.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub depth: i64,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub has_children: bool,
}

/// A single document search result.
///
/// Returned by POST /doc/search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocSearchHit {
    pub document: UtekeDoc,
    pub chunk_heading: Option<String>,
    pub chunk_snippet: Option<String>,
    pub score: f32,
    pub mode: Option<String>,
}

/// HTTP client for uteke-serve.
#[derive(Clone)]
pub struct UtekeClient {
    client: reqwest::Client,
    base_url: String,
    /// Optional bearer token for authenticated endpoints.
    auth_token: Option<String>,
}

impl Default for UtekeClient {
    fn default() -> Self {
        Self::new(DEFAULT_URL)
    }
}

impl UtekeClient {
    /// Create a client without auth.
    pub fn new(base_url: &str) -> Self {
        Self::with_auth(base_url, None)
    }

    /// Create a client with an optional bearer token.
    pub fn with_auth(base_url: &str, auth_token: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("failed to build reqwest client");

        Self {
            client,
            base_url: base_url.to_string(),
            auth_token,
        }
    }

    /// Inject bearer auth token into a request builder if configured.
    fn authed(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.auth_token {
            Some(token) => req.bearer_auth(token),
            None => req,
        }
    }

    /// Send a request, check for HTTP errors, then deserialize the JSON body.
    ///
    /// If the server returns a non-2xx status, the response body is consumed
    /// and included in the error message (instead of the opaque
    /// "error decoding response body" from reqwest).
    async fn json_checked<T: serde::de::DeserializeOwned>(
        resp: reqwest::Response,
        endpoint: &str,
    ) -> Result<T, String> {
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("{endpoint}: server returned {status}: {body}"));
        }
        resp.json()
            .await
            .map_err(|e| format!("{endpoint}: error decoding response body: {e}"))
    }

    /// Check if uteke-serve is reachable.
    pub async fn is_available(&self) -> bool {
        self.authed(self.client.get(format!("{}/health", self.base_url)))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    /// Probe the server's self-reported version via `/health`.
    ///
    /// Returns `Some("X.Y.Z")` when the server includes a `version` field
    /// (uteke ≥ the /health-version patch), otherwise `None`. Used to gate
    /// features for remote servers where the local `uteke` CLI version is
    /// irrelevant — the server may be newer or older than the CLI.
    pub async fn server_version(&self) -> Option<String> {
        let resp = self
            .authed(self.client.get(format!("{}/health", self.base_url)))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: serde_json::Value = resp.json().await.ok()?;
        body.get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// Health with HTTP status preserved — distinguishes unauthorized (bad or
    /// expired token) from unreachable (server down / wrong URL).
    pub async fn health_status(&self) -> (bool, Option<u16>) {
        match self
            .authed(self.client.get(format!("{}/health", self.base_url)))
            .send()
            .await
        {
            Ok(r) => {
                let status = r.status().as_u16();
                (r.status().is_success(), Some(status))
            }
            Err(_) => (false, None),
        }
    }

    /// Fetch the server's machine-readable route table (`GET /routes`).
    ///
    /// Both uteke OSS and uteke-cloud expose it; the set of paths differs,
    /// which is exactly what per-connection capability discovery needs.
    /// Error is status-typed so callers never sniff free-form text (a URL
    /// containing "4043" must not read as HTTP 403): `unauthorized:<code>`,
    /// `not-found:<code>`, `http:<code>`, `request failed: …`.
    pub async fn routes(&self) -> Result<Vec<String>, String> {
        #[derive(serde::Deserialize)]
        struct RouteEntry {
            path: String,
        }
        let resp = self
            .authed(self.client.get(format!("{}/routes", self.base_url)))
            .send()
            .await
            .map_err(|e| format!("routes: request failed: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            let code = status.as_u16();
            return Err(match code {
                401 | 403 => format!("routes: unauthorized:{code}"),
                404 => format!("routes: not-found:{code}"),
                other => format!("routes: http:{other}"),
            });
        }
        let entries: Vec<RouteEntry> = Self::json_checked(resp, "routes").await?;
        Ok(entries.into_iter().map(|e| e.path).collect())
    }

    /// Semantic recall (vector + FTS5 hybrid search via RRF).
    pub async fn recall(
        &self,
        query: &str,
        namespace: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RecallResult>, String> {
        let mut body = serde_json::json!({
            "query": query,
            "limit": limit,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/recall", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/recall").await
    }

    /// Unified semantic recall across memories AND documents (uteke ≥ 0.9.0).
    ///
    /// Sends `search_type` on `POST /recall`, routing through the server's
    /// `recall_unified` path and returning [`UnifiedSearchResult`] items
    /// tagged with `result_type` (`"memory"` / `"document"`). `search_type`
    /// is `"all"` | `"memory"` | `"document"`.
    ///
    /// Requires uteke ≥ 0.9.0. On older servers `search_type` is ignored and
    /// the memory-only `[{memory, score}]` shape is returned, so callers that
    /// only want memories should prefer [`recall`](Self::recall).
    pub async fn recall_unified(
        &self,
        query: &str,
        search_type: &str,
        namespace: Option<&str>,
        limit: usize,
    ) -> Result<Vec<UnifiedSearchResult>, String> {
        let mut body = serde_json::json!({
            "query": query,
            "limit": limit,
            "search_type": search_type,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        let resp = self
            .authed(self.client.post(format!("{}/recall", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/recall").await
    }

    /// Keyword search (FTS5 only, faster than recall).
    pub async fn search(
        &self,
        query: &str,
        namespace: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RecallResult>, String> {
        let mut body = serde_json::json!({
            "query": query,
            "limit": limit,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/search", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/search").await
    }

    /// List memories with optional filters.
    pub async fn list(
        &self,
        namespace: Option<&str>,
        tag: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<UtekeMemory>, String> {
        let mut body = serde_json::json!({
            "limit": limit,
            "offset": offset,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        if let Some(t) = tag {
            body["tag"] = serde_json::Value::String(t.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/list", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/list").await
    }

    /// Get a single memory by ID.
    pub async fn get(&self, id: &str) -> Result<UtekeMemory, String> {
        let resp = self
            .authed(self.client.get(format!("{}/memory", self.base_url)))
            .query(&[("id", id)])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// Get stats.
    pub async fn stats(&self) -> Result<UtekeStats, String> {
        self.authed(self.client.get(format!("{}/stats", self.base_url)))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// List namespaces.
    pub async fn namespaces(&self) -> Result<Vec<String>, String> {
        self.authed(self.client.get(format!("{}/namespaces", self.base_url)))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// List namespaces with memory counts.
    ///
    /// Backward-compatible: tries `?with_counts=true` (uteke >= #527).
    /// Falls back to plain `/namespaces` with count `0` (unknown) on older
    /// servers that return 404.
    pub async fn namespaces_with_counts(&self) -> Result<Vec<NamespaceCount>, String> {
        let resp = self
            .authed(
                self.client
                    .get(format!("{}/namespaces", self.base_url))
                    .query(&[("with_counts", "true")]),
            )
            .send()
            .await
            .map_err(|e| e.to_string())?;

        // New server returns 200 with [{name, count}].
        if resp.status().is_success() {
            return resp.json().await.map_err(|e| e.to_string());
        }

        // Older server → 404. Fall back to plain list with unknown counts.
        // Consume the error body so the connection can be reused.
        let _ = resp.text().await;
        let names = self.namespaces().await?;
        Ok(names
            .into_iter()
            .map(|name| NamespaceCount { name, count: 0 })
            .collect())
    }

    /// Namespace rows as raw JSON — 0.16.1+ servers include
    /// active/deprecated breakdown fields alongside name/count, and a
    /// pass-through keeps us from needing a struct per shape.
    pub async fn namespaces_breakdown(&self) -> Result<serde_json::Value, String> {
        let resp = self
            .authed(
                self.client
                    .get(format!("{}/namespaces", self.base_url))
                    .query(&[("with_counts", "true")]),
            )
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }
        resp.json().await.map_err(|e| e.to_string())
    }

    /// Get graph data (nodes + edges from memory_edges + graph_edges).
    pub async fn graph(&self, namespace: Option<&str>) -> Result<GraphResponse, String> {
        let mut req = self.authed(self.client.get(format!("{}/graph", self.base_url)));
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// Add an edge between two memories (POST /graph/edge).
    pub async fn add_edge(
        &self,
        source: &str,
        target: &str,
        relation: Option<&str>,
        weight: Option<f32>,
    ) -> Result<(), String> {
        let mut body = serde_json::json!({
            "source": source,
            "target": target,
        });
        if let Some(rel) = relation {
            body["relation"] = serde_json::Value::String(rel.to_string());
        }
        if let Some(w) = weight {
            body["weight"] = serde_json::json!(w);
        }

        let resp = self
            .authed(self.client.post(format!("{}/graph/edge", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        // Consume response body.
        let _ = resp.text().await;
        Ok(())
    }

    /// Remove an edge (DELETE /graph/edge).
    pub async fn remove_edge(
        &self,
        source: &str,
        target: &str,
        relation: Option<&str>,
    ) -> Result<(), String> {
        let mut req = self
            .authed(self.client.delete(format!("{}/graph/edge", self.base_url)))
            .query(&[("source", source), ("target", target)]);
        if let Some(rel) = relation {
            req = req.query(&[("relation", rel)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        let _ = resp.text().await;
        Ok(())
    }

    /// Get graph data filtered to neighbors of a specific node.
    ///
    /// Uses GET /graph with `node_id` filter (uteke-serve returns only
    /// edges connected to that node).
    pub async fn graph_neighbors(
        &self,
        node_id: &str,
        namespace: Option<&str>,
    ) -> Result<GraphResponse, String> {
        let mut req = self.authed(self.client.get(format!("{}/graph", self.base_url)));
        req = req.query(&[("node_id", node_id)]);
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// List rooms.
    pub async fn rooms(&self, namespace: Option<&str>) -> Result<Vec<UtekeRoom>, String> {
        let mut req = self.authed(self.client.get(format!("{}/room/list", self.base_url)));
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// Create a new memory (also triggers cosine auto-linking).
    pub async fn remember(
        &self,
        content: &str,
        tags: &[String],
        namespace: Option<&str>,
        metadata: Option<&serde_json::Value>,
        memory_type: Option<&str>,
        importance: Option<f32>,
    ) -> Result<String, String> {
        let mut body = serde_json::json!({
            "content": content,
            "tags": tags,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        if let Some(md) = metadata {
            // Provenance slot (e.g. {"author":"human"}) — accepted by the
            // server on create and round-tripped verbatim.
            body["metadata"] = md.clone();
        }
        // Honored by 0.17+; older servers apply their own defaults.
        if let Some(mt) = memory_type {
            body["memory_type"] = serde_json::Value::String(mt.to_string());
        }
        if let Some(imp) = importance {
            body["importance"] = serde_json::json!(imp);
        }

        #[derive(Deserialize)]
        struct RememberResp {
            id: String,
        }

        let resp: RememberResp = self
            .authed(self.client.post(format!("{}/remember", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        Ok(resp.id)
    }

    /// Delete a memory by ID.
    pub async fn forget(&self, id: &str) -> Result<(), String> {
        let resp = self
            .authed(self.client.delete(format!("{}/forget", self.base_url)))
            .query(&[("id", id)])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        Ok(())
    }

    /// Room recall — memories linked to a room.
    pub async fn room_recall(
        &self,
        room_id: &str,
        limit: usize,
    ) -> Result<Vec<RecallResult>, String> {
        let body = serde_json::json!({
            "room_id": room_id,
            "query": "",
            "limit": limit,
        });

        self.authed(self.client.post(format!("{}/room/recall", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Chronological room memory listing (uteke >= 0.6.7, #569).
    ///
    /// Returns memories in a room ordered chronologically.
    /// Optional `author` filter restricts to memories from a specific namespace.
    pub async fn room_memories(
        &self,
        room_id: &str,
        limit: usize,
        author: Option<&str>,
    ) -> Result<Vec<UtekeMemory>, String> {
        let mut req = self.authed(self.client.get(format!("{}/room/memories", self.base_url)));
        req = req.query(&[("room_id", room_id), ("limit", &limit.to_string())]);
        if let Some(a) = author {
            req = req.query(&[("author", a)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// Room stats — memory count, participant count, and more.
    pub async fn room_stats(&self, room_id: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "room_id": room_id,
        });

        self.authed(self.client.post(format!("{}/room/stats", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Room summary — topic clustering + structured overview.
    pub async fn room_summary(&self, room_id: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "room_id": room_id,
        });

        self.authed(self.client.post(format!("{}/room/summary", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Room document — structured document from room memories.
    ///
    /// Prefers `POST /room/summary-document` (the canonical name since uteke
    /// #735 — the old `/room/document` route was renamed to avoid colliding
    /// with the existing `GET /room/summary`). On HTTP 404 (older servers
    /// that predate #735, e.g. the released `v0.8.0` tag), falls back to the
    /// legacy `POST /room/document`, which newer servers still accept but
    /// log a deprecation warning for. Both routes return the same payload.
    pub async fn room_document(&self, room_id: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "room_id": room_id,
        });

        // Canonical route (uteke >= #735, post-v0.8.0-tag develop).
        let resp = self
            .authed(
                self.client
                    .post(format!("{}/room/summary-document", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status().is_success() {
            return resp.json().await.map_err(|e| e.to_string());
        }

        // Anything other than 404 is a real failure — surface it with context.
        if resp.status() != reqwest::StatusCode::NOT_FOUND {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!(
                "/room/summary-document: server returned {status}: {text}"
            ));
        }

        // Legacy fallback: POST /room/document (canonical on v0.8.0, deprecated
        // alias on newer servers). `.json()` borrows `body`, so it's reusable.
        self.authed(self.client.post(format!("{}/room/document", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| format!("/room/document: {e}"))?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Delete a room by ID.
    pub async fn room_delete(&self, room_id: &str) -> Result<(), String> {
        let resp = self
            .authed(self.client.delete(format!("{}/room/delete", self.base_url)))
            .query(&[("room_id", room_id)])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        Ok(())
    }

    /// Create a new room.
    pub async fn room_create(
        &self,
        room_id: &str,
        title: Option<&str>,
        namespace: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({
            "room_id": room_id,
        });
        if let Some(t) = title {
            body["title"] = serde_json::Value::String(t.to_string());
        }
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        self.authed(self.client.post(format!("{}/room/create", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    // ── Tags ─────────────────────────────────────────────────────────────

    /// List tags with usage counts, optionally filtered by namespace.
    pub async fn list_tags(&self, namespace: Option<&str>) -> Result<Vec<TagInfo>, String> {
        let mut req = self.authed(self.client.get(format!("{}/tags", self.base_url)));
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    /// Rename a tag across a namespace.
    pub async fn rename_tag(
        &self,
        old: &str,
        new: &str,
        namespace: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({
            "old": old,
            "new": new,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        self.authed(self.client.post(format!("{}/tags/rename", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Delete a tag from a namespace.
    pub async fn delete_tag(
        &self,
        tag: &str,
        namespace: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({
            "tag": tag,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        self.authed(self.client.post(format!("{}/tags/delete", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    // ── Pin ──────────────────────────────────────────────────────────────

    /// Pin a memory by ID.
    pub async fn pin(&self, id: &str) -> Result<(), String> {
        let body = serde_json::json!({
            "id": id,
        });

        let resp = self
            .authed(self.client.post(format!("{}/pin", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        let _ = resp.text().await;
        Ok(())
    }

    /// Unpin a memory by ID.
    pub async fn unpin(&self, id: &str) -> Result<(), String> {
        let body = serde_json::json!({
            "id": id,
        });

        let resp = self
            .authed(self.client.post(format!("{}/unpin", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        let _ = resp.text().await;
        Ok(())
    }

    // ── Timeline ─────────────────────────────────────────────────────────

    /// Get timeline events for a memory.
    pub async fn timeline(&self, id: &str, limit: usize) -> Result<Vec<TimelineEvent>, String> {
        let resp = self
            .authed(self.client.get(format!("{}/timeline", self.base_url)))
            .query(&[("id", id), ("limit", &limit.to_string())])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    // ── Edges ────────────────────────────────────────────────────────────

    /// Get edges for a memory (outgoing + incoming).
    pub async fn edges(&self, id: &str) -> Result<EdgeList, String> {
        let resp = self
            .authed(self.client.get(format!("{}/edges", self.base_url)))
            .query(&[("id", id)])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    // ── Dream Cycle (maintenance pipeline) ───────────────────────────

    /// Run the dream cycle via HTTP (POST /dream).
    ///
    /// Triggers the full maintenance pipeline on the uteke server:
    /// lint → backlinks → dedup → orphans → compact → verify.
    /// The server handles the heavy lifting (embedding model, SQLite ops).
    pub async fn dream(
        &self,
        namespace: Option<&str>,
        dry_run: bool,
    ) -> Result<DreamReport, String> {
        let mut body = serde_json::json!({
            "dry_run": dry_run,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/dream", self.base_url)))
            .json(&body)
            .timeout(Duration::from_secs(300)) // 5 min timeout for large stores
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body_text = resp.text().await.unwrap_or_default();
            return Err(format!("server returned {status}: {body_text}"));
        }

        resp.json().await.map_err(|e| e.to_string())
    }

    // ── Documents (uteke-serve /doc/*) ─────────────────────────────────
    //
    // Since uteke v0.7.0 (#614) documents are GLOBAL — unique slugs across all
    // namespaces. These methods send no `namespace`. Callers MUST gate access
    // on `crate::MIN_UTEKE_FOR_DOCS` ("0.7.1") so older servers (where docs
    // were namespace-scoped) never receive ambiguous global-slug requests.

    /// List documents via POST /doc/list.
    ///
    /// `roots_only` returns only top-level documents (parent_id IS NULL).
    /// `parent` returns direct children of a specific document.
    pub async fn doc_list(
        &self,
        limit: Option<usize>,
        roots_only: Option<bool>,
        parent: Option<&str>,
    ) -> Result<Vec<UtekeDoc>, String> {
        let mut body = serde_json::json!({});
        if let Some(limit) = limit {
            body["limit"] = serde_json::json!(limit);
        }
        if let Some(true) = roots_only {
            body["roots_only"] = serde_json::json!(true);
        }
        if let Some(pid) = parent {
            body["parent"] = serde_json::Value::String(pid.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/list", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/list").await
    }

    /// Get a single document via POST /doc/get.
    ///
    /// Accepts either `slug` or `id`. Returns full document with content.
    pub async fn doc_get(&self, slug: Option<&str>, id: Option<&str>) -> Result<UtekeDoc, String> {
        let mut body = serde_json::json!({});
        if let Some(s) = slug {
            body["slug"] = serde_json::Value::String(s.to_string());
        }
        if let Some(i) = id {
            body["id"] = serde_json::Value::String(i.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/get", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/get").await
    }

    /// Create a document via POST /doc/create.
    pub async fn doc_create(
        &self,
        slug: &str,
        title: &str,
        content: &str,
        tags: &[String],
        parent: Option<&str>,
    ) -> Result<UtekeDoc, String> {
        let mut body = serde_json::json!({
            "slug": slug,
            "title": title,
            "content": content,
            "tags": tags,
        });
        if let Some(pid) = parent {
            body["parent"] = serde_json::Value::String(pid.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/create", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/create").await
    }

    /// Update an existing document via POST /doc/update.
    pub async fn doc_update(
        &self,
        id_or_slug: &str,
        title: Option<&str>,
        content: Option<&str>,
        tags: Option<&[String]>,
        metadata: Option<&serde_json::Value>,
    ) -> Result<UtekeDoc, String> {
        let mut body = serde_json::json!({});
        // UUID (36 chars, hex+dashes) → id; otherwise → slug.
        let is_uuid = id_or_slug.len() == 36
            && id_or_slug.as_bytes().iter().enumerate().all(|(i, b)| {
                b == &b'-' && (i == 8 || i == 13 || i == 18 || i == 23) || b.is_ascii_hexdigit()
            });
        if is_uuid {
            body["id"] = serde_json::Value::String(id_or_slug.to_string());
        } else {
            body["slug"] = serde_json::Value::String(id_or_slug.to_string());
        }
        if let Some(t) = title {
            body["title"] = serde_json::Value::String(t.to_string());
        }
        if let Some(c) = content {
            body["content"] = serde_json::Value::String(c.to_string());
        }
        if let Some(tg) = tags {
            body["tags"] = serde_json::json!(tg);
        }
        if let Some(md) = metadata {
            body["metadata"] = md.clone();
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/update", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/update").await
    }

    /// Search documents via POST /doc/search (hybrid semantic + FTS).
    pub async fn doc_search(
        &self,
        query: &str,
        limit: Option<usize>,
        mode: Option<&str>,
    ) -> Result<Vec<DocSearchHit>, String> {
        let mut body = serde_json::json!({
            "query": query,
        });
        if let Some(limit) = limit {
            body["limit"] = serde_json::json!(limit);
        }
        if let Some(m) = mode {
            body["mode"] = serde_json::Value::String(m.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/search", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/search").await
    }

    /// Delete a document via DELETE /doc/delete.
    ///
    /// Must provide either `id` or `slug` as query parameter.
    pub async fn doc_delete(&self, id: Option<&str>, slug: Option<&str>) -> Result<(), String> {
        let mut req = self.authed(self.client.delete(format!("{}/doc/delete", self.base_url)));
        if let Some(i) = id {
            req = req.query(&[("id", i)]);
        }
        if let Some(s) = slug {
            req = req.query(&[("slug", s)]);
        }

        let resp = req.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("server returned {}", resp.status()));
        }

        let _ = resp.text().await;
        Ok(())
    }

    /// Move/reparent a document via POST /doc/move.
    pub async fn doc_move(
        &self,
        id: Option<&str>,
        slug: Option<&str>,
        new_parent: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({});
        if let Some(i) = id {
            body["id"] = serde_json::Value::String(i.to_string());
        }
        if let Some(s) = slug {
            body["slug"] = serde_json::Value::String(s.to_string());
        }
        if let Some(np) = new_parent {
            body["new_parent"] = serde_json::Value::String(np.to_string());
        }

        let resp = self
            .authed(self.client.post(format!("{}/doc/move", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/doc/move").await
    }

    /// Cross-entity linking: documents that reference a memory (POST /memory/doc-refs).
    pub async fn memory_doc_refs(&self, memory_id: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "memory_id": memory_id,
        });

        self.authed(
            self.client
                .post(format!("{}/memory/doc-refs", self.base_url)),
        )
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
    }

    /// Cross-entity linking: memories that reference a document (POST /doc/mem-refs).
    pub async fn doc_mem_refs(&self, doc_slug: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "doc_slug": doc_slug,
        });

        self.authed(self.client.post(format!("{}/doc/mem-refs", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Submit trust feedback on a memory (POST /memory/feedback).
    /// `feedback` must be "helpful" or "unhelpful".
    pub async fn memory_feedback(
        &self,
        id: &str,
        feedback: &str,
    ) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({
            "id": id,
            "feedback": feedback,
        });
        let resp = self
            .authed(
                self.client
                    .post(format!("{}/memory/feedback", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        Self::json_checked(resp, "/memory/feedback").await
    }

    // ─────────────────────────────────────────────────────────────
    // Lifecycle endpoints (uteke ≥ 0.13.0) — issue #227, #228
    // ─────────────────────────────────────────────────────────────

    /// Get lifecycle status: counts of active vs deprecated memories.
    /// (GET /lifecycle/status)
    pub async fn lifecycle_status(
        &self,
        namespace: Option<&str>,
    ) -> Result<LifecycleStatus, String> {
        let mut req = self.authed(
            self.client
                .get(format!("{}/lifecycle/status", self.base_url)),
        );
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }
        req.send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Run lifecycle cycle: deprecate aged memories, prune expired ones.
    /// (POST /lifecycle/cycle)
    pub async fn lifecycle_cycle(
        &self,
        namespace: Option<&str>,
    ) -> Result<LifecycleCycleResult, String> {
        let mut body = serde_json::json!({});
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        self.authed(
            self.client
                .post(format!("{}/lifecycle/cycle", self.base_url)),
        )
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
    }

    /// Promote (restore) a deprecated memory back to active.
    /// (POST /lifecycle/promote)
    pub async fn lifecycle_promote(&self, id: &str) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({ "id": id });
        self.authed(
            self.client
                .post(format!("{}/lifecycle/promote", self.base_url)),
        )
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
    }

    /// List deprecated memories (the recycle bin).
    /// (GET /lifecycle/deprecated)
    pub async fn lifecycle_deprecated(
        &self,
        namespace: Option<&str>,
        limit: u32,
    ) -> Result<DeprecatedListResponse, String> {
        let mut req = self.authed(
            self.client
                .get(format!("{}/lifecycle/deprecated", self.base_url)),
        );
        if let Some(ns) = namespace {
            req = req.query(&[("namespace", ns)]);
        }
        req = req.query(&[("limit", limit)]);
        req.send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Find orphaned memories (no room, no edges).
    /// (POST /orphans)
    pub async fn find_orphans(&self, namespace: Option<&str>) -> Result<Vec<OrphanMemory>, String> {
        let mut body = serde_json::json!({});
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        self.authed(self.client.post(format!("{}/orphans", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    /// Consolidate (merge) similar/duplicate memories.
    /// Always called with dry_run=true from Corin for preview mode.
    /// (POST /consolidate)
    pub async fn consolidate(
        &self,
        threshold: Option<f64>,
        dry_run: bool,
        namespace: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({ "dry_run": dry_run });
        if let Some(t) = threshold {
            body["threshold"] = serde_json::json!(t);
        }
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        self.authed(self.client.post(format!("{}/consolidate", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())
    }

    // ── Endpoint Gap: PUT /memory — update memory (#216) ──────────────

    #[allow(clippy::too_many_arguments)]
    pub async fn memory_update(
        &self,
        id: &str,
        content: Option<&str>,
        tags: Option<&[String]>,
        metadata: Option<&serde_json::Value>,
        importance: Option<f64>,
        pinned: Option<bool>,
        memory_type: Option<&str>,
        namespace: Option<&str>,
        content_type: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({ "id": id });
        if let Some(c) = content {
            body["content"] = serde_json::Value::String(c.to_string());
        }
        if let Some(tg) = tags {
            body["tags"] = serde_json::json!(tg);
        }
        if let Some(md) = metadata {
            body["metadata"] = md.clone();
        }
        if let Some(imp) = importance {
            body["importance"] = serde_json::json!(imp);
        }
        if let Some(p) = pinned {
            body["pinned"] = serde_json::json!(p);
        }
        if let Some(mt) = memory_type {
            body["memory_type"] = serde_json::Value::String(mt.to_string());
        }
        if let Some(ns) = namespace {
            // Plain namespace move (#1181) — single UPDATE, no re-embed.
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        if let Some(ct) = content_type {
            body["content_type"] = serde_json::Value::String(ct.to_string());
        }
        let resp = self
            .authed(self.client.put(format!("{}/memory", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        Ok(resp)
    }

    // ── Endpoint Gap: POST /room/remember (#216) ─────────────────────

    pub async fn room_remember(
        &self,
        room_id: &str,
        content: &str,
        tags: &[String],
        namespace: Option<&str>,
        memory_type: Option<&str>,
        author: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let mut body = serde_json::json!({
            "room_id": room_id,
            "content": content,
            "tags": tags,
        });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        if let Some(mt) = memory_type {
            body["type"] = serde_json::Value::String(mt.to_string());
        }
        if let Some(a) = author {
            body["author"] = serde_json::Value::String(a.to_string());
        }
        let resp = self
            .authed(self.client.post(format!("{}/room/remember", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        Ok(resp)
    }

    // ── Endpoint Gap: POST /import (#216) ────────────────────────────

    pub async fn import(
        &self,
        jsonl_content: &str,
        namespace: Option<&str>,
    ) -> Result<ImportResult, String> {
        let mut body = serde_json::json!({ "content": jsonl_content });
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        let resp = self
            .authed(self.client.post(format!("{}/import", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: serde_json::Value = Self::json_checked(resp, "/import").await?;
        Ok(ImportResult {
            imported: val.get("imported").and_then(|v| v.as_u64()).unwrap_or(0),
            skipped: val.get("skipped").and_then(|v| v.as_u64()).unwrap_or(0),
        })
    }

    // ── Endpoint Gap: GET /export (#216) ─────────────────────────────

    pub async fn export(&self, namespace: Option<&str>) -> Result<String, String> {
        let url = match namespace {
            Some(ns) => format!("{}/export?namespace={}", self.base_url, ns),
            None => format!("{}/export", self.base_url),
        };
        let resp = self
            .authed(self.client.get(&url))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        Ok(resp)
    }

    // ── Endpoint Gap: POST /context (#216) ───────────────────────────

    pub async fn context(&self, namespace: Option<&str>) -> Result<String, String> {
        let mut body = serde_json::json!({});
        if let Some(ns) = namespace {
            body["namespace"] = serde_json::Value::String(ns.to_string());
        }
        let resp = self
            .authed(self.client.post(format!("{}/context", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: serde_json::Value = Self::json_checked(resp, "/context").await?;
        let ctx = val
            .get("context")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        Ok(ctx)
    }

    // ── Endpoint Gap: Room-Document linking (#231) ───────────────────

    pub async fn room_doc_list(&self, room_id: &str) -> Result<Vec<String>, String> {
        let body = serde_json::json!({ "room_id": room_id });
        let resp = self
            .authed(
                self.client
                    .post(format!("{}/room/document/list", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: serde_json::Value = Self::json_checked(resp, "/room/document/list").await?;
        let slugs = val
            .get("doc_slugs")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        Ok(slugs)
    }

    pub async fn room_doc_add(&self, room_id: &str, doc_slug: &str) -> Result<(), String> {
        let body = serde_json::json!({ "room_id": room_id, "doc_slug": doc_slug });
        let resp = self
            .authed(
                self.client
                    .put(format!("{}/room/document/add", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        let _ = resp.bytes().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn room_doc_remove(&self, room_id: &str, doc_slug: &str) -> Result<(), String> {
        let body = serde_json::json!({ "room_id": room_id, "doc_slug": doc_slug });
        let resp = self
            .authed(
                self.client
                    .delete(format!("{}/room/document/remove", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        let _ = resp.bytes().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn doc_room_list(&self, doc_slug: &str) -> Result<Vec<String>, String> {
        let body = serde_json::json!({ "doc_slug": doc_slug });
        let resp = self
            .authed(self.client.post(format!("{}/doc/room/list", self.base_url)))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: serde_json::Value = Self::json_checked(resp, "/doc/room/list").await?;
        let rooms = val
            .get("room_ids")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        Ok(rooms)
    }
}

// ─────────────────────────────────────────────────────────────────
// Lifecycle types (uteke ≥ 0.13.0)
// ─────────────────────────────────────────────────────────────────

/// Response from GET /lifecycle/status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifecycleStatus {
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub deprecated: usize,
    #[serde(default)]
    pub pruned: usize,
}

/// One deprecated-memory entry from GET /lifecycle/deprecated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeprecatedMemoryInfo {
    pub id: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub memory_type: String,
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub importance: f64,
    #[serde(default)]
    pub deprecated_at: Option<String>,
    #[serde(default)]
    pub deprecate_reason: Option<String>,
}

/// Response from GET /lifecycle/deprecated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeprecatedListResponse {
    #[serde(default)]
    pub deprecated: Vec<DeprecatedMemoryInfo>,
    #[serde(default)]
    pub count: usize,
}

/// Response from POST /lifecycle/cycle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifecycleCycleResult {
    #[serde(default)]
    pub deprecated: usize,
    #[serde(default)]
    pub pruned: usize,
    #[serde(default)]
    pub skipped: usize,
}

/// Orphaned memory from POST /orphans.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrphanMemory {
    pub id: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub importance: f32,
    #[serde(default)]
    pub created_at: String,
}

// ── Import Result struct (#216) ─────────────────────────────────────────

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportResult {
    pub imported: u64,
    pub skipped: u64,
}
