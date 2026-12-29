export interface HoverCoords {
  tileX: number;
  tileY: number;
  clientX: number;
  clientY: number;
}

export class MapViewport {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private bitmap: ImageBitmap | null = null;
  private worldW = 0;
  private worldH = 0;

  // Camera state in world tile coordinates
  private centerX = 0;
  private centerY = 0;
  private zoom = 1; // screen CSS pixels per tile
  private minZoom = 0.05;
  private maxZoom = 24;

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

  public async setOverview(rgba: Uint8Array<ArrayBuffer>, width: number, height: number): Promise<void> {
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
        const factor = e.deltaY < 0 ? 1.22 : 1 / 1.22;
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
    const w = this.canvas.width;
    const h = this.canvas.height;
    const cssW = w / dpr;
    const cssH = h / dpr;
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

    // Subtle crisp border around the world bounds
    ctx.strokeStyle = "rgba(255, 255, 255, 0.16)";
    ctx.lineWidth = 1;
    ctx.strokeRect(dx, dy, drawW, drawH);
  }
}
