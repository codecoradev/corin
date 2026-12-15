<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { graph as graphApi, uteke, utekeServer } from '../ts/ipc';
  import { kbdCombo } from '../utils/platform';
  import type { GraphData } from '../ts/types';
  import NamespaceFilter from './NamespaceFilter.svelte';
  import { capabilities } from '../stores/capabilities.svelte';
  import { pickColor, buildTagEdges, NODE_COLORS as COLORS } from './graph/graph-utils.ts';

  interface Props {
    onmemoryclick: (id: string) => void;
  }

  let { onmemoryclick }: Props = $props();

  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let loading = $state(true);
  let serverOnline = $state(false);
  let hoveredNode = $state<string | null>(null);
  let expandingNode = $state<string | null>(null);
  let totalNodesShown = $state(0);
  let totalEdgesShown = $state(0);

  // Namespace filter state. `null` = all namespaces selected.
  let selectedNamespaces = $state<string[] | null>(null);

  // Simulation state
  let W = 800;
  let H = 600;

  // Canvas color cache — resolved from CSS custom properties on mount so the
  // graph tracks the rest of the UI. Canvas can't read var() directly.
  let COL = {
    crust: '#1e1e2e',
    ink: '#cdd6f4',
    muted: '#6c7086',
    blue: '#89b4fa',
  };

  function resolveCanvasTokens(): void {
    const root = document.documentElement;
    const s = getComputedStyle(root);
    const get = (n: string, fb: string): string => s.getPropertyValue(n).trim() || fb;
    COL.crust = get('--color-crust', COL.crust);
    COL.ink = get('--color-text', COL.ink);
    COL.muted = get('--color-overlay', COL.muted);
    COL.blue = get('--color-blue', COL.blue);
  }

  interface SimNode {
    id: string;
    x: number; y: number; vx: number; vy: number;
    label: string;
    tags: string[];
    conns: number;
    expanded: boolean;      // has been expanded by user click?
    color: string;
  }

  interface SimEdge {
    source: string;
    target: string;
    weight: number;
  }

  let nodes: SimNode[] = [];
  let edges: SimEdge[] = [];
  let nodeId = new Map<string, number>();
  let expandedSet = new Set<string>();       // node IDs already expanded
  let knownSet = new Set<string>();           // node IDs in the graph
  let edgeSet = new Set<string>();            // "a|b" sorted pairs to dedup edges
  let raf = 0;
  let physicsActive = true;
  let calmFrames = 0;
  let needRedraw = true;
  let labelsVisible = $state(false); // default hidden (owner: avoid clutter); toggle or hover to reveal

  // Respect user's reduced-motion preference. When true, physics is
  // skipped entirely — nodes render at their initial positions and
  // the RAF loop only redraws on hover/expand, not continuously.
  const prefersReducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const INITIAL_SEED = 300; // owner: load banyak sekaligus (#298)
  const MAX_RENDER = 800;   // physics/canvas safety ceiling
  let visibleCount = $state(INITIAL_SEED);
  let fullPool: { id: string; content: string; tags: string[] }[] = [];
  let poolEdges: { source: string; target: string; weight: number }[] = [];
  let hasMoreNodes = $state(false);

  function loadMoreNodes() {
    visibleCount = Math.min(MAX_RENDER, visibleCount + 300);
    // Rebuild in-place from the already-fetched pool: no extra server hit.
    nodes = [];
    edges = [];
    nodeId.clear();
    edgeSet.clear();
    knownSet.clear();
    for (const m of fullPool.slice(0, visibleCount)) {
      addNode(m.id, m.content, m.tags);
    }
    for (const e of poolEdges) {
      if (nodeId.has(e.source) && nodeId.has(e.target)) {
        addEdge(e.source, e.target, e.weight ?? 0.5);
      }
    }
    hasMoreNodes = visibleCount < fullPool.length;
    totalNodesShown = nodes.length;
    totalEdgesShown = edges.length;
    // Iterations scale inversely with node count: O(n²) steps keep the
    // one-shot settle inside a reasonable sync budget on big graphs.
    settle(Math.max(80, Math.min(260, Math.round(90_000 / Math.max(60, nodes.length)))));
  }
  const EXPAND_LIMIT = 5;
  // Matches uteke memory/node IDs (UUID v7) used as fallback labels
  const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
  // ─── Initial seed: fetch recent memories ───────────────────────────
  async function loadSeed() {
    loading = true;
    // Reset graph state before repopulating (cora scan #30)
    nodes = [];
    edges = [];
    nodeId.clear();
    knownSet.clear();
    edgeSet.clear();
    expandedSet.clear();
    visibleCount = INITIAL_SEED;
    fullPool = [];
    poolEdges = [];
    try {
      // Check server status
      try {
        const status = await utekeServer.status();
        serverOnline = status.available;
      } catch {
        serverOnline = false;
      }

      let seedMemories: { id: string; content: string; tags: string[] }[] = [];
      let seedEdges: { source: string; target: string; weight: number }[] = [];

      if (serverOnline) {
        // Fetch the server graph (nodes + edges) once.
        // The backend returns real cosine edges when available, or a
        // tag-based fallback graph so connections are always present.
        try {
          // Pass the selected namespaces to the backend. `null` (all) and `[]`
          // (none) are distinct; the backend fans out across all namespaces
          // when no selection is passed.
          const sg = await utekeServer.graph(
            undefined,
            selectedNamespaces ?? undefined,
          );
          // Build the node pool from the server graph nodes. We only
          // seed INITIAL_SEED of them, but keep ALL edges that connect
          // the seeded nodes so lines appear on first paint.
          const serverNodeMap = new Map<
            string,
            { id: string; content: string; tags: string[]; memoryId?: string | null }
          >();
          for (const n of sg.nodes) {
            serverNodeMap.set(n.id, {
              id: n.id,
              // Memory nodes are labeled with the memory UUID server-side;
              // resolved to readable content below via memory_id.
              content: n.label ?? n.id,
              tags: n.entity_type ? [n.entity_type] : [],
              memoryId: (n as { memory_id?: string | null }).memory_id ?? null,
            });
          }
          seedMemories = [...serverNodeMap.values()];
          seedEdges = sg.edges.map(e => ({
            source: e.source,
            target: e.target,
            weight: e.weight ?? 0.5,
          }));
          // Pool > visibleCount? offer Load more (#298 owner request)
          fullPool = seedMemories;
          poolEdges = seedEdges;
          hasMoreNodes = seedMemories.length > visibleCount;

          // Enrich: the /graph endpoint only exposes entity_type (first tag).
          // Fetch full tags via /list so colors and labels are accurate.
          // Try all namespaces in parallel since memories may be spread.
          try {
            const namespaces = await uteke.namespaces();
            const tagMap = new Map<string, string[]>();
            const contentMap = new Map<string, string>();
            // Server caps /list at 100/page — paginate so every memory node in
            // the pool gets resolved (labels come from memory content, #298).
            const unresolved = new Set(seedMemories.map(m => m.id));
            for (const ns of namespaces.slice(0, 12)) {
              for (let page = 0; page < 10 && unresolved.size > 0; page++) {
                const batch = await uteke
                  .list({ namespace: ns, limit: 100, offset: page * 100 })
                  .catch(() => []);
                if (!batch.length) break;
                for (const m of batch) {
                  tagMap.set(m.id, m.tags ?? []);
                  // Memory-linked graph nodes carry the memory ID as their label
                  // (server ensure_node_for_memory labels = memory_id). Resolve a
                  // readable preview from the memory content itself (#298).
                  if (m.content && !contentMap.has(m.id)) contentMap.set(m.id, m.content);
                  unresolved.delete(m.id);
                }
                if (batch.length < 100) break;
              }
            }
            for (const m of seedMemories) {
              const full = tagMap.get(m.id);
              if (full && full.length) m.tags = full;
              const mem = m as { memoryId?: string | null };
              const c = contentMap.get(mem.memoryId ?? m.id);
              if (c && UUID_RE.test(m.content)) m.content = c;
            }
          } catch {
            // Tags enrichment is best-effort; entity_type is enough to draw.
          }
        } catch (err) {
          console.warn('[GraphView] utekeServer.graph() failed, trying recall()', err);
        }

        // Secondary fallback: recall() if graph endpoint returned nothing
        if (seedMemories.length === 0) {
          // The server may have memories in named namespaces (cto, hermes, etc.)
          // but /graph with no namespace returns 0. Try recalling across
          // all known namespaces.
          try {
            const namespaces = await uteke.namespaces();
            const nsResults = await Promise.all(
              namespaces.slice(0, 10).map(ns =>
                utekeServer.recall('knowledge memory code project idea', { namespace: ns, limit: 10 }).catch(() => [])
              )
            );
            for (const results of nsResults) {
              for (const m of results) {
                if (!seedMemories.some(s => s.id === m.id)) {
                  seedMemories.push({ id: m.id, content: m.content, tags: m.tags ?? [] });
                }
              }
            }
          } catch (err) {
            console.warn('[GraphView] namespace recall fallback failed', err);
          }

          // Last resort: recall without namespace
          if (seedMemories.length === 0) {
            try {
              const serverList = await utekeServer.recall('knowledge memory code project idea', { limit: INITIAL_SEED });
              seedMemories = serverList.map(m => ({
                id: m.id,
                content: m.content,
                tags: m.tags ?? [],
              }));
            } catch (err) {
              console.warn('[GraphView] recall() fallback failed', err);
            }
          }
        }
      }

      // Fallback: use local graph API
      if (seedMemories.length === 0) {
        try {
          const utekeReady = await uteke.available();
          const g: GraphData = utekeReady
            ? await uteke.graph({ limit: INITIAL_SEED })
            : await graphApi.getData({ limit: INITIAL_SEED });
          seedMemories = g.nodes.map(n => ({
            id: n.id,
            content: n.content,
            tags: n.tags ?? [],
          }));
          seedEdges = g.edges.map(e => ({
            source: e.source,
            target: e.target,
            weight: 0.5,
          }));
        } catch (err) {
          console.warn('[GraphView] local graph fallback failed', err);
        }
      }

      // ── Synthetic edge generation (client-side fallback) ──────────
      // If the backend returned no edges (cosine not yet computed,
      // server offline, etc.), derive edges from shared tags so the
      // graph is always visually connected on first paint.
      if (seedEdges.length === 0 && seedMemories.length > 1) {
        seedEdges = buildTagEdges(seedMemories, 3);
      }

      // Prioritise nodes that appear in edges so the seed graph is densely
      // connected on first paint. Nodes with no edges are still included (as
      // a tail) so isolated memories remain discoverable.
      const edgeDegree = new Map<string, number>();
      for (const e of seedEdges) {
        edgeDegree.set(e.source, (edgeDegree.get(e.source) ?? 0) + 1);
        edgeDegree.set(e.target, (edgeDegree.get(e.target) ?? 0) + 1);
      }
      const seedPool = [...seedMemories].sort((a, b) =>
        (edgeDegree.get(b.id) ?? 0) - (edgeDegree.get(a.id) ?? 0),
      );
      fullPool = seedPool; // persisted for loadMore
      poolEdges = [...seedEdges];

      // Add seed nodes (only INITIAL_SEED become visible)
      const seededIds = new Set<string>();
      for (const m of seedPool.slice(0, visibleCount)) {
        if (addNode(m.id, m.content, m.tags)) seededIds.add(m.id);
      }

      // Add edges that connect the seeded nodes so lines appear on first paint.
      // Edges referencing not-yet-seeded nodes are skipped here (the count
      // stays accurate and they'll be discovered via expandNode later).
      for (const e of seedEdges) {
        if (seededIds.has(e.source) && seededIds.has(e.target)) {
          addEdge(e.source, e.target, e.weight);
        }
      }
    } catch (err) {
      console.error('[GraphView] loadSeed() failed', err);
    }
    loading = false;
    physicsActive = !prefersReducedMotion;
    calmFrames = 0;
    needRedraw = true;
    updateCounts();
  }

  // ─── Node / Edge management ────────────────────────────────────────
  function addNode(id: string, content: string, tags: string[]): boolean {
    if (knownSet.has(id)) return false;
    knownSet.add(id);
    const angle = (nodes.length / Math.max(1, nodes.length + 1)) * Math.PI * 2;
    const r = Math.min(W, H) * (0.15 + Math.random() * 0.15);
    const idx = nodes.length;
    nodeId.set(id, idx);
    nodes.push({
      id,
      x: W / 2 + Math.cos(angle) * r + (Math.random() - 0.5) * 40,
      y: H / 2 + Math.sin(angle) * r + (Math.random() - 0.5) * 40,
      vx: 0, vy: 0,
      label: content.slice(0, 30),
      tags: tags ?? [],
      conns: 0,
      expanded: false,
      color: pickColor(tags),
    });
    return true;
  }

  function addEdge(source: string, target: string, weight: number): boolean {
    if (source === target) return false;
    const key = source < target ? `${source}|${target}` : `${target}|${source}`;
    if (edgeSet.has(key)) return false;
    edgeSet.add(key);
    edges.push({ source, target, weight });

    // Update conn count
    const si = nodeId.get(source);
    const ti = nodeId.get(target);
    if (si !== undefined) nodes[si].conns++;
    if (ti !== undefined) nodes[ti].conns++;
    return true;
  }

  // ─── Expand: single click on a node ────────────────────────────────
  async function expandNode(id: string) {
    if (expandedSet.has(id)) return;  // already expanded
    expandingNode = id;
    needRedraw = true;

    try {
      const neighbors = await uteke.neighbors(id, EXPAND_LIMIT);
      const si = nodeId.get(id);
      if (si !== undefined) nodes[si].expanded = true;
      expandedSet.add(id);

      let added = 0;
      for (const nb of neighbors) {
        const isNew = addNode(nb.id, nb.content, nb.tags);
        addEdge(id, nb.id, nb.score ?? 0.5);
        if (isNew) added++;
      }

      if (added > 0 || neighbors.length > 0) {
        settle(140);
      }
      updateCounts();
    } catch {
      // neighbors not available — mark as expanded anyway
      expandedSet.add(id);
      const si = nodeId.get(id);
      if (si !== undefined) nodes[si].expanded = true;
    }

    expandingNode = null;
    needRedraw = true;
  }

  function updateCounts() {
    totalNodesShown = nodes.length;
    totalEdgesShown = edges.length;
  }

  // ─── Drawing ───────────────────────────────────────────────────────
  function draw(ctx: CanvasRenderingContext2D) {
    ctx.fillStyle = COL.crust;
    ctx.fillRect(0, 0, W, H);
    if (!nodes.length) return;

    // Draw edges
    for (const e of edges) {
      const ai = nodeId.get(e.source), bi = nodeId.get(e.target);
      if (ai === undefined || bi === undefined) continue;
      const a = nodes[ai], b = nodes[bi];
      const hi = hoveredNode === a.id || hoveredNode === b.id;
      ctx.strokeStyle = hi ? COL.blue : COL.blue + '73';
      ctx.lineWidth = hi ? 3 : 1.5;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }

    // Draw nodes
    for (const n of nodes) {
      const hi = hoveredNode === n.id;
      const isExpanding = expandingNode === n.id;
      const r = Math.max(3, Math.min(10, 3 + n.conns * 0.8));

      // Expansion ring for expanded nodes
      if (n.expanded) {
        ctx.beginPath();
        ctx.arc(n.x, n.y, r + 4, 0, 6.283);
        ctx.strokeStyle = n.color + '55';
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }

      // Hover halo
      if (hi || isExpanding) {
        ctx.beginPath();
        ctx.arc(n.x, n.y, r + 6, 0, 6.283);
        ctx.fillStyle = n.color + '22';
        ctx.fill();
      }

      // Static affordance ring for clickable, not-yet-expanded nodes.
      // (The animated pulse forced a full-canvas redraw every frame —
      // jank with labels on; a dashed ring reads the same when idle.)
      if (!n.expanded && !isExpanding && !hi) {
        ctx.beginPath();
        ctx.arc(n.x, n.y, r + 2.5, 0, 6.283);
        ctx.setLineDash([2, 3]);
        ctx.strokeStyle = COL.blue + '66';
        ctx.lineWidth = 1;
        ctx.stroke();
        ctx.setLineDash([]);
      }

      // Node circle
      ctx.beginPath();
      ctx.arc(n.x, n.y, r, 0, 6.283);
      ctx.fillStyle = hi ? COL.ink : n.color;
      ctx.fill();

      // Label: always visible by default (audit HIGH) — halo for readability
      if (labelsVisible || hi) {
        ctx.font = '11px -apple-system, sans-serif';
        ctx.textAlign = 'center';
        const label = n.label.length > 30 ? n.label.slice(0, 27) + '…' : n.label;
        ctx.lineWidth = 3;
        ctx.strokeStyle = COL.crust;
        ctx.strokeText(label, n.x, n.y - r - 5);
        ctx.fillStyle = hi ? COL.ink : COL.muted;
        ctx.fillText(label, n.x, n.y - r - 5);
      }

      // Expanding spinner
      if (isExpanding) {
        ctx.font = '10px -apple-system, sans-serif';
        ctx.fillStyle = COL.blue;
        ctx.textAlign = 'center';
        ctx.fillText('…', n.x, n.y - r - 5);
      }
    }
  }

  // ─── Fit view (audit: graph not auto-fit/centered) ─────────────────
  function fitView() {
    if (!nodes.length) return;
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const n of nodes) {
      if (n.x < minX) minX = n.x;
      if (n.x > maxX) maxX = n.x;
      if (n.y < minY) minY = n.y;
      if (n.y > maxY) maxY = n.y;
    }
    const bw = Math.max(1, maxX - minX);
    const bh = Math.max(1, maxY - minY);
    const cx = (minX + maxX) / 2;
    const cy = (minY + maxY) / 2;
    const scale = Math.min(2.5, Math.max(0.2, Math.min((W * 0.8) / bw, (H * 0.8) / bh)));
    for (const n of nodes) {
      n.x = W / 2 + (n.x - cx) * scale;
      n.y = H / 2 + (n.y - cy) * scale;
    }
    needRedraw = true;
  }

  // ─── Physics ───────────────────────────────────────────────────────
  /** One integration step; returns total velocity (settle metric). */
  function physicsStep(): number {
    let totalV = 0;

    // Repulsion (O(n²) but fine for <200 nodes)
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const a = nodes[i], b = nodes[j];
        let dx = b.x - a.x, dy = b.y - a.y;
        let d2 = dx * dx + dy * dy;
        if (d2 < 1) { d2 = 1; dx = Math.random(); dy = Math.random(); }
        const d = Math.sqrt(d2);
        const f = 1800 / d2;
        a.vx -= (dx / d) * f; a.vy -= (dy / d) * f;
        b.vx += (dx / d) * f; b.vy += (dy / d) * f;
      }
    }

    // Spring (edges)
    for (const e of edges) {
      const ai = nodeId.get(e.source), bi = nodeId.get(e.target);
      if (ai === undefined || bi === undefined) continue;
      const a = nodes[ai], b = nodes[bi];
      const dx = b.x - a.x, dy = b.y - a.y;
      const d = Math.sqrt(dx * dx + dy * dy) || 1;
      const f = (d - 100) * 0.03;
      a.vx += (dx / d) * f; a.vy += (dy / d) * f;
      b.vx -= (dx / d) * f; b.vy -= (dy / d) * f;
    }

    // Apply velocity + damping + center gravity
    for (const p of nodes) {
      p.vx += (W / 2 - p.x) * 0.002;
      p.vy += (H / 2 - p.y) * 0.002;
      p.vx *= 0.72;
      p.vy *= 0.72;
      totalV += Math.abs(p.vx) + Math.abs(p.vy);
      p.x = Math.max(15, Math.min(W - 15, p.x + p.vx));
      p.y = Math.max(15, Math.min(H - 15, p.y + p.vy));
    }
    return totalV;
  }

  /**
   * Pre-run the simulation synchronously so the graph paints settled and
   * calm — no entry animation, no live jitter. Replaces the old
   * physicsActive heat-up that bounced nodes into place on screen.
   */
  function settle(iterations: number) {
    if (prefersReducedMotion) {
      physicsActive = false;
      untrack(() => fitView());
      needRedraw = true;
      return;
    }
    for (let i = 0; i < iterations; i++) physicsStep();
    physicsActive = false;
    calmFrames = 0;
    untrack(() => fitView());
    needRedraw = true;
  }

  function tick() {
    const canvas = canvasEl;
    if (!canvas) { raf = requestAnimationFrame(tick); return; }
    if (canvas.width !== W) canvas.width = W;
    if (canvas.height !== H) canvas.height = H;
    const ctx = canvas.getContext('2d');
    if (!ctx) { raf = requestAnimationFrame(tick); return; }

    if (physicsActive && nodes.length > 0) {
      const totalV = physicsStep();
      const settleThreshold = Math.max(1.5, nodes.length * 0.15);
      if (totalV < settleThreshold) {
        calmFrames++;
        if (calmFrames > 10) {
          physicsActive = false;
          untrack(() => fitView());
        }
      } else {
        calmFrames = 0;
      }
      needRedraw = true;
    }

    // Redraw only on demand. (The old pulse check forced a full-canvas
    // redraw at 60fps whenever an un-expanded node existed — with labels
    // on and hundreds of nodes that was the render jank.)
    if (needRedraw) {
      draw(ctx);
      if (!physicsActive) needRedraw = false;
    }

    raf = requestAnimationFrame(tick);
  }

  // ─── Mouse interaction ─────────────────────────────────────────────
  let clickTimer: ReturnType<typeof setTimeout> | null = null;
  const DOUBLE_CLICK_MS = 280;

  function getCanvasPoint(e: MouseEvent): { x: number; y: number } | null {
    const canvas = canvasEl;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    const sx = canvas.width / rect.width;
    const sy = canvas.height / rect.height;
    return {
      x: (e.clientX - rect.left) * sx,
      y: (e.clientY - rect.top) * sy,
    };
  }

  function findNodeAt(x: number, y: number): string | null {
    for (let i = nodes.length - 1; i >= 0; i--) {
      const n = nodes[i];
      const r = Math.max(3, Math.min(10, 3 + n.conns * 0.8));
      if ((n.x - x) ** 2 + (n.y - y) ** 2 < (r + 4) ** 2) {
        return n.id;
      }
    }
    return null;
  }

  function onMouseMove(e: MouseEvent) {
    const pt = getCanvasPoint(e);
    if (!pt) return;
    const prev = hoveredNode;
    hoveredNode = findNodeAt(pt.x, pt.y);
    if (prev !== hoveredNode) needRedraw = true;
    const canvas = canvasEl;
    if (canvas) canvas.style.cursor = hoveredNode ? 'pointer' : 'default';
  }

  function onCanvasClick(e: MouseEvent) {
    const pt = getCanvasPoint(e);
    if (!pt) return;
    const id = findNodeAt(pt.x, pt.y);
    if (!id) return;

    // Double-click detection
    if (clickTimer) {
      // This is a double-click → open detail
      clearTimeout(clickTimer);
      clickTimer = null;
      onmemoryclick(id);
      return;
    }

    // Single click — wait to see if it becomes a double-click
    clickTimer = setTimeout(() => {
      clickTimer = null;
      expandNode(id);
    }, DOUBLE_CLICK_MS);
  }

  // ─── Lifecycle ─────────────────────────────────────────────────────
  // Reload the graph when the namespace selection changes (debounced so
  // rapid toggling doesn't fire a request per click).
  let reloadTimer: ReturnType<typeof setTimeout> | null = null;
  $effect(() => {
    selectedNamespaces; // track dependency
    // Skip reloads while flags are unknown or graph is unsupported —
    // fire-and-forget refresh() is untracked, caps read is the gate.
    const f = capabilities().features;
    if (capabilities().caps === null || f?.graph === false) return;
    if (reloadTimer) clearTimeout(reloadTimer);
    reloadTimer = setTimeout(() => loadSeed(), 220);
  });

  onMount(() => {
    // Flags gate all data loads below: fetch before the first loadSeed —
    // otherwise unsupported backends still got 404s (Cora review round 8).
    void capabilities().refresh();
    resolveCanvasTokens();
  });

  // Canvas wiring runs when the canvas actually exists — on a cold start
  // caps is null, so the canvas (inside the gated {:else} branch) mounts
  // only after the flags resolve (Cora review round 9).
  $effect(() => {
    const canvas = canvasEl;
    if (!canvas || !canvas.parentElement) return;
    W = canvas.parentElement.clientWidth || 800;
    H = canvas.parentElement.clientHeight || 600;

    const ro = new ResizeObserver(() => {
      const p = canvas.parentElement;
      if (p) {
        const nw = p.clientWidth, nh = p.clientHeight;
        if (nw > 0 && nh > 0 && (nw !== W || nh !== H)) {
          W = nw; H = nh;
          settle(140);
        }
      }
    });
    ro.observe(canvas.parentElement);

    raf = requestAnimationFrame(tick);
    void capabilities().refresh().then((f) => {
      // First load waits for the flags: an unsupported backend must not
      // fire the 404-producing requests at all.
      if (f?.graph !== false) loadSeed();
    });
    return () => { ro.disconnect(); cancelAnimationFrame(raf); };
  });
