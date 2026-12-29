import { invoke } from "@tauri-apps/api/core";

export interface HoverCoords {
  tileX: number;
  tileY: number;
  clientX: number;
  clientY: number;
}

const CHUNK_SIZE = 32; // tiles
const TILE_PX = 16;
const CHUNK_PX = CHUNK_SIZE * TILE_PX; // 512
const SPRITE_LOD_ZOOM = 4.0; // px per tile
const MAX_CACHED_CHUNKS = 64;
const MAX_CONCURRENT_CHUNKS = 4;

export class MapViewport {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private bitmap: ImageBitmap | null = null;
  private worldW = 0;
  private worldH = 0;
  private worldGen = 0;

  // LRU chunk cache: key -> ImageBitmap (oldest first)
  private chunkCache = new Map<string, ImageBitmap>();
  private inFlight = new Set<string>();
  private pendingQueue: Array<{ cx: number; cy: number; key: string; gen: number }> = [];

  // Camera state in world tile coordinates
  private centerX = 0;
  private centerY = 0;
  private zoom = 1; // screen CSS pixels per tile
  private minZoom = 0.05;
  private maxZoom = 48;

  private isDragging = false;
  private lastX = 0;
  private lastY = 0;
  private dirty = false;
  private rafId = 0;

  private onHover: (coords: HoverCoords | null) => void;
  private onZoomChange?: (zoom: number) => void;
  private resizeObserver: ResizeObserver;

  constructor(
    canvas: HTMLCanvasElement,
    onHover: (coords: HoverCoords | null) => void,
    onZoomChange?: (zoom: number) => void
  ) {
    this.canvas = canvas;
    const ctx = canvas.getContext("2d", { alpha: false });
    if (!ctx) throw new Error("Failed to acquire 2D canvas context");
    this.ctx = ctx;
    this.onHover = onHover;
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
    const fitZoom = Math.min(rect.width / this.worldW, rect.height / this.worldH) * 0.96;
    this.minZoom = fitZoom * 0.5;
    this.zoom = fitZoom;
    this.centerX = this.worldW / 2;
    this.centerY = this.worldH / 2;
    this.onZoomChange?.(this.zoom);
    this.dirty = true;
  }

  public focusOn(tileX: number, tileY: number, targetZoom?: number): void {
    this.centerX = tileX;
    this.centerY = tileY;
    if (targetZoom !== undefined) {
      this.zoom = Math.max(this.minZoom, Math.min(this.maxZoom, targetZoom));
      this.onZoomChange?.(this.zoom);
    }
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
    const tx = this.centerX + (sx - rect.width / 2) / this.zoom;
    const ty = this.centerY + (sy - rect.height / 2) / this.zoom;
    return { x: tx, y: ty };
  }

  private bindEvents(): void {
    this.canvas.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      this.isDragging = true;
      this.lastX = e.clientX;
      this.lastY = e.clientY;
      this.canvas.classList.add("grabbing");
    });

    window.addEventListener("mouseup", () => {
      if (!this.isDragging) return;
      this.isDragging = false;
      this.canvas.classList.remove("grabbing");
    });

    window.addEventListener("mousemove", (e) => {
      if (this.isDragging) {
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
        .catch(() => {
          // Ignore transient chunk failures when panning away quickly
        })
        .finally(() => {
          this.inFlight.delete(req.key);
          this.pumpChunkQueue();
        });
    }
  }

  private touchCache(key: string, bmp: ImageBitmap): void {
    if (this.chunkCache.has(key)) {
      this.chunkCache.delete(key);
    }
    this.chunkCache.set(key, bmp);
    while (this.chunkCache.size > MAX_CACHED_CHUNKS) {
      const oldestKey = this.chunkCache.keys().next().value;
      if (oldestKey === undefined) break;
      const oldBmp = this.chunkCache.get(oldestKey);
      oldBmp?.close();
      this.chunkCache.delete(oldestKey);
    }
  }

  private startLoop(): void {
    const tick = () => {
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

    // Base overview layer (prevents any flicker while sprite chunks stream in)
    ctx.drawImage(this.bitmap, dx, dy, drawW, drawH);

    // High-detail exact sprite chunk overlay when zoomed in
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
            // Refresh LRU order
            this.chunkCache.delete(key);
            this.chunkCache.set(key, bmp);
            const sx = dx + cx * chunkScreenSize;
            const sy = dy + cy * chunkScreenSize;
            ctx.drawImage(bmp, sx, sy, chunkScreenSize, chunkScreenSize);
          } else if (!this.inFlight.has(key)) {
            newQueue.push({ cx, cy, key, gen: this.worldGen });
          }
        }
      }

      // Drop stale queued chunks outside the current viewport
      this.pendingQueue = newQueue;
      this.pumpChunkQueue();
    } else if (this.pendingQueue.length > 0) {
      this.pendingQueue = [];
    }

    ctx.strokeStyle = "rgba(255, 255, 255, 0.16)";
    ctx.lineWidth = 1;
    ctx.strokeRect(dx, dy, drawW, drawH);
  }
}
