import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { HoverCoords, MapViewport } from "./canvas/MapViewport";
import "./styles.css";
import {
  AssetPaths,
  ChestData,
  ChestItem,
  ChestSummaryLite,
  LoadProgress,
  MagicStorageNetwork,
  MagicStorageSummary,
  TileHoverInfo,
  WorldAnalysis,
  WorldFileEntry,
  WorldSummary,
} from "./types";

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
      <button id="btn-reset" disabled title="Reset view (0 / R)">Reset</button>
      <button id="btn-spawn" disabled title="Jump to spawn (S)">Spawn</button>
      <div class="divider"></div>
      <button id="tog-sidebar" class="toggle-btn active" title="Toggle sidebar (B)">Sidebar</button>
      <button id="tog-biomes" class="toggle-btn active">Biomes</button>
      <button id="tog-markers" class="toggle-btn active">Markers</button>
      <button id="tog-chests" class="toggle-btn active">Chests</button>
      <button id="btn-settings" title="Asset paths & sprite cache">Settings</button>
      <div class="badges" id="badges"></div>
    </header>
    <div class="workspace">
      <aside class="sidebar" id="sidebar">
        <div class="tabs">
          <button class="tab-btn active" data-tab="biomes">Biomes</button>
          <button class="tab-btn" data-tab="bosses">Markers & Bosses</button>
          <button class="tab-btn" data-tab="chests">Chests</button>
        </div>
        <div class="sidebar-search hidden" id="sidebar-search-wrap">
          <input id="sidebar-search" type="text" placeholder="Search chests, storage, or items…" />
        </div>
        <div class="chip-row hidden" id="marker-chips"></div>
        <div class="sidebar-scroll" id="sidebar-content">
          <div class="item-sub" style="padding:12px">Load a world to explore biomes, markers, bosses, and chests.</div>
        </div>
      </aside>
      <main class="viewport-wrap">
        <canvas id="map-canvas"></canvas>
        <div class="zoom-hud hidden" id="zoom-hud"></div>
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
      <aside class="chest-drawer hidden" id="chest-drawer">
        <div class="drawer-header">
          <div>
            <div class="drawer-title" id="chest-title">Chest</div>
            <div class="drawer-sub" id="chest-sub">(0, 0)</div>
          </div>
          <button id="btn-chest-close" title="Close (Esc)">Close</button>
        </div>
        <div class="drawer-search hidden" id="drawer-search-wrap">
          <input id="drawer-search" type="text" placeholder="Filter storage items…" />
        </div>
        <div class="chest-grid" id="chest-grid"></div>
        <div class="chest-hover-detail" id="chest-hover-detail">Hover an item slot for details.</div>
      </aside>
    </div>
  </div>
  <div class="tooltip hidden" id="tooltip"></div>
  <div class="modal-backdrop hidden" id="settings-modal">
    <div class="modal-card">
      <div class="modal-header">
        <h3>Asset Paths & Sprite Cache</h3>
        <button id="btn-settings-close">Close</button>
      </div>
      <div class="field">
        <label for="input-terraria-images">Terraria Content\\Images Path</label>
        <input id="input-terraria-images" type="text" placeholder="Auto-detected from Steam" />
      </div>
      <div class="field">
        <label for="input-local-mods">Local tModLoader Mods Path</label>
        <input id="input-local-mods" type="text" placeholder="Auto-detected from Documents" />
      </div>
      <div class="field">
        <label for="input-workshop-mods">Steam Workshop Mods Path (1281930)</label>
        <input id="input-workshop-mods" type="text" placeholder="Auto-detected from Steam" />
      </div>
      <div class="modal-note" id="cache-dir-note"></div>
      <div class="modal-actions">
        <button id="btn-clear-cache" class="danger">Clear Sprite Cache</button>
        <div class="modal-actions-right">
          <button id="btn-settings-save" class="primary">Save Paths</button>
        </div>
      </div>
    </div>
  </div>
