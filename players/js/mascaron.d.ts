export type Mode = 'mono' | 'photo' | 'depth';
export type Color = [number, number, number];
export interface Options { seed?: number; mode?: Mode; mono?: Color; near?: Color; far?: Color; mid?: Color | null; background?: Color | null; zoom?: number; dotSize?: number; idle?: number; sway?: boolean; blinks?: boolean; glances?: boolean }
/** A mouth shape, 0 to 21 or a name such as 'PP', or phonetic text: one letter, a whole word, or marks and pauses between them. */
export type Sound = number | string;
/** What the lips follow: an <audio> element, or a function that says how far your sound is, in seconds. */
export interface Voice { audio?: HTMLMediaElement; clock?: () => number; length?: number }
export class Face { readonly name: string; readonly count: number }
export function read(bytes: ArrayBuffer | Uint8Array): Promise<Face>;
export function load(url: string): Promise<Face>;
export class Player implements Required<Omit<Options, 'seed'>> {
  constructor(face: Face, options?: Options);
  readonly expressions: string[]; readonly animations: string[]; readonly speaking: boolean; readonly paused: boolean; readonly mouthOpen: number;
  mode: Mode; mono: Color; near: Color; far: Color; mid: Color | null; background: Color | null; zoom: number; dotSize: number; idle: number; sway: boolean; blinks: boolean; glances: boolean;
  express(expression: string): void;
  demo(name?: 'auto' | 'talk'): void;
  shape(mix: Record<string, number>): void;
  blink(): void; wink(side?: 'left' | 'right'): void;
  look(x?: number | null, y?: number): void; follow(x?: number | null, y?: number): void;
  viseme(id?: number | string | null, strength?: number): void;
  speak(timed: [sound: Sound, at: number][], voice?: Voice): Promise<void>;
  learn(file: string | URL | ArrayBuffer | Uint8Array): Promise<string>; readonly languages: string[];
  mime(text: string, lang?: string, options?: number | (Voice & { rate?: number })): Promise<void>;
  weight(shape: string): number;
  stop(): void;
  turn(yaw: number, pitch?: number, smoothly?: boolean): void;
  enter(name?: string, seconds?: number): void; exit(name?: string, seconds?: number): void; animate(name: string, seconds?: number): void;
  step(seconds: number): void;
  dots(width: number, height: number): number; dot(number: number, what: number): number;
  paint(width: number, height: number, pixels?: Uint8ClampedArray): Uint8ClampedArray;
  attach(canvas: HTMLCanvasElement, options?: { webgl?: boolean }): () => void;
  pause(): void; resume(): void;
}
