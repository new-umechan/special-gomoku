use special_gomoku_engine::{Deck, Game, Move};

#[test]
fn generations_and_clones_are_independent() {
    let deck = Deck::from([("plain".into(), 20), ("grow".into(), 1)]);
    let original = Game::new([&deck, &deck], 5).unwrap();
    let mut left = original.clone();
    let mut right = original.clone();
    let options = original.observation().legal_moves();
    left.play(options[0], false).unwrap();
    right.play(options[1], false).unwrap();
    assert_ne!(left.observation(), right.observation());
    assert_eq!(original.observation().move_count, 0);
    assert_eq!(
        original.observation().turn,
        special_gomoku_engine::Color::Black
    );
    let mut batch = special_gomoku_engine::Batch::default();
    batch.push(original.clone());
    batch.push(original.clone());
    let actions: Vec<_> = [options[0], options[1]]
        .into_iter()
        .flat_map(Move::words)
        .collect();
    assert_eq!(batch.step(&actions).unwrap(), [0, 0]);
    let boards = batch.observations();
    assert_ne!(
        boards[..special_gomoku_engine::BOARD_WORDS],
        boards[special_gomoku_engine::BOARD_WORDS..]
    );
    assert_eq!(
        original.rollouts(&[1, 2, 3], 48),
        original.rollouts(&[1, 2, 3], 48)
    );
}
use special_gomoku_engine::Observation;
use std::{collections::VecDeque, thread};
fn setup(seed: u32) -> Game {
    let a = Deck::from([
        ("plain".into(), 8),
        ("gravity".into(), 2),
        ("grow".into(), 1),
        ("mystery".into(), 2),
    ]);
    let b = Deck::from([
        ("plain".into(), 7),
        ("warp".into(), 2),
        ("timeBomb".into(), 2),
        ("mine".into(), 2),
    ]);
    if seed.is_multiple_of(2) {
        Game::new([&a, &b], seed).unwrap()
    } else {
        let mut key = [55u8; 32];
        key[0..4].copy_from_slice(&seed.to_le_bytes());
        Game::new_competitive([&a, &b], key).unwrap()
    }
}
fn tick(game: &mut Game) -> bool {
    let m = game.observation().legal_moves();
    if m.is_empty() {
        false
    } else {
        let count = game.observation().move_count as usize;
        game.play(m[(331 + count * 997) % m.len()], false).unwrap();
        true
    }
}
fn run(seed: u32) -> Vec<Observation> {
    let mut game = setup(seed);
    let mut trace = vec![game.observation().clone()];
    while tick(&mut game) {
        trace.push(game.observation().clone());
    }
    trace
}
#[test]
#[ignore = "large validation"]
fn independent_under_interleaving_and_parallel_execution() {
    let n = 256;
    let expected: Vec<_> = (0..n).map(run).collect();
    let mut batch: VecDeque<_> = (0..n)
        .map(|seed| {
            let game = setup(seed);
            let trace = vec![game.observation().clone()];
            (seed, game, trace)
        })
        .collect();
    let mut interleaved = 0;
    while let Some((seed, mut game, mut trace)) = batch.pop_front() {
        if tick(&mut game) {
            trace.push(game.observation().clone());
            batch.push_back((seed, game, trace));
        } else {
            assert_eq!(trace, expected[seed as usize]);
            interleaved += 1;
        }
    }
    let matrices = thread::scope(|s| {
        (0..16)
            .map(|tid| {
                s.spawn(move || {
                    (tid..n)
                        .step_by(16)
                        .map(|i| (i, run(i)))
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    for (i, trace) in matrices.into_iter().flatten() {
        assert_eq!(trace, expected[i as usize]);
    }
    println!("same process: {interleaved} interleaved, {n} on 16 threads, {} verified turns per configuration",expected.iter().map(|s|s.len()-1).sum::<usize>());
}