`;

const worldSelect = document.getElementById("world-select") as HTMLSelectElement;
const btnRefresh = document.getElementById("btn-refresh") as HTMLButtonElement;
const btnReset = document.getElementById("btn-reset") as HTMLButtonElement;
const btnSpawn = document.getElementById("btn-spawn") as HTMLButtonElement;
const togSidebar = document.getElementById("tog-sidebar") as HTMLButtonElement;
const togBiomes = document.getElementById("tog-biomes") as HTMLButtonElement;
const togMarkers = document.getElementById("tog-markers") as HTMLButtonElement;
const togChests = document.getElementById("tog-chests") as HTMLButtonElement;
const btnSettings = document.getElementById("btn-settings") as HTMLButtonElement;
const sidebar = document.getElementById("sidebar") as HTMLElement;
const sidebarSearchWrap = document.getElementById("sidebar-search-wrap") as HTMLDivElement;
const sidebarSearch = document.getElementById("sidebar-search") as HTMLInputElement;
const markerChips = document.getElementById("marker-chips") as HTMLDivElement;
const sidebarContent = document.getElementById("sidebar-content") as HTMLDivElement;
const chestDrawer = document.getElementById("chest-drawer") as HTMLElement;
const chestTitle = document.getElementById("chest-title") as HTMLDivElement;
const chestSub = document.getElementById("chest-sub") as HTMLDivElement;
const drawerSearchWrap = document.getElementById("drawer-search-wrap") as HTMLDivElement;
const drawerSearch = document.getElementById("drawer-search") as HTMLInputElement;
const chestGrid = document.getElementById("chest-grid") as HTMLDivElement;
const chestHoverDetail = document.getElementById("chest-hover-detail") as HTMLDivElement;
const btnChestClose = document.getElementById("btn-chest-close") as HTMLButtonElement;
const zoomHud = document.getElementById("zoom-hud") as HTMLDivElement;
const settingsModal = document.getElementById("settings-modal") as HTMLDivElement;
const btnSettingsClose = document.getElementById("btn-settings-close") as HTMLButtonElement;
const btnSettingsSave = document.getElementById("btn-settings-save") as HTMLButtonElement;
const btnClearCache = document.getElementById("btn-clear-cache") as HTMLButtonElement;
const inputTerrariaImages = document.getElementById("input-terraria-images") as HTMLInputElement;
const inputLocalMods = document.getElementById("input-local-mods") as HTMLInputElement;
const inputWorkshopMods = document.getElementById("input-workshop-mods") as HTMLInputElement;
const cacheDirNote = document.getElementById("cache-dir-note") as HTMLDivElement;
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
let analysis: WorldAnalysis | null = null;
let chests: ChestSummaryLite[] = [];
let magicStorage: MagicStorageSummary[] = [];
let activeStorageNetwork: MagicStorageNetwork | null = null;
let activeTab: "biomes" | "bosses" | "chests" = "biomes";
let activeMarkerCategory = "All";
let showBiomes = true;
let showMarkers = true;
let showChests = true;
let hoverSeq = 0;
let lastTileKey = "";
let storageRenderSeq = 0;

const viewport = new MapViewport(
  canvas,
  handleHover,
  (chestIndex) => void openChestInspector(chestIndex),
  (storageIndex) => void openMagicStorageInspector(storageIndex),
  updateZoomHud
);

function updateZoomHud(zoom: number): void {
  if (!currentWorld) {
    zoomHud.classList.add("hidden");
    return;
  }
  const isSprites = zoom >= 4.0;
  const label = isSprites ? `<strong class="lod-sprites">Sprites</strong>` : `<strong>Overview</strong>`;
  zoomHud.innerHTML = `${label}<span>${zoom.toFixed(zoom >= 4 ? 1 : 2)} px/tile</span><span>Keys: R · S · B · +/- · Esc</span>`;
  zoomHud.classList.remove("hidden");
}

function showToast(msg: string): void {
  errorToast.textContent = msg;
  errorToast.classList.remove("hidden");
  setTimeout(() => errorToast.classList.add("hidden"), 7000);
}

function setLoading(visible: boolean, stage = "Loading…", percent = 0): void {
  loadingOverlay.classList.toggle("hidden", !visible);
  loadingStage.textContent = stage;
  progressFill.style.width = `${Math.max(4, Math.min(100, percent))}%`;
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function renderBadges(summary: WorldSummary): void {
  const evil = summary.isCrimson ? "Crimson" : "Corruption";
  const st = summary.spriteStats;
  const loaded =
    st.vanillaTilesLoaded + st.vanillaWallsLoaded + st.modTilesLoaded + st.modWallsLoaded;
  const total =
    st.vanillaTilesTotal + st.vanillaWallsTotal + st.modTilesTotal + st.modWallsTotal;

  const parts = [
    `<span class="badge accent"><strong>${escapeHtml(summary.name)}</strong></span>`,
    `<span class="badge">${summary.width}×${summary.height}</span>`,
    `<span class="badge">${escapeHtml(summary.gameMode)} · ${evil}</span>`,
    `<span class="badge sprites">Sprites: <strong>${loaded}/${total}</strong></span>`,
    `<span class="badge">${summary.loadMs} ms</span>`,
  ];
  badgesEl.innerHTML = parts.join("");
}

function renderSidebar(): void {
  sidebarSearchWrap.classList.toggle("hidden", activeTab !== "chests");
  markerChips.classList.toggle("hidden", activeTab !== "bosses" || !analysis);

  if (!analysis) {
    sidebarContent.innerHTML = `<div class="item-sub" style="padding:12px">Load a world to explore biomes, markers, bosses, and chests.</div>`;
    return;
  }

  if (activeTab === "biomes") {
    const html = analysis.biomes
      .map(
        (b, i) => `
        <button class="list-item" data-biome-idx="${i}">
          <span class="swatch" style="background:rgb(${b.color[0]},${b.color[1]},${b.color[2]})"></span>
          <div class="item-body">
            <div class="item-title ${b.isModded ? "modded" : ""}">${escapeHtml(b.name)}</div>
            <div class="item-sub">${escapeHtml(b.category)} · X ${b.centerX}, Y ${b.centerY}</div>
          </div>
        </button>`
      )
      .join("");
    sidebarContent.innerHTML =
      `<div class="section-label">Left to Right (${analysis.biomes.length})</div>` + html;
    sidebarContent.querySelectorAll<HTMLButtonElement>("[data-biome-idx]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const b = analysis!.biomes[Number(btn.dataset.biomeIdx)];
        if (b) viewport.animateTo(b.centerX, b.centerY, 1.4);
      });
    });
    return;
  }

  if (activeTab === "bosses") {
    const cats = ["All", ...new Set(analysis.markers.map((m) => m.category))];
    markerChips.innerHTML = cats
      .map(
        (c) =>
          `<button class="chip ${c === activeMarkerCategory ? "active" : ""}" data-cat="${escapeHtml(c)}">${escapeHtml(c)}</button>`
      )
      .join("");
    markerChips.querySelectorAll<HTMLButtonElement>("[data-cat]").forEach((btn) => {
      btn.addEventListener("click", () => {
        activeMarkerCategory = btn.dataset.cat ?? "All";
        renderSidebar();
      });
    });

    const filteredMarkers = analysis.markers.filter(
      (m) => activeMarkerCategory === "All" || m.category === activeMarkerCategory
    );
    const downedCount = analysis.bosses.filter((b) => b.downed).length;

    const bossHtml = analysis.bosses
      .map(
        (b, i) => `
        <button class="list-item" data-boss-idx="${i}" ${b.targetX !== null ? "" : 'style="cursor:default"'}>
          <span class="boss-check ${b.downed ? "done" : ""}">${b.downed ? "✓" : ""}</span>
          <div class="item-body">
            <div class="item-title ${b.modName !== "Terraria" ? "modded" : ""}">${escapeHtml(b.name)}</div>
            <div class="item-sub">${escapeHtml(b.note)}</div>
          </div>
        </button>`
      )
      .join("");

    const markerHtml = filteredMarkers
      .slice(0, 180)
      .map(
        (m, i) => `
        <button class="list-item" data-marker-idx="${i}">
          <span class="swatch" style="background:rgb(${m.color[0]},${m.color[1]},${m.color[2]})"></span>
          <div class="item-body">
            <div class="item-title">${escapeHtml(m.name)}</div>
            <div class="item-sub">${escapeHtml(m.category)} · (${m.x}, ${m.y})</div>
          </div>
        </button>`
      )
      .join("");

    sidebarContent.innerHTML =
      `<div class="section-label">Boss Progression (${downedCount}/${analysis.bosses.length})</div>` +
      bossHtml +
      `<div class="section-label">Fixed Markers (${filteredMarkers.length})</div>` +
      markerHtml;

    sidebarContent.querySelectorAll<HTMLButtonElement>("[data-boss-idx]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const b = analysis!.bosses[Number(btn.dataset.bossIdx)];
        if (b && b.targetX !== null && b.targetY !== null) {
          viewport.animateTo(b.targetX, b.targetY, 6);
        }
      });
    });
    sidebarContent.querySelectorAll<HTMLButtonElement>("[data-marker-idx]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const m = filteredMarkers[Number(btn.dataset.markerIdx)];
        if (m) viewport.animateTo(m.x, m.y, 10);
      });
    });
    return;
  }

  // Chests & Magic Storage tab
  const q = sidebarSearch.value.trim().toLowerCase();
  const filteredMs = q
    ? magicStorage.filter(
        (m) =>
          m.name.toLowerCase().includes(q) ||
          m.itemNames.some((n) => n.toLowerCase().includes(q))
      )
    : magicStorage;
  const filteredChests = q
    ? chests.filter(
        (c) =>
          c.name.toLowerCase().includes(q) ||
          c.itemNames.some((n) => n.toLowerCase().includes(q))
      )
    : chests;

  let msSection = "";
  if (magicStorage.length > 0) {
    const msHtml = filteredMs
      .map(
        (m) => `
        <button class="list-item" data-ms-idx="${m.index}">
          <span class="swatch" style="background:#b980ff"></span>
          <div class="item-body">
            <div class="item-title modded">${escapeHtml(m.name)}</div>
            <div class="item-sub">(${m.heartX}, ${m.heartY}) · ${m.unitCount} units · ${m.uniqueItems} unique</div>
          </div>
        </button>`
      )
      .join("");
    msSection =
      `<div class="section-label">Magic Storage (${filteredMs.length}/${magicStorage.length})</div>` +
      msHtml;
  }

  const chestHtml = filteredChests
    .slice(0, 200)
    .map(
      (c) => `
      <button class="list-item" data-chest-idx="${c.index}">
        <span class="swatch" style="background:#f2c14e"></span>
        <div class="item-body">
          <div class="item-title">${escapeHtml(c.name)}</div>
          <div class="item-sub">(${c.x}, ${c.y}) · ${c.itemCount} item slot(s)</div>
        </div>
      </button>`
    )
    .join("");

  sidebarContent.innerHTML =
    msSection +
    `<div class="section-label">Chests (${filteredChests.length}/${chests.length})</div>` +
    chestHtml;

  sidebarContent.querySelectorAll<HTMLButtonElement>("[data-ms-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.dataset.msIdx);
      const m = magicStorage.find((x) => x.index === idx);
      if (m) viewport.animateTo(m.heartX + 1, m.heartY + 1, 14);
      void openMagicStorageInspector(idx);
    });
  });
  sidebarContent.querySelectorAll<HTMLButtonElement>("[data-chest-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.dataset.chestIdx);
      const c = chests.find((x) => x.index === idx);
      if (c) viewport.animateTo(c.x + 1, c.y + 1, 14);
      void openChestInspector(idx);
    });
  });
}

function bindSlotHovers(items: ChestItem[]): void {
  chestGrid.querySelectorAll<HTMLDivElement>("[data-item-idx]").forEach((el) => {
    el.addEventListener("mouseenter", () => {
      const it = items[Number(el.dataset.itemIdx)];
      if (!it) return;
      const fullName = it.prefix ? `${it.prefix} ${it.displayName}` : it.displayName;
      const modBadge =
        it.modName !== "Terraria"
          ? `<span style="color:var(--modded)">[${escapeHtml(it.modName)}]</span> `
          : "";
      chestHoverDetail.innerHTML = `<strong>${modBadge}${escapeHtml(fullName)}</strong><div class="drawer-sub">Stack: ${it.stack.toLocaleString()}</div>`;
    });
  });
}

async function openChestInspector(index: number): Promise<void> {
  try {
    activeStorageNetwork = null;
    drawerSearchWrap.classList.add("hidden");
    const chest = await invoke<ChestData>("get_chest_detail", { index });
    chestTitle.textContent = chest.name || `Chest #${chest.index}`;
    chestSub.textContent = `(${chest.x}, ${chest.y}) · ${chest.items.length}/40 slots used`;
    chestHoverDetail.textContent = "Hover an item slot for details.";
    chestDrawer.classList.remove("hidden");

    const keys = [...new Set(chest.items.map((i) => i.iconKey))];
    const icons = keys.length
      ? await invoke<Record<string, string>>("get_item_icons", { keys })
      : {};

    const bySlot = new Map<number, { item: ChestItem; idx: number }>();
    chest.items.forEach((item, idx) => bySlot.set(item.slot, { item, idx }));
    const cells: string[] = [];
    for (let slot = 0; slot < 40; slot++) {
      const entry = bySlot.get(slot);
      if (!entry) {
        cells.push(`<div class="chest-slot"></div>`);
        continue;
      }
      const { item, idx } = entry;
      const isModded = item.modName !== "Terraria";
      const iconUrl = icons[item.iconKey];
      const inner = iconUrl
        ? `<img src="${iconUrl}" alt="${escapeHtml(item.displayName)}" />`
        : `<span class="slot-fallback">${escapeHtml(item.displayName.slice(0, 12))}</span>`;
      const stack = item.stack > 1 ? `<span class="slot-stack">${item.stack}</span>` : "";
      cells.push(
        `<div class="chest-slot ${isModded ? "modded" : ""}" data-item-idx="${idx}">${inner}${stack}</div>`
      );
    }
    chestGrid.innerHTML = cells.join("");
    bindSlotHovers(chest.items);
  } catch (err) {
    showToast(String(err));
  }
}

