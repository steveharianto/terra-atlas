import { invoke } from "@tauri-apps/api/core";
import { BiomeRegion, ChestSummaryLite, MagicStorageSummary, MapMarker } from "../types";

export interface HoverCoords {
  tileX: number;
  tileY: number;
  clientX: number;
  clientY: number;
}

export interface OverlayState {
  showBiomes: boolean;
  showMarkers: boolean;
  showChests: boolean;
  biomes: BiomeRegion[];
  markers: MapMarker[];
  chests: ChestSummaryLite[];
  magicStorage: MagicStorageSummary[];
}

const CHUNK_SIZE = 32;
const TILE_PX = 16;
const CHUNK_PX = CHUNK_SIZE * TILE_PX;
const SPRITE_LOD_ZOOM = 4.0;
const MAX_CACHED_CHUNKS = 64;
const MAX_CONCURRENT_CHUNKS = 4;

export class MapViewport {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private bitmap: ImageBitmap | null = null;
  private worldW = 0;
  private worldH = 0;
  private worldGen = 0;

  private chunkCache = new Map<string, ImageBitmap>();
  private inFlight = new Set<string>();
  private pendingQueue: Array<{ cx: number; cy: number; key: string; gen: number }> = [];

  private centerX = 0;
  private centerY = 0;
  private zoom = 1;
  private minZoom = 0.05;
  private maxZoom = 48;

  // Smooth camera animation state
  private anim: {
    startX: number;
    startY: number;
    startZ: number;
    targetX: number;
    targetY: number;
    targetZ: number;
    t0: number;
    dur: number;
  } | null = null;

  private overlays: OverlayState = {
    showBiomes: true,
    showMarkers: true,
    showChests: true,
    biomes: [],
    markers: [],
    chests: [],
    magicStorage: [],
  };

  private isDragging = false;
  private dragMoved = false;
  private downX = 0;
  private downY = 0;
  private lastX = 0;
  private lastY = 0;
  private dirty = false;
  private rafId = 0;

  private onHover: (coords: HoverCoords | null) => void;
  private onChestClick: (chestIndex: number) => void;
  private onStorageClick?: (storageIndex: number) => void;
  private onZoomChange?: (zoom: number) => void;
  private resizeObserver: ResizeObserver;

  constructor(
    canvas: HTMLCanvasElement,
    onHover: (coords: HoverCoords | null) => void,
    onChestClick: (chestIndex: number) => void,
    onStorageClick?: (storageIndex: number) => void,
    onZoomChange?: (zoom: number) => void
  ) {
    this.canvas = canvas;
    const ctx = canvas.getContext("2d", { alpha: false });
    if (!ctx) throw new Error("Failed to acquire 2D canvas context");
    this.ctx = ctx;
    this.onHover = onHover;
    this.onChestClick = onChestClick;
    this.onStorageClick = onStorageClick;
    this.onZoomChange = onZoomChange;

    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(canvas.parentElement ?? canvas);
    this.resize();
    this.bindEvents();
    this.startLoop();
  }

