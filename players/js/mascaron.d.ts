export type Mode = 'mono' | 'photo' | 'depth';
export type Color = [number, number, number];
export interface Options { seed?: number; mode?: Mode; mono?: Color; near?: Color; far?: Color; background?: Color | null; zoom?: number; dotSize?: number; idle?: number; sway?: boolean; blinks?: boolean; glances?: boolean }
export class Face { readonly name: string; readonly count: number }
export function read(bytes: ArrayBuffer | Uint8Array): Promise<Face>;
export function load(url: string): Promise<Face>;
export class Player implements Required<Omit<Options, 'seed'>> {
  constructor(face: Face, options?: Options);
  readonly expressions: string[]; readonly animations: string[]; readonly speaking: boolean;
  mode: Mode; mono: Color; near: Color; far: Color; background: Color | null; zoom: number; dotSize: number; idle: number; sway: boolean; blinks: boolean; glances: boolean;
  express(expression: string): void;
  demo(name?: 'auto' | 'talk'): void;
  shape(mix: Record<string, number>): void;
  blink(): void; wink(side?: 'left' | 'right'): void;
  look(x?: number | null, y?: number): void; follow(x?: number | null, y?: number): void;
  viseme(id?: number | string | null, strength?: number): void;
  speak(timed: [viseme: number | string, at: number][], options?: { audio?: HTMLMediaElement; clock?: () => number; length?: number }): Promise<void>;
  learn(file: string | URL | ArrayBuffer | Uint8Array): Promise<string>; readonly languages: string[];
  mime(text: string, lang?: string, rate?: number): void;
  stop(): void;
  turn(yaw: number, pitch?: number, smoothly?: boolean): void;
  enter(name?: string, seconds?: number): void; exit(name?: string, seconds?: number): void; animate(name: string, seconds?: number): void;
  step(seconds: number): void;
  dots(width: number, height: number): number; dot(number: number, what: number): number;
  paint(width: number, height: number, pixels?: Uint8ClampedArray): Uint8ClampedArray;
  attach(canvas: HTMLCanvasElement): () => void;
}