async function renderMagicStorageGrid(): Promise<void> {
  const net = activeStorageNetwork;
  if (!net) return;
  const seq = ++storageRenderSeq;
  const q = drawerSearch.value.trim().toLowerCase();
  const filtered = q
    ? net.items.filter(
        (i) =>
          i.displayName.toLowerCase().includes(q) ||
          i.modName.toLowerCase().includes(q) ||
          (i.prefix?.toLowerCase().includes(q) ?? false)
      )
    : net.items;
  const visible = filtered.slice(0, 120);
  chestSub.textContent = `(${net.heartX}, ${net.heartY}) · ${net.unitCount} units · showing ${visible.length}/${filtered.length}`;

  const keys = [...new Set(visible.map((i) => i.iconKey))];
  const icons = keys.length
    ? await invoke<Record<string, string>>("get_item_icons", { keys })
    : {};
  if (seq !== storageRenderSeq) return;

  const cells = visible.map((item, idx) => {
    const isModded = item.modName !== "Terraria";
    const iconUrl = icons[item.iconKey];
    const inner = iconUrl
      ? `<img src="${iconUrl}" alt="${escapeHtml(item.displayName)}" />`
      : `<span class="slot-fallback">${escapeHtml(item.displayName.slice(0, 12))}</span>`;
    const stack = item.stack > 1 ? `<span class="slot-stack">${item.stack}</span>` : "";
    return `<div class="chest-slot ${isModded ? "modded" : ""}" data-item-idx="${idx}">${inner}${stack}</div>`;
  });
  chestGrid.innerHTML = cells.join("");
  bindSlotHovers(visible);
}

