'use strict';

const { execFileSync } = require('node:child_process');
const Module = require('node:module');
const path = require('node:path');

const baseline = '4e2d0e7b9030badf9960c9e2c69217e64772cd54';
function loadLegacy(name, dependencies = {}) {
    const filename = path.resolve(__dirname, '../..', name);
    const source = execFileSync('git', ['show', `${baseline}:${name}`], {
        cwd: path.dirname(filename),
        encoding: 'utf8',
    });
    const mod = new Module(filename);
    mod.filename = filename;
    mod.require = (id) => {
        if (!Object.hasOwn(dependencies, id)) throw new Error(`unexpected dependency ${id}`);
        return dependencies[id];
    };
    mod._compile(source, filename);
    return mod.exports;
}

const g = loadLegacy('script.js', { './deck.js': loadLegacy('deck.js') });
const { state } = g;
const targetMoves = () => {
    const result = [];
    const sniperTargets = [];
    if (state.players[state.turn].hand.some((card) => g.effectiveAbility(card, state.turn) === 'sniper')) {
        for (let y = 0; y < g.SIZE; y++)
            for (let x = 0; x < g.SIZE; x++)
                if (g.canSnipe(state.board, x, y, -1, -1)) sniperTargets.push([x, y]);
    }
    for (const [slot, card] of state.players[state.turn].hand.entries()) {
        if (g.cardBlocked(card, state.turn)) continue;
        const ability = g.effectiveAbility(card, state.turn);
        for (let y = 0; y < g.SIZE; y++) {
            for (let x = 0; x < g.SIZE; x++) {
                if (!g.canPlaceAt(x, y, state.turn, ability)) continue;
                const targets = [];
                if (ability === 'sniper') {
                    targets.push(...sniperTargets);
                }
                if (targets.length === 0) result.push({ slot, x, y });
                else for (const target of targets) result.push({ slot, x, y, target });
            }
        }
    }
    return result;
};

const board = (cells) =>
    cells.map((row) =>
        row.map((stone) => {
            if (!stone) return null;
            const { uid, ...visible } = stone;
            if (visible.color === 'n') visible.color = null;
            return visible;
        }),
    );

function observation() {
    return {
        board: board(state.board),
        hands: ['b', 'w'].map((color) => state.players[color].hand.map((card) => card.ability)),
        turn: state.turn,
        sealed: state.sealed,
        chainTurn: state.chainTurn,
        moveCount: state.moveCount,
        outcome: state.phase !== 'end' ? null : state.winner ? { [state.winKind]: state.winner } : 'draw',
    };
}

function start(seed, decks) {
    g.setSeed(seed);
    Object.assign(state, {
        board: g.newBoard(),
        players: { b: g.makePlayer('b', decks[0]), w: g.makePlayer('w', decks[1]) },
        turn: 'b',
        phase: 'play',
        sealed: null,
        chainTurn: null,
        moveCount: 0,
        logs: [],
    });
}

function step(move) {
    state.selected = move.slot;
    const legal = targetMoves().flatMap((m) => [m.slot, m.x, m.y, ...(m.target || [-1, -1])]);
    const result = g.playMove(move.x, move.y, move.target || null);
    if (!result.ok) throw new Error('fixture action rejected');
    return {
        move,
        legal,
        observation: observation(),
        ability: result.ability,
        rolled: result.rolled,
        extraTurn: result.extraTurn,
        lastMove: state.lastMove,
        winLine: result.winner ? state.winLine : null,
        stages: result.steps.map(({ board: b }) => board(b)),
    };
}

function random(seed) {
    return (size) => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return seed % size;
    };
}

