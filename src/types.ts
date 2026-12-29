export interface WorldFileEntry {
  name: string;
  source: string;
  wldPath: string;
  twldPath: string | null;
  sizeBytes: number;
  hasTwld: boolean;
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