async function openMagicStorageInspector(index: number): Promise<void> {
  try {
    const net = await invoke<MagicStorageNetwork>("get_magic_storage_detail", { index });
    activeStorageNetwork = net;
    chestTitle.textContent = net.name;
    drawerSearch.value = "";
    drawerSearchWrap.classList.remove("hidden");
    chestHoverDetail.textContent = `${net.items.length} unique item(s) · ${net.totalStack.toLocaleString()} total stack. Hover a slot for details.`;
    chestDrawer.classList.remove("hidden");
    await renderMagicStorageGrid();
  } catch (err) {
    showToast(String(err));
  }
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
    showToast(`Failed to scan worlds: ${String(err)}`);
  }
}

async function openWorld(wldPath: string, twldPath: string | null): Promise<void> {
  setLoading(true, "Opening world…", 5);
  tooltip.classList.add("hidden");
  chestDrawer.classList.add("hidden");
  activeStorageNetwork = null;
  lastTileKey = "";
  try {
    const summary = await invoke<WorldSummary>("load_world", { wldPath, twldPath });
    setLoading(true, "Transferring overview texture…", 94);
    const [overviewRaw, worldAnalysis, chestList, msList] = await Promise.all([
      invoke<ArrayBuffer>("get_overview"),
      invoke<WorldAnalysis>("get_world_analysis"),
      invoke<ChestSummaryLite[]>("get_chests"),
      invoke<MagicStorageSummary[]>("get_magic_storage"),
    ]);

    analysis = worldAnalysis;
    chests = chestList;
    magicStorage = msList;
    activeMarkerCategory = "All";

    currentWorld = summary;
    await viewport.setOverview(new Uint8Array(overviewRaw), summary.width, summary.height);
    viewport.setOverlays({
      showBiomes,
      showMarkers,
      showChests,
      biomes: analysis.biomes,
      markers: analysis.markers,
      chests,
      magicStorage,
    });

    emptyState.classList.add("hidden");
    btnReset.disabled = false;
    btnSpawn.disabled = false;
    renderBadges(summary);
    renderSidebar();
  } catch (err) {
    showToast(String(err));
  } finally {
    setLoading(false);
  }
}