  public async setOverview(
    rgba: Uint8Array<ArrayBuffer>,
    width: number,
    height: number
  ): Promise<void> {
    this.worldGen++;
    this.anim = null;
    this.clearChunks();
    if (this.bitmap) {
      this.bitmap.close();
      this.bitmap = null;
    }
    const clamped = new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength);
    const imageData = new ImageData(clamped, width, height);
    this.bitmap = await createImageBitmap(imageData);
    this.worldW = width;
    this.worldH = height;
    this.fitWorld();
  }

  public setOverlays(patch: Partial<OverlayState>): void {
    this.overlays = { ...this.overlays, ...patch };
    this.dirty = true;
  }

  public clearChunks(): void {
    for (const bmp of this.chunkCache.values()) {
      bmp.close();
    }
    this.chunkCache.clear();
    this.inFlight.clear();
    this.pendingQueue = [];
    this.dirty = true;
  }

  public fitWorld(): void {
    if (this.worldW === 0 || this.worldH === 0) return;
    const rect = this.canvas.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return;
    this.anim = null;
    const fitZoom = Math.min(rect.width / this.worldW, rect.height / this.worldH) * 0.96;
    this.minZoom = fitZoom * 0.5;
    this.zoom = fitZoom;
    this.centerX = this.worldW / 2;
    this.centerY = this.worldH / 2;
    this.onZoomChange?.(this.zoom);
    this.dirty = true;
  }

  public zoomBy(factor: number): void {
    if (!this.bitmap) return;
    this.anim = null;
    this.zoom = Math.max(this.minZoom, Math.min(this.maxZoom, this.zoom * factor));
    this.onZoomChange?.(this.zoom);
    this.dirty = true;
  }

  public animateTo(tileX: number, tileY: number, targetZoom?: number, durationMs = 360): void {
    if (this.worldW === 0) return;
    const z = targetZoom !== undefined
      ? Math.max(this.minZoom, Math.min(this.maxZoom, targetZoom))
      : this.zoom;
    this.anim = {
      startX: this.centerX,
      startY: this.centerY,
      startZ: this.zoom,
      targetX: tileX,
      targetY: tileY,
      targetZ: z,
      t0: performance.now(),
      dur: durationMs,
    };
    this.dirty = true;
  }

  public destroy(): void {
    cancelAnimationFrame(this.rafId);
    this.resizeObserver.disconnect();
    this.clearChunks();
    this.bitmap?.close();
  }

  private resize(): void {
    const parent = this.canvas.parentElement;
    if (!parent) return;
    const dpr = window.devicePixelRatio || 1;
    const w = parent.clientWidth;
    const h = parent.clientHeight;
    if (this.canvas.width !== Math.round(w * dpr) || this.canvas.height !== Math.round(h * dpr)) {
      this.canvas.width = Math.round(w * dpr);
      this.canvas.height = Math.round(h * dpr);
      this.dirty = true;
    }
  }

  private screenToTile(clientX: number, clientY: number): { x: number; y: number } {
    const rect = this.canvas.getBoundingClientRect();
    const sx = clientX - rect.left;
    const sy = clientY - rect.top;
    return {
      x: this.centerX + (sx - rect.width / 2) / this.zoom,
      y: this.centerY + (sy - rect.height / 2) / this.zoom,
    };
  }

  private findNearestStorage(tileX: number, tileY: number): MagicStorageSummary | null {
    if (!this.overlays.magicStorage.length) return null;
    const maxDistTiles = Math.max(3, 12 / this.zoom);
    let best: MagicStorageSummary | null = null;
    let bestD2 = maxDistTiles * maxDistTiles;
    for (const s of this.overlays.magicStorage) {
      const dx = s.heartX + 1 - tileX;
      const dy = s.heartY + 1 - tileY;
      const d2 = dx * dx + dy * dy;
      if (d2 <= bestD2) {
        bestD2 = d2;
        best = s;
      }
    }
    return best;
  }

  private findNearestChest(tileX: number, tileY: number): ChestSummaryLite | null {
    if (!this.overlays.chests.length) return null;
    const maxDistTiles = Math.max(2.5, 9 / this.zoom);
    let best: ChestSummaryLite | null = null;
    let bestD2 = maxDistTiles * maxDistTiles;
    for (const c of this.overlays.chests) {
      const dx = c.x + 1 - tileX;
      const dy = c.y + 1 - tileY;
      const d2 = dx * dx + dy * dy;
      if (d2 <= bestD2) {
        bestD2 = d2;
        best = c;
      }
    }
    return best;
  }

  private bindEvents(): void {
    this.canvas.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      this.anim = null;
      this.isDragging = true;
      this.dragMoved = false;
      this.downX = e.clientX;
      this.downY = e.clientY;
      this.lastX = e.clientX;
      this.lastY = e.clientY;
      this.canvas.classList.add("grabbing");
    });

    window.addEventListener("mouseup", (e) => {
      if (!this.isDragging) return;
      this.isDragging = false;
      this.canvas.classList.remove("grabbing");

      if (!this.dragMoved && this.bitmap) {
        const rect = this.canvas.getBoundingClientRect();
        if (
          e.clientX >= rect.left &&
          e.clientX <= rect.right &&
          e.clientY >= rect.top &&
          e.clientY <= rect.bottom
        ) {
          const { x, y } = this.screenToTile(e.clientX, e.clientY);
          const storage = this.findNearestStorage(x, y);
          if (storage && this.onStorageClick) {
            this.onStorageClick(storage.index);
          } else {
            const chest = this.findNearestChest(x, y);
            if (chest) {
              this.onChestClick(chest.index);
            }
          }
        }
      }
    });

    window.addEventListener("mousemove", (e) => {
      if (this.isDragging) {
        if (Math.hypot(e.clientX - this.downX, e.clientY - this.downY) > 4) {
          this.dragMoved = true;
        }
        const dx = e.clientX - this.lastX;
        const dy = e.clientY - this.lastY;
        this.lastX = e.clientX;
        this.lastY = e.clientY;
        this.centerX -= dx / this.zoom;
        this.centerY -= dy / this.zoom;
        this.dirty = true;
        this.onHover(null);
        return;
      }

      if (!this.bitmap) return;
      const rect = this.canvas.getBoundingClientRect();
      if (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      ) {
        this.onHover(null);
        return;
      }
      const { x, y } = this.screenToTile(e.clientX, e.clientY);
      const tx = Math.floor(x);
      const ty = Math.floor(y);
      if (tx >= 0 && ty >= 0 && tx < this.worldW && ty < this.worldH) {
        this.onHover({ tileX: tx, tileY: ty, clientX: e.clientX, clientY: e.clientY });
      } else {
        this.onHover(null);
      }
    });

    this.canvas.addEventListener("mouseleave", () => this.onHover(null));

    this.canvas.addEventListener(
      "wheel",
      (e) => {
        if (!this.bitmap) return;
        e.preventDefault();
        this.anim = null;
        const before = this.screenToTile(e.clientX, e.clientY);
        const factor = e.deltaY < 0 ? 1.24 : 1 / 1.24;
        this.zoom = Math.max(this.minZoom, Math.min(this.maxZoom, this.zoom * factor));
        const rect = this.canvas.getBoundingClientRect();
        const sx = e.clientX - rect.left;
        const sy = e.clientY - rect.top;
        this.centerX = before.x - (sx - rect.width / 2) / this.zoom;
        this.centerY = before.y - (sy - rect.height / 2) / this.zoom;
        this.onZoomChange?.(this.zoom);
        this.dirty = true;
      },
      { passive: false }
    );
  }

  private pumpChunkQueue(): void {
    while (this.inFlight.size < MAX_CONCURRENT_CHUNKS && this.pendingQueue.length > 0) {
      const req = this.pendingQueue.shift()!;
      if (req.gen !== this.worldGen) continue;
      if (this.chunkCache.has(req.key) || this.inFlight.has(req.key)) continue;

      this.inFlight.add(req.key);
      invoke<ArrayBuffer>("render_chunk", { chunkX: req.cx, chunkY: req.cy })
        .then(async (buf) => {
          if (req.gen !== this.worldGen) return;
          const bytes = new Uint8ClampedArray(buf);
          const imageData = new ImageData(bytes, CHUNK_PX, CHUNK_PX);
          const bmp = await createImageBitmap(imageData);
          if (req.gen !== this.worldGen) {
            bmp.close();
            return;
          }
          this.touchCache(req.key, bmp);
          this.dirty = true;
        })
        .catch(() => {})
        .finally(() => {
          this.inFlight.delete(req.key);
          this.pumpChunkQueue();
        });
    }
  }

  private touchCache(key: string, bmp: ImageBitmap): void {
    if (this.chunkCache.has(key)) this.chunkCache.delete(key);
    this.chunkCache.set(key, bmp);
    while (this.chunkCache.size > MAX_CACHED_CHUNKS) {
      const oldestKey = this.chunkCache.keys().next().value;
      if (oldestKey === undefined) break;
      this.chunkCache.get(oldestKey)?.close();
      this.chunkCache.delete(oldestKey);
    }
  }

  private startLoop(): void {
    const tick = (now: number) => {
      if (this.anim) {
        const p = Math.min(1, (now - this.anim.t0) / this.anim.dur);
        const ease = 1 - Math.pow(1 - p, 3);
        this.centerX = this.anim.startX + (this.anim.targetX - this.anim.startX) * ease;
        this.centerY = this.anim.startY + (this.anim.targetY - this.anim.startY) * ease;
        // Logarithmic zoom interpolation feels much smoother
        const lz0 = Math.log(this.anim.startZ);
        const lz1 = Math.log(this.anim.targetZ);
        this.zoom = Math.exp(lz0 + (lz1 - lz0) * ease);
        this.onZoomChange?.(this.zoom);
        this.dirty = true;
        if (p >= 1) this.anim = null;
      }
      if (this.dirty) {
        this.render();
        this.dirty = false;
      }
      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  private render(): void {
    const dpr = window.devicePixelRatio || 1;
    const cssW = this.canvas.width / dpr;
    const cssH = this.canvas.height / dpr;
    const ctx = this.ctx;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = "#0e1118";
    ctx.fillRect(0, 0, cssW, cssH);

    if (!this.bitmap) return;

    ctx.imageSmoothingEnabled = false;
    const drawW = this.worldW * this.zoom;
    const drawH = this.worldH * this.zoom;
    const dx = cssW / 2 - this.centerX * this.zoom;
    const dy = cssH / 2 - this.centerY * this.zoom;

    ctx.drawImage(this.bitmap, dx, dy, drawW, drawH);

    if (this.zoom >= SPRITE_LOD_ZOOM) {
      const minTx = Math.max(0, Math.floor(this.centerX - cssW / (2 * this.zoom)));
      const maxTx = Math.min(this.worldW - 1, Math.ceil(this.centerX + cssW / (2 * this.zoom)));
      const minTy = Math.max(0, Math.floor(this.centerY - cssH / (2 * this.zoom)));
      const maxTy = Math.min(this.worldH - 1, Math.ceil(this.centerY + cssH / (2 * this.zoom)));

      const minCx = Math.floor(minTx / CHUNK_SIZE);
      const maxCx = Math.floor(maxTx / CHUNK_SIZE);
      const minCy = Math.floor(minTy / CHUNK_SIZE);
      const maxCy = Math.floor(maxTy / CHUNK_SIZE);

      const chunkScreenSize = CHUNK_SIZE * this.zoom;
      const newQueue: Array<{ cx: number; cy: number; key: string; gen: number }> = [];

      for (let cy = minCy; cy <= maxCy; cy++) {
        for (let cx = minCx; cx <= maxCx; cx++) {
          const key = `${cx},${cy}`;
          const bmp = this.chunkCache.get(key);
          if (bmp) {
            this.chunkCache.delete(key);
            this.chunkCache.set(key, bmp);
            const x0 = Math.floor(dx + cx * chunkScreenSize);
            const y0 = Math.floor(dy + cy * chunkScreenSize);
            const x1 = Math.floor(dx + (cx + 1) * chunkScreenSize);
            const y1 = Math.floor(dy + (cy + 1) * chunkScreenSize);
            ctx.drawImage(bmp, x0, y0, x1 - x0, y1 - y0);
          } else if (!this.inFlight.has(key)) {
            newQueue.push({ cx, cy, key, gen: this.worldGen });
          }
        }
      }
      this.pendingQueue = newQueue;
      this.pumpChunkQueue();
    } else if (this.pendingQueue.length > 0) {
      this.pendingQueue = [];
    }

    ctx.strokeStyle = "rgba(255, 255, 255, 0.16)";
    ctx.lineWidth = 1;
    ctx.strokeRect(dx, dy, drawW, drawH);

    // === Overlays ===
    const toSx = (tx: number) => dx + tx * this.zoom;
    const toSy = (ty: number) => dy + ty * this.zoom;

    // 1. Chest & Magic Storage Heart pins
    if (this.overlays.showChests && this.overlays.chests.length > 0) {
      const sz = Math.max(4, Math.min(10, this.zoom * 1.4));
      ctx.fillStyle = "#f2c14e";
      ctx.strokeStyle = "#1b1408";
      ctx.lineWidth = 1;
      for (const c of this.overlays.chests) {
        const sx = toSx(c.x + 1);
        const sy = toSy(c.y + 1);
        if (sx < -12 || sy < -12 || sx > cssW + 12 || sy > cssH + 12) continue;
        ctx.fillRect(sx - sz / 2, sy - sz / 2, sz, sz);
        if (sz >= 5) ctx.strokeRect(sx - sz / 2, sy - sz / 2, sz, sz);
      }
    }
    if (this.overlays.magicStorage.length > 0) {
      const sz = Math.max(7, Math.min(14, this.zoom * 2.0));
      ctx.fillStyle = "#b980ff";
      ctx.strokeStyle = "#140c24";
      ctx.lineWidth = 1.5;
      for (const s of this.overlays.magicStorage) {
        const sx = toSx(s.heartX + 1);
        const sy = toSy(s.heartY + 1);
        if (sx < -16 || sy < -16 || sx > cssW + 16 || sy > cssH + 16) continue;
        ctx.fillRect(sx - sz / 2, sy - sz / 2, sz, sz);
        ctx.strokeRect(sx - sz / 2, sy - sz / 2, sz, sz);
      }
    }

    // 2. Structure & boss markers
    if (this.overlays.showMarkers && this.overlays.markers.length > 0) {
      ctx.font = '600 10px "Segoe UI", system-ui, sans-serif';
      ctx.textBaseline = "middle";
      for (const m of this.overlays.markers) {
        const sx = toSx(m.x);
        const sy = toSy(m.y);
        if (sx < -40 || sy < -20 || sx > cssW + 40 || sy > cssH + 20) continue;
        const isImportant =
          m.category === "Spawn" ||
          m.category === "Dungeon" ||
          m.category === "Draedon Lab" ||
          m.name.includes("Lihzahrd Altar");
        const r = isImportant ? 5.5 : 3.5;

        ctx.fillStyle = `rgb(${m.color[0]},${m.color[1]},${m.color[2]})`;
        ctx.strokeStyle = "#0a0d14";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.moveTo(sx, sy - r);
        ctx.lineTo(sx + r, sy);
        ctx.lineTo(sx, sy + r);
        ctx.lineTo(sx - r, sy);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();

        if (isImportant || this.zoom >= 1.2) {
          const textW = ctx.measureText(m.name).width;
          const bx = sx - textW / 2 - 4;
          const by = sy - r - 15;
          ctx.fillStyle = "rgba(12, 16, 24, 0.84)";
          ctx.fillRect(bx, by, textW + 8, 13);
          ctx.fillStyle = `rgb(${m.color[0]},${m.color[1]},${m.color[2]})`;
          ctx.fillText(m.name, bx + 4, by + 6.5);
        }
      }
    }

    // 3. Biome labels (pill badges)
    if (this.overlays.showBiomes && this.overlays.biomes.length > 0) {
      ctx.font = '700 11px "Segoe UI", system-ui, sans-serif';
      ctx.textBaseline = "middle";
      for (const b of this.overlays.biomes) {
        const sx = toSx(b.centerX);
        const sy = toSy(b.centerY);
        if (sx < -100 || sy < -30 || sx > cssW + 100 || sy > cssH + 30) continue;
        const tw = ctx.measureText(b.name).width;
        const pw = tw + 12;
        const ph = 18;
        ctx.fillStyle = "rgba(11, 14, 22, 0.78)";
        ctx.strokeStyle = `rgba(${b.color[0]},${b.color[1]},${b.color[2]}, 0.75)`;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.roundRect(sx - pw / 2, sy - ph / 2, pw, ph, 9);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = `rgb(${b.color[0]},${b.color[1]},${b.color[2]})`;
        ctx.fillText(b.name, sx - tw / 2, sy + 0.5);
      }
    }
  }
}