</script>

<div class="graph-view">
  {#if capabilities().caps === null}
    <!-- Flags not fetched yet: block data loads entirely until known —
         a 404 from an unsupported backend is exactly what the gate exists
         to prevent (Cora review round 8). -->
    <div class="graph-unsupported">
      <p class="unsupported-title">Checking backend capabilities…</p>
    </div>
  {:else if !capabilities().features?.graph}
    <div class="graph-unsupported">
      <p class="unsupported-title">Graph is not available on this backend</p>
      <p class="unsupported-hint">
        The connected server{capabilities().caps?.unauthorized ? ' rejected the request (check your token)' : capabilities().caps?.reachable === false ? ' is unreachable' : ' does not expose the graph API'}. Switch to a local uteke connection in Settings → Connections.
      </p>
    </div>
  {:else}
  <div class="graph-toolbar">
    {#if !loading && totalNodesShown > 0}
      <span class="graph-info">{totalNodesShown} node{totalNodesShown === 1 ? '' : 's'} · {totalEdgesShown} edge{totalEdgesShown === 1 ? '' : 's'}</span>
      {#if serverOnline}
        <span class="mode-tag semantic">Semantic</span>
      {:else}
        <span class="mode-tag local">Local</span>
      {/if}
      <span class="hint-text">Single-click a node to expand neighbors · double-click to open detail</span>
    {/if}
    <div class="toolbar-spacer"></div>
    {#if hasMoreNodes}
      <button class="graph-btn" onclick={loadMoreNodes} title="Load 300 more nodes">+ Load more</button>
    {/if}
    <button class="graph-btn" onclick={() => fitView()} title="Fit graph to view">⤢ Fit</button>
    <button
      class="graph-btn"
      title={labelsVisible ? 'Hide labels' : 'Show labels'}
      onclick={() => { labelsVisible = !labelsVisible; needRedraw = true; }}
    >{labelsVisible ? 'Labels on' : 'Labels off'}</button>
    <NamespaceFilter selected={selectedNamespaces} onchange={(ns) => (selectedNamespaces = ns)} />
  </div>
  <div class="graph-legend">
    <span class="legend-item"><span class="legend-dot" style="background: var(--accent)"></span> memory</span>
    <span class="legend-item"><span class="legend-dot" style="background: var(--text-muted)"></span> isolated</span>
    <span class="legend-item"><span class="legend-line"></span> connection</span>
  </div>
  <div class="canvas-wrap">
    <canvas
      bind:this={canvasEl}
      style="width:100%;height:100%;display:block;"
      onmousemove={onMouseMove}
      onclick={onCanvasClick}
      onmouseleave={() => { if (hoveredNode) { hoveredNode = null; needRedraw = true; } }}
    ></canvas>
    {#if loading}
      <div class="overlay">Loading graph...</div>
    {:else if totalNodesShown === 0}
      <div class="overlay">
        <p>No memories to visualize yet.</p>
        <p class="overlay-hint">Save a memory ({kbdCombo('N')}) — edges appear automatically as related memories accumulate.</p>
      </div>
    {/if}
  </div>
  {/if}
</div>

<style>
  .graph-unsupported {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    padding: 24px;
  }
  .unsupported-title {
    font-weight: 600;
    color: var(--text-primary);
  }
  .unsupported-hint {
    font-size: 0.85rem;
    color: var(--text-muted);
    max-width: 420px;
  }
  .graph-view { position: absolute; inset: 0; display: flex; flex-direction: column; overflow: hidden; }
  .graph-btn {
    padding: 4px 10px;
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text-secondary);
    font-size: 0.72rem;
    cursor: pointer;
    transition: background 0.15s var(--ease-out);
  }
  .graph-btn:hover { background: var(--bg-hover); color: var(--text-primary); }

  .graph-legend {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 8px 16px 6px;
    font-size: 0.68rem;
    color: var(--text-muted);
  }
  .legend-item { display: inline-flex; align-items: center; gap: 5px; }
  .legend-dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
  .legend-line { width: 14px; height: 0; border-top: 2px solid var(--color-blue); display: inline-block; }

  .graph-toolbar { padding: 8px 16px; display: flex; gap: 10px; align-items: center; border-bottom: 1px solid var(--border); }
  .toolbar-spacer { flex: 1; }
  .graph-info { font-size: 0.8rem; color: var(--text-muted); }
  .hint-text { font-size: 0.72rem; color: var(--text-secondary); opacity: 0.75; }
  .mode-tag { font-size: 0.7rem; padding: 2px 8px; border-radius: var(--radius-sm); font-weight: 600; }
  .mode-tag.semantic { background: var(--color-green-bg); color: var(--green); }
  .mode-tag.local { background: var(--color-teal-bg); color: var(--teal); }
  .canvas-wrap { flex: 1; position: relative; overflow: hidden; }
  .overlay { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.35rem; text-align: center; color: var(--text-muted); pointer-events: none; }
  .overlay .overlay-hint { font-size: 0.78rem; opacity: 0.7; max-width: 380px; }
</style>