async function openSettings(): Promise<void> {
  try {
    const paths = await invoke<AssetPaths>("get_asset_paths");
    inputTerrariaImages.value = paths.terrariaImages ?? "";
    inputLocalMods.value = paths.localMods ?? "";
    inputWorkshopMods.value = paths.workshopMods ?? "";
    cacheDirNote.textContent = `Local cache directory: ${paths.cacheDir}`;
    settingsModal.classList.remove("hidden");
  } catch (err) {
    showToast(String(err));
  }
}

function positionTooltip(clientX: number, clientY: number): void {
  const pad = 16;
  const tw = tooltip.offsetWidth || 200;
  const th = tooltip.offsetHeight || 110;
  const left = clientX + pad + tw > window.innerWidth ? clientX - tw - pad : clientX + pad;
  const top = clientY + pad + th > window.innerHeight ? clientY - th - pad : clientY + pad;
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
  if (info.storageName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Storage</span><span class="tooltip-value modded">${escapeHtml(info.storageName)} (${info.storageItems ?? 0} unique · click)</span></div>`
    );
  } else if (info.chestName) {
    rows.push(
      `<div class="tooltip-row"><span class="tooltip-label">Chest</span><span class="tooltip-value">${escapeHtml(info.chestName)} (${info.chestItems ?? 0} items · click)</span></div>`
    );
  }

  tooltip.innerHTML = rows.join("");
  tooltip.classList.remove("hidden");
  positionTooltip(coords.clientX, coords.clientY);
}

// Event bindings
worldSelect.addEventListener("change", () => {
  const val = worldSelect.value;
  if (val === "") return;
  const entry = detectedWorlds[Number(val)];
  if (entry) void openWorld(entry.wldPath, entry.twldPath);
});

btnRefresh.addEventListener("click", () => void refreshWorlds());
btnReset.addEventListener("click", () => viewport.fitWorld());
btnSpawn.addEventListener("click", () => {
  if (currentWorld) viewport.animateTo(currentWorld.spawnX, currentWorld.spawnY, 12);
});

togSidebar.addEventListener("click", () => {
  const hidden = sidebar.classList.toggle("hidden");
  togSidebar.classList.toggle("active", !hidden);
});
togBiomes.addEventListener("click", () => {
  showBiomes = !showBiomes;
  togBiomes.classList.toggle("active", showBiomes);
  viewport.setOverlays({ showBiomes });
});
togMarkers.addEventListener("click", () => {
  showMarkers = !showMarkers;
  togMarkers.classList.toggle("active", showMarkers);
  viewport.setOverlays({ showMarkers });
});
togChests.addEventListener("click", () => {
  showChests = !showChests;
  togChests.classList.toggle("active", showChests);
  viewport.setOverlays({ showChests });
});

document.querySelectorAll<HTMLButtonElement>(".tab-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".tab-btn").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    activeTab = btn.dataset.tab as "biomes" | "bosses" | "chests";
    renderSidebar();
  });
});

sidebarSearch.addEventListener("input", () => {
  if (activeTab === "chests") renderSidebar();
});
drawerSearch.addEventListener("input", () => {
  if (activeStorageNetwork) void renderMagicStorageGrid();
});

btnChestClose.addEventListener("click", () => {
  chestDrawer.classList.add("hidden");
  activeStorageNetwork = null;
});
btnSettings.addEventListener("click", () => void openSettings());
btnSettingsClose.addEventListener("click", () => settingsModal.classList.add("hidden"));
settingsModal.addEventListener("click", (e) => {
  if (e.target === settingsModal) settingsModal.classList.add("hidden");
});
btnSettingsSave.addEventListener("click", async () => {
  try {
    await invoke("set_asset_paths", {
      terrariaImages: inputTerrariaImages.value || null,
      localMods: inputLocalMods.value || null,
      workshopMods: inputWorkshopMods.value || null,
    });
    settingsModal.classList.add("hidden");
    showToast("Saved asset paths. Reload the world to re-extract sprites.");
  } catch (err) {
    showToast(String(err));
  }
});
btnClearCache.addEventListener("click", async () => {
  try {
    const removed = await invoke<number>("clear_sprite_cache");
    viewport.clearChunks();
    showToast(`Cleared ${removed} cached sprite file(s).`);
  } catch (err) {
    showToast(String(err));
  }
});

// Keyboard shortcuts (ignored when typing in inputs/selects)
window.addEventListener("keydown", (e) => {
  const tag = (e.target as HTMLElement | null)?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    if (e.key === "Escape") {
      (e.target as HTMLElement).blur();
    }
    return;
  }
  switch (e.key.toLowerCase()) {
    case "escape":
      settingsModal.classList.add("hidden");
      chestDrawer.classList.add("hidden");
      activeStorageNetwork = null;
      break;
    case "r":
    case "0":
      if (currentWorld) viewport.fitWorld();
      break;
    case "s":
      if (currentWorld) viewport.animateTo(currentWorld.spawnX, currentWorld.spawnY, 12);
      break;
    case "b": {
      const hidden = sidebar.classList.toggle("hidden");
      togSidebar.classList.toggle("active", !hidden);
      break;
    }
    case "+":
    case "=":
      viewport.zoomBy(1.3);
      break;
    case "-":
      viewport.zoomBy(1 / 1.3);
      break;
  }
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
      showToast("Please drop a .wld file (optionally together with its .twld file).");
      return;
    }
    void openWorld(wld, twld);
  }
});

void refreshWorlds();
void invoke<string | null>("get_initial_world")
  .then((initialPath) => {
    if (initialPath) {
      void openWorld(initialPath, null);
    }
  })
  .catch(() => {});
