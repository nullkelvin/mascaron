export interface Options {
  /** Name of the face. */
  name?: string;
  /** Which face, if the photo has several; 1 is the biggest. */
  face?: number;
  /** `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5`. As in the photo if not set. */
  eyes?: string;
  /** Size of the nose in small steps from -6 to 6. */
  nose?: number;
  /** Roughly how many visible dots, from 4,000 to 60,000. Usually 14,000. */
  dots?: number;
  /** Don't paint skin over hair that falls on the face. */
  keepHair?: boolean;
  /** Keep the photo's expression as the resting face. */
  keepExpression?: boolean;
  /** Go on even if the photo doesn't look suitable. */
  force?: boolean;
}
export interface MadeFace {
  /** The bytes of a .masc file: save them, or hand them to `read` of the player. */
  masc: Uint8Array<ArrayBuffer>;
  /** How many dots there are. */
  dots: number;
  /** Height of the face in the photo, in pixels. 300 or more looks best. */
  height: number;
  /** What was done to the photo, such as "took out the smile". */
  changes: string[];
  /** What could be better, for whoever chose the photo. */
  notes: string[];
}
export type Photo = string | URL | Blob | ArrayBuffer | ArrayBufferView | ImageData | ImageBitmap | HTMLImageElement | HTMLCanvasElement | HTMLVideoElement | OffscreenCanvas;
/** Turn a photo into a face. Takes a few seconds, in a worker. The same photo always gives the same face. */
export function make(photo: Photo, options?: Options): Promise<MadeFace>;
/** The maker itself, for a server or a bundler that puts mascaron_maker.wasm elsewhere: call it once, before `make`. */
export function use(wasm: string | URL | Response | ArrayBuffer | Uint8Array | WebAssembly.Module | Promise<Response>): Promise<void>;
/** Why a photo can't be turned into a face, in words for whoever chose the photo. */
export class MakerError extends Error { constructor(text: string, canForce: boolean); /** Whether the option `force` would make a face anyway. */ readonly canForce: boolean; }
