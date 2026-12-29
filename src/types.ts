export interface WorldFileEntry {
  name: string;
  source: string;
  wldPath: string;
  twldPath: string | null;
  sizeBytes: number;
  hasTwld: boolean;
}

export interface SpriteStats {
  vanillaTilesLoaded: number;
  vanillaTilesTotal: number;
  vanillaWallsLoaded: number;
  vanillaWallsTotal: number;
  modTilesLoaded: number;
  modTilesTotal: number;
  modWallsLoaded: number;
  modWallsTotal: number;
}

export interface WorldSummary {
  name: string;
  seed: string;
  version: number;
  width: number;
  height: number;
  gameMode: string;
  isCrimson: boolean;
  hasTwld: boolean;
  modTileCount: number;
  modWallCount: number;
  chestCount: number;
  usedMods: string[];
  spawnX: number;
  spawnY: number;
  surfaceLayer: number;
  rockLayer: number;
  loadMs: number;
  spriteStats: SpriteStats;
}

export interface AssetPaths {
  terrariaImages: string | null;
  localMods: string | null;
  workshopMods: string | null;
  cacheDir: string;
}

export interface TileHoverInfo {
  x: number;
  y: number;
  depthLayer: string;
  tileName: string | null;
  wallName: string | null;
  liquidName: string | null;
  chestName: string | null;
  chestItems: number | null;
  tileIsModded: boolean;
  wallIsModded: boolean;
}

export interface LoadProgress {
  stage: string;
  percent: number;
}