if (process.argv[2] === 'bench') {
    const deck = { plain: 18, gravity: 2, mine: 1 };
    start(42, [deck, deck]);
    for (let i = 0; i < 8; i++) {
        const legal = targetMoves(),
            m = legal[Math.floor(legal.length / 2)];
        state.selected = m.slot;
        g.playMove(m.x, m.y, m.target || null, true);
    }
    const root = {
        ...state,
        board: g.snapshot(state.board),
        players: Object.fromEntries(
            ['b', 'w'].map((c) => [
                c,
                { ...state.players[c], hand: [...state.players[c].hand], bag: [...state.players[c].bag] },
            ]),
        ),
    };
    const legal = targetMoves();
    const run = (count, record) => {
        const start = process.hrtime.bigint();
        for (let i = 0; i < count; i++)
            for (const m of legal) {
                Object.assign(state, root, {
                    board: g.snapshot(root.board),
                    players: Object.fromEntries(
                        ['b', 'w'].map((c) => [
                            c,
                            {
                                ...root.players[c],
                                hand: [...root.players[c].hand],
                                bag: [...root.players[c].bag],
                            },
                        ]),
                    ),
                    logs: [],
                    selected: m.slot,
                });
                if (!g.playMove(m.x, m.y, m.target || null, !record).ok)
                    throw Error('invalid benchmark move');
            }
        return { nodes: count * legal.length, ms: Number(process.hrtime.bigint() - start) / 1e6 };
    };
    run(35, false);
    run(35, true);
    console.log(
        JSON.stringify({
            js_search: Array.from({ length: 5 }, () => run(200, false).ms),
            js_stages: Array.from({ length: 5 }, () => run(200, true).ms),
            nodes: legal.length * 200,
        }),
    );
    process.exit();
}

const large = process.argv.includes('--large');
const emit = (record) => process.stdout.write(JSON.stringify(record) + '\n');
for (let i = 0; i < (large ? 2000 : 64); i++) {
    const abilities = g.SPECIAL_IDS;
    const next = random(i + 2);
    const deck = () => {
        const selected = Object.fromEntries(
            Array.from({ length: 4 }, () => [abilities[next(abilities.length)], 1]),
        );
        const points = g.deckPoints(selected);
        if (points < 24) selected.plain = 24 - points;
        return selected;
    };
    const decks = [deck(), deck()];
    if (decks.some((d) => g.deckPoints(d) > 24)) continue;
    const seed = 1000 + i;
    start(seed, decks);
    const initial = observation();
    const turns = [];
    while (state.phase === 'play') {
        const legal = targetMoves();
        if (legal.length === 0) break;
        turns.push(step(legal[next(legal.length)]));
    }
    emit({ kind: 'game', seed, decks, initial, turns });
}

const placements = [];
for (const ability of ['plain', ...g.SPECIAL_IDS]) {
    const seed = 7654321;
    start(seed, [[], []]);
    state.players.b.hand = [g.makeCard(ability), g.makeCard('plain')];
    state.players.w.hand = [g.makeCard('plain')];
    state.players.b.bag = ['go', 'plain'].map(g.makeCard);
    state.players.w.bag = ['mine', 'plain'].map(g.makeCard);
    state.moveCount = 12;
    const put = (x, y, color, id, extra) => {
        state.board[y][x] = g.newPiece(color, id, state, extra);
    };
    put(4, 4, 'w', 'weight');
    put(5, 4, 'w', 'plain');
    put(5, 3, 'b', 'plain');
    put(6, 5, 'w', 'mine');
    put(6, 6, 'b', 'grow', { age: 1 });
    put(4, 5, 'w', 'shield');
    put(6, 4, 'w', 'timeBomb', { fuse: 1 });
    put(5, 6, 'b', 'flag');
    put(8, 5, 'b', 'antigravity');
    put(9, 5, 'b', 'gravity');
    put(5, 9, 'b', 'go');
    const initial = observation();
    const bags = ['b', 'w'].map((color) => state.players[color].bag.map((c) => c.ability).reverse());
    const move = { slot: 0, x: 5, y: 5, ...(ability === 'sniper' ? { target: [5, 4] } : {}) };
    placements.push({ name: ability, seed, initial, bags, turn: step(move) });
}

