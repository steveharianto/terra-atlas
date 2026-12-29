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
  chestIndex: number | null;
  chestName: string | null;
  chestItems: number | null;
  storageName: string | null;
  storageItems: number | null;
  tileIsModded: boolean;
  wallIsModded: boolean;
}

export interface BiomeRegion {
  id: string;
  name: string;
  category: string;
  color: [number, number, number];
  centerX: number;
  centerY: number;
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
  isModded: boolean;
}

export interface MapMarker {
  id: string;
  name: string;
  category: string;
  detail: string;
  x: number;
  y: number;
  color: [number, number, number];
}

export interface BossStatus {
  id: string;
  name: string;
  modName: string;
  downed: boolean;
  note: string;
  targetX: number | null;
  targetY: number | null;
}

export interface WorldAnalysis {
  biomes: BiomeRegion[];
  markers: MapMarker[];
  bosses: BossStatus[];
}

export interface ChestSummaryLite {
  index: number;
  x: number;
  y: number;
  name: string;
  itemCount: number;
  itemNames: string[];
}

export interface ChestItem {
  slot: number;
  modName: string;
  itemId: number | null;
  itemName: string;
  displayName: string;
  stack: number;
  prefix: string | null;
  iconKey: string;
}

export interface ChestData {
  index: number;
  x: number;
  y: number;
  name: string;
  items: ChestItem[];
}

export interface MagicStorageSummary {
  index: number;
  name: string;
  heartX: number;
  heartY: number;
  unitCount: number;
  uniqueItems: number;
  totalStack: number;
  itemNames: string[];
}

export interface MagicStorageNetwork {
  index: number;
  name: string;
  heartX: number;
  heartY: number;
  unitCount: number;
  totalStack: number;
  items: ChestItem[];
}

export interface LoadProgress {
  stage: string;
  percent: number;
}
