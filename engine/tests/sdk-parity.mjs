import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import init, { Simulation, Simulations, legal_moves } from '../pkg/special_gomoku_engine.js';
await init({
    module_or_path: readFileSync(new URL('../pkg/special_gomoku_engine_bg.wasm', import.meta.url)),
});
const records = readFileSync(process.argv[2], 'utf8').trim().split('\n').map(JSON.parse);
for (const [i, r] of records.entries()) {
    const root = new Simulation(JSON.stringify({ position: r.position, bags: r.bags }), r.seed);
    const clone = root.duplicate(),
        batch = new Simulations();
    assert.deepEqual([...legal_moves(JSON.stringify(r.position))], r.legal, 'public legal ' + i);
    assert.deepEqual([...root.legal_move_words()], r.legal, 'instance legal ' + i);
    assert.deepEqual([...root.board_words()], r.pre);
    assert.deepEqual(JSON.parse(root.observation()), r.position);
    assert.equal(clone.step(Int16Array.from(r.action)), r.outcome);
    assert.deepEqual([...clone.board_words()], r.post);
    assert.deepEqual(JSON.parse(clone.observation()), r.postObservation);
    assert.deepEqual([...root.board_words()], r.pre);
    assert.deepEqual(JSON.parse(root.observation()), r.position);
    assert.deepEqual([...root.rollouts(Uint32Array.from(r.seeds), 12)], r.rollouts);
    batch.push(root);
    batch.push(root);
    assert.deepEqual([...batch.step(Int16Array.from(r.packed))], r.batchCodes);
    assert.deepEqual([...batch.observations()], r.batchBoards);
    batch.free();
    clone.free();
    root.free();
}
console.log('Node/WASM:', records.length, 'fixtures equal to Rust');
if (process.argv.includes('--bench')) {
    const deck = { plain: 18, gravity: 2, mine: 1 };
    const root = new Simulation(JSON.stringify({ decks: [deck, deck] }), 42);
    for (let i = 0; i < 8; i++) {
        const a = root.legal_move_words(),
            k = Math.floor(a.length / 5 / 2) * 5;
        root.step(a.subarray(k, k + 5));
    }
    const a = root.legal_move_words(),
        moves = [];
    for (let i = 0; i < a.length; i += 5) moves.push(a.subarray(i, i + 5));
    const run = (count) => {
        const start = performance.now();
        for (let i = 0; i < count; i++)
            for (const m of moves) {
                const b = root.duplicate();
                b.step(m);
                b.free();
            }
        return performance.now() - start;
    };
    run(35);
    console.log(
        JSON.stringify({ wasm_search: Array.from({ length: 5 }, () => run(200)), nodes: moves.length * 200 }),
    );
    root.free();
}