function fixed(name, setup, move) {
    const seed = 5;
    start(seed, [[], []]);
    state.players.b.hand = [g.makeCard('plain')];
    state.players.w.hand = [g.makeCard('plain')];
    const put = (x, y, color, id = 'plain') => {
        state.board[y][x] = g.newPiece(color, id, state);
    };
    setup(put);
    const initial = observation();
    const bags = [[], []];
    placements.push({ name, seed, initial, bags, turn: step(move) });
}

fixed(
    'flag victory',
    (put) => {
        put(5, 5, 'b', 'flag');
        put(5, 4, 'b');
        put(5, 6, 'b');
        put(4, 5, 'b');
    },
    { slot: 0, x: 6, y: 5 },
);
fixed(
    'line attributed to spy',
    (put) => {
        for (let x = 2; x < 6; x++) put(x, 4, 'b');
        state.board[4][3].ability = 'spy';
        state.board[4][3].owner = 'w';
    },
    { slot: 0, x: 6, y: 4 },
);
fixed(
    'full board draw',
    (put) => {
        for (let y = 0; y < g.SIZE; y++) {
            for (let x = 0; x < g.SIZE; x++) {
                if (x !== 5 || y !== 5) put(x, y, 'n', 'block');
            }
        }
    },
    { slot: 0, x: 5, y: 5 },
);
fixed(
    'both bags exhausted',
    () => {
        state.players.w.hand = [];
    },
    { slot: 0, x: 5, y: 5 },
);
fixed(
    'skip exhausted opponent',
    () => {
        state.players.b.hand.push(g.makeCard('plain'));
        state.players.w.hand = [];
    },
    { slot: 0, x: 5, y: 5 },
);
fixed(
    'chain restricts the extra turn',
    () => {
        state.chainTurn = 'b';
        state.players.b.hand.unshift(g.makeCard('seal'));
    },
    { slot: 1, x: 5, y: 5 },
);

