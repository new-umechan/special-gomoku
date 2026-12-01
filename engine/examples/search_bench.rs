use special_gomoku_engine::{Batch, Deck, Game};
use std::{hint::black_box, time::Instant};

fn main() {
    let deck = Deck::from([
        ("plain".into(), 11),
        ("gravity".into(), 2),
        ("grow".into(), 1),
        ("mystery".into(), 2),
    ]);
    let mut game = Game::new([&deck, &deck], 42).unwrap();
    for _ in 0..8 {
        let legal = game.observation().legal_moves();
        game.play(legal[legal.len() / 2], false).unwrap();
    }
    let legal = game.observation().legal_moves();
    let start = Instant::now();
    for _ in 0..32 {
        for &action in &legal {
            let mut branch = game.clone();
            black_box(branch.play(action, false).unwrap());
        }
    }
    println!(
        "branch: {} steps in {:.2?}",
        legal.len() * 32,
        start.elapsed()
    );

    let seeds: Vec<_> = (0..256).collect();
    let start = Instant::now();
    black_box(game.rollouts(&seeds, 12));
    println!("rollout: {} trials in {:.2?}", seeds.len(), start.elapsed());

    let mut batch = Batch::default();
    for _ in &seeds {
        batch.push(game.clone());
    }
    let actions: Vec<_> = seeds.iter().flat_map(|_| legal[0].words()).collect();
    let start = Instant::now();
    black_box(batch.step(&actions).unwrap());
    black_box(batch.observations());
    println!(
        "batch: {} environments in {:.2?}",
        seeds.len(),
        start.elapsed()
    );
}
