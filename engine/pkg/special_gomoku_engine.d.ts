/* tslint:disable */
/* eslint-disable */

export class Simulation {
    free(): void;
    [Symbol.dispose](): void;
    board_words(): Int16Array;
    browser_frame(): string;
    browser_play(action: string, trial: boolean): string;
    browser_trial_step(slot: number, x: number, y: number, tx: number, ty: number): Int16Array;
    duplicate(): Simulation;
    legal_move_words(): Int16Array;
    constructor(input: string, seed: number);
    observation(): string;
    rollouts(seeds: Uint32Array, max_steps: number): Int16Array;
    step(words: Int16Array): number;
}

export class Simulations {
    free(): void;
    [Symbol.dispose](): void;
    constructor();
    observations(): Int16Array;
    push(game: Simulation): void;
    step(words: Int16Array): Int16Array;
}

export function browser_ability_order(): string;

export function legal_moves(observation: string): Int16Array;

export function preview_placement(input: string, seed: number): string;

export function rules_version(): number;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_simulation_free: (a: number, b: number) => void;
    readonly __wbg_simulations_free: (a: number, b: number) => void;
    readonly browser_ability_order: () => [number, number];
    readonly legal_moves: (a: number, b: number) => [number, number, number, number];
    readonly preview_placement: (a: number, b: number, c: number) => [number, number, number, number];
    readonly rules_version: () => number;
    readonly simulation_board_words: (a: number) => [number, number];
    readonly simulation_browser_frame: (a: number) => [number, number, number, number];
    readonly simulation_browser_play: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly simulation_browser_trial_step: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly simulation_duplicate: (a: number) => number;
    readonly simulation_legal_move_words: (a: number) => [number, number];
    readonly simulation_new: (a: number, b: number, c: number) => [number, number, number];
    readonly simulation_observation: (a: number) => [number, number, number, number];
    readonly simulation_rollouts: (a: number, b: number, c: number, d: number) => [number, number];
    readonly simulation_step: (a: number, b: number, c: number) => [number, number, number];
    readonly simulations_new: () => number;
    readonly simulations_observations: (a: number) => [number, number];
    readonly simulations_push: (a: number, b: number) => void;
    readonly simulations_step: (a: number, b: number, c: number) => [number, number, number, number];
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
