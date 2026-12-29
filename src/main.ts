import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { HoverCoords, MapViewport } from "./canvas/MapViewport";
import "./styles.css";
import { LoadProgress, TileHoverInfo, WorldFileEntry, WorldSummary } from "./types";

const app = document.querySelector<HTMLDivElement>("#app")!;
app.innerHTML = `
  <div class="layout">
    <header class="topbar">
      <div class="brand">
        <span class="brand-dot"></span>
        <span>Terra Atlas</span>
      </div>
      <div class="divider"></div>
      <select id="world-select" title="Auto-detected worlds">
        <option value="">Scanning worlds…</option>
      </select>
      <button id="btn-refresh" title="Rescan worlds folder">Rescan</button>
      <button id="btn-reset" disabled>Reset View</button>
      <button id="btn-spawn" disabled>Spawn</button>
      <div class="badges" id="badges"></div>
    </header>
    <main class="viewport-wrap">
      <canvas id="map-canvas"></canvas>
      <div class="empty-state" id="empty-state">
        <div class="empty-card">
          <h2>Open a Terraria World</h2>
          <p>Drag and drop a <strong>.wld</strong> file (with its matching <strong>.twld</strong> if modded), or choose an auto-detected world from the top bar.</p>
        </div>
      </div>
      <div class="drop-overlay hidden" id="drop-overlay">Drop .wld (+ optional .twld) to open</div>
      <div class="loading-overlay hidden" id="loading-overlay">
        <div class="loading-card">
          <div class="loading-title" id="loading-stage">Loading world…</div>
          <div class="progress-track">
            <div class="progress-fill" id="progress-fill" style="width: 5%"></div>
          </div>
        </div>
      </div>
      <div class="error-toast hidden" id="error-toast"></div>
    </main>
  </div>
  <div class="tooltip hidden" id="tooltip"></div>
`;

const worldSelect = document.getElementById("world-select") as HTMLSelectElement;
const btnRefresh = document.getElementById("btn-refresh") as HTMLButtonElement;
const btnReset = document.getElementById("btn-reset") as HTMLButtonElement;
const btnSpawn = document.getElementById("btn-spawn") as HTMLButtonElement;
const badgesEl = document.getElementById("badges") as HTMLDivElement;
const emptyState = document.getElementById("empty-state") as HTMLDivElement;
const dropOverlay = document.getElementById("drop-overlay") as HTMLDivElement;
const loadingOverlay = document.getElementById("loading-overlay") as HTMLDivElement;
const loadingStage = document.getElementById("loading-stage") as HTMLDivElement;
const progressFill = document.getElementById("progress-fill") as HTMLDivElement;
const errorToast = document.getElementById("error-toast") as HTMLDivElement;
const tooltip = document.getElementById("tooltip") as HTMLDivElement;
const canvas = document.getElementById("map-canvas") as HTMLCanvasElement;

let detectedWorlds: WorldFileEntry[] = [];
let currentWorld: WorldSummary | null = null;
let hoverSeq = 0;
let lastTileKey = "";

const viewport = new MapViewport(canvas, handleHover);

function showError(msg: string): void {
  errorToast.textContent = msg;
  errorToast.classList.remove("hidden");
  setTimeout(() => errorToast.classList.add("hidden"), 7000);
}

function setLoading(visible: boolean, stage = "Loading…", percent = 0): void {
  loadingOverlay.classList.toggle("hidden", !visible);
  loadingStage.textContent = stage;
  progressFill.style.width = `${Math.max(4, Math.min(100, percent))}%`;
}