for (const item of placements) emit({ kind: 'fixture', ...item });
if (large) {
    const abilities = g.SPECIAL_IDS;
    for (const acting of abilities)
        for (const incumbent of abilities)
            for (let layout = 0; layout < 4; layout++) {
                const seed = 7654321 + layout;
                start(seed, [[], []]);
                state.moveCount = 20;
                const put = (x, y, color, ability, extra = {}) => {
                    state.board[y][x] = g.newPiece(color, ability, state, extra);
                };
                const enemy = layout === 1 ? 'b' : 'w';
                const [ix, iy] = [
                    [6, 5],
                    [5, 4],
                    [5, 3],
                    [5, 5],
                ][layout];
                put(ix, iy, enemy, incumbent, {
                    ...(incumbent === 'timeBomb' ? { fuse: 1 } : {}),
                    ...(incumbent === 'grow' ? { age: 1 } : {}),
                    ...(incumbent === 'spy' ? { owner: enemy === 'b' ? 'w' : 'b' } : {}),
                });
                if (layout === 2) {
                    put(4, 4, 'b', 'gravity');
                    put(6, 4, 'w', 'antigravity');
                    put(6, 6, 'w', 'mine');
                    put(3, 5, 'b', 'grow', { age: 1 });
                    put(5, 6, 'b', 'go');
                    put(7, 6, 'w', 'timeBomb', { fuse: 1 });
                    put(4, 5, 'n', 'block');
                    put(5, 2, 'w', 'shield');
                    put(6, 5, 'b', 'plain');
                    put(5, 4, 'w', 'plain');
                }
                state.players.b.hand = [g.makeCard(acting), g.makeCard('plain')];
                state.players.w.hand = [g.makeCard('plain')];
                state.players.b.bag = ['plain', 'plain'].map(g.makeCard);
                state.players.w.bag = ['plain', 'plain'].map(g.makeCard);
                const initial = observation(),
                    bags = [
                        ['plain', 'plain'],
                        ['plain', 'plain'],
                    ];
                const legal = targetMoves().filter((m) => m.slot === 0);
                const move =
                    legal.find(
                        (m) => m.x === 5 && m.y === 5 && (!m.target || m.target.join() === [ix, iy].join()),
                    ) ||
                    legal.find((m) => m.x === 5 && m.y === 5) ||
                    legal[0];
                emit({
                    kind: 'pair',
                    name: `${acting}/${incumbent}/${layout}`,
                    acting,
                    incumbent,
                    layout,
                    seed,
                    initial,
                    bags,
                    turn: step(move),
                });
            }
    let appliedBoth = 0,
        chosenFirst = 0;
    for (const first of abilities)
        for (const second of abilities) {
            const seed = 22000 + chosenFirst++;
            start(seed, [[], []]);
            state.moveCount = 13;
            const put = (x, y, c, a, extra = {}) => (state.board[y][x] = g.newPiece(c, a, state, extra));
            put(4, 4, 'w', 'weight');
            put(5, 4, 'w', 'plain');
            put(6, 5, 'b', 'gravity');
            put(7, 5, 'w', 'mine');
            put(6, 6, 'b', 'grow', { age: 1 });
            put(5, 2, 'w', 'timeBomb', { fuse: 1 });
            put(5, 6, 'w', 'go');
            put(5, 7, 'b', 'shield');
            put(3, 5, 'w', 'antigravity');
            state.players.b.hand = [first, 'plain'].map(g.makeCard);
            state.players.w.hand = [second, 'plain'].map(g.makeCard);
            state.players.b.bag = ['plain', 'plain'].map(g.makeCard);
            state.players.w.bag = ['plain', 'plain'].map(g.makeCard);
            const initial = observation(),
                bags = [
                    ['plain', 'plain'],
                    ['plain', 'plain'],
                ];
            const moves = targetMoves().filter((m) => m.slot === 0);
            const turns = [step(moves.find((m) => m.x === 5 && m.y === 5) || moves[0])];
            let appliedSecond = false;
            for (let i = 0; i < 2 && state.phase === 'play'; i++) {
                const slot = state.players[state.turn].hand.findIndex((card) => card.ability === second);
                const legal = targetMoves();
                const actions = legal.filter((m) => m.slot === slot);
                const move = actions.find((m) => m.x === 6 && m.y === 4) || actions[0] || legal[0];
                if (!move) break;
                const able = state.players[state.turn].hand[move.slot].ability;
                if (
                    state.turn === 'w' &&
                    able === second &&
                    g.effectiveAbility(state.players.w.hand[move.slot], 'w') === second
                ) {
                    turns.push(step(move));
                    appliedSecond = true;
                    break;
                }
                turns.push(step(move));
            }
            appliedBoth += Number(appliedSecond);
            emit({ kind: 'chain', name: `${first} then ${second}`, seed, initial, bags, turns });
        }
    console.error(
        `two-step fixtures: ${appliedBoth}/${chosenFirst} used both requested abilities with the second unsealed`,
    );
    const reached = new Set();
    for (let seed = 1; seed <= 1024; seed++) {
        start(seed, [[], []]);
        state.players.b.hand = ['mystery', 'plain'].map(g.makeCard);
        state.players.w.hand = ['plain'].map(g.makeCard);
        state.board[5][4] = g.newPiece('w', 'timeBomb', state, { fuse: 1 });
        state.board[5][6] = g.newPiece('b', 'grow', state, { age: 1 });
        state.board[4][5] = g.newPiece('w', 'mine', state);
        const initial = observation(),
            bags = [[], []];
        const turn = step({ slot: 0, x: 5, y: 5 });
        reached.add(turn.rolled);
        emit({ kind: 'mystery', name: 'mystery ' + seed, seed, initial, bags, turn });
    }
    console.error(reached.size + ' mystery outcomes reached, expected ' + (g.SPECIAL_IDS.length - 3));
    if (reached.size !== g.SPECIAL_IDS.length - 3) throw Error('incomplete mystery coverage');
}