function renderBadges(summary: WorldSummary): void {
  const evil = summary.isCrimson ? "Crimson" : "Corruption";
  const parts = [
    `<span class="badge accent"><strong>${escapeHtml(summary.name)}</strong></span>`,
    `<span class="badge">${summary.width}×${summary.height}</span>`,
    `<span class="badge">${escapeHtml(summary.gameMode)} · ${evil}</span>`,
    `<span class="badge">Chests: <strong>${summary.chestCount}</strong></span>`,
  ];
  if (summary.hasTwld) {
    parts.push(
      `<span class="badge modded">Modded: ${summary.modTileCount}T / ${summary.modWallCount}W</span>`
    );
  }
  parts.push(`<span class="badge">${summary.loadMs} ms</span>`);
  badgesEl.innerHTML = parts.join("");
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

async function refreshWorlds(): Promise<void> {
  try {
    detectedWorlds = await invoke<WorldFileEntry[]>("scan_worlds");
    if (detectedWorlds.length === 0) {
      worldSelect.innerHTML = `<option value="">No worlds detected</option>`;
      return;
    }
    const opts = [`<option value="">Select a world…</option>`];
    detectedWorlds.forEach((w, idx) => {
      const tag = w.hasTwld ? `${w.source} · modded` : w.source;
      opts.push(`<option value="${idx}">${escapeHtml(w.name)} (${tag})</option>`);
    });
    worldSelect.innerHTML = opts.join("");
  } catch (err) {
    showError(`Failed to scan worlds: ${String(err)}`);
  }
}

async function openWorld(wldPath: string, twldPath: string | null): Promise<void> {
  setLoading(true, "Opening world…", 5);
  tooltip.classList.add("hidden");
  lastTileKey = "";
  try {
    const summary = await invoke<WorldSummary>("load_world", { wldPath, twldPath });
    setLoading(true, "Transferring overview texture…", 92);
    const overviewRaw = await invoke<ArrayBuffer>("get_overview");
    await viewport.setOverview(new Uint8Array(overviewRaw), summary.width, summary.height);

    currentWorld = summary;
    emptyState.classList.add("hidden");
    btnReset.disabled = false;
    btnSpawn.disabled = false;
    renderBadges(summary);
  } catch (err) {
    showError(String(err));
  } finally {
    setLoading(false);
  }
}

function positionTooltip(clientX: number, clientY: number): void {
  const pad = 16;
  const tw = tooltip.offsetWidth || 200;
  const th = tooltip.offsetHeight || 110;
  const left =
    clientX + pad + tw > window.innerWidth ? clientX - tw - pad : clientX + pad;
  const top =
    clientY + pad + th > window.innerHeight ? clientY - th - pad : clientY + pad;
  tooltip.style.left = `${Math.max(8, left)}px`;
  tooltip.style.top = `${Math.max(8, top)}px`;
}

async function handleHover(coords: HoverCoords | null): Promise<void> {
  if (!coords || !currentWorld) {
    tooltip.classList.add("hidden");
    lastTileKey = "";
    return;
  }

  positionTooltip(coords.clientX, coords.clientY);
  const key = `${coords.tileX},${coords.tileY}`;
  if (key === lastTileKey) {
    tooltip.classList.remove("hidden");
    return;
  }
  lastTileKey = key;
  const seq = ++hoverSeq;

  const info = await invoke<TileHoverInfo | null>("inspect_tile", {
    x: coords.tileX,
    y: coords.tileY,
  });
  if (seq !== hoverSeq || !info) return;

  const rows: string[] = [
    `<div class="tooltip-row"><span class="tooltip-label">Coords</span><span class="tooltip-value">(${info.x}, ${info.y})</span></div>`,
    `<div class="tooltip-row"><span class="tooltip-label">Depth</span><span class="tooltip-value">${escapeHtml(info.depthLayer)}</span></div>`,
  ];
  if (info.tileName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Tile</span><span class="tooltip-value ${info.tileIsModded ? "modded" : ""}">${escapeHtml(info.tileName)}</span></div>`
    );
  }
  if (info.wallName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Wall</span><span class="tooltip-value ${info.wallIsModded ? "modded" : ""}">${escapeHtml(info.wallName)}</span></div>`
    );
  }
  if (info.liquidName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Liquid</span><span class="tooltip-value">${escapeHtml(info.liquidName)}</span></div>`
    );
  }
  if (info.chestName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Chest</span><span class="tooltip-value">${escapeHtml(info.chestName)} (${info.chestItems ?? 0} items)</span></div>`
    );
  }

  tooltip.innerHTML = rows.join("");
  tooltip.classList.remove("hidden");
  positionTooltip(coords.clientX, coords.clientY);
}

worldSelect.addEventListener("change", () => {
  const val = worldSelect.value;
  if (val === "") return;
  const entry = detectedWorlds[Number(val)];
  if (entry) {
    void openWorld(entry.wldPath, entry.twldPath);
  }
});

btnRefresh.addEventListener("click", () => void refreshWorlds());
btnReset.addEventListener("click", () => viewport.fitWorld());
btnSpawn.addEventListener("click", () => {
  if (!currentWorld) return;
  viewport.focusOn(currentWorld.spawnX, currentWorld.spawnY, 4);
});

void listen<LoadProgress>("load-progress", (e) => {
  setLoading(true, e.payload.stage, e.payload.percent);
});

void getCurrentWebview().onDragDropEvent((event) => {
  const payload = event.payload;
  if (payload.type === "enter" || payload.type === "over") {
    dropOverlay.classList.remove("hidden");
  } else if (payload.type === "leave") {
    dropOverlay.classList.add("hidden");
  } else if (payload.type === "drop") {
    dropOverlay.classList.add("hidden");
    const paths = payload.paths;
    const wld = paths.find((p) => p.toLowerCase().endsWith(".wld"));
    const twld = paths.find((p) => p.toLowerCase().endsWith(".twld")) ?? null;
    if (!wld) {
      showError("Please drop a .wld file (optionally together with its .twld file).");
      return;
    }
    void openWorld(wld, twld);
  }
});

void refreshWorlds();
