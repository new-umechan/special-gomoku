use serde::Deserialize;
use serde_json::{json, to_value};
use special_gomoku_engine::{
    outcome_code, Ability, Batch, Board, Coord, Deck, Game, Move, Observation,
};
use std::{
    collections::HashSet,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    process::{Command, Stdio},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Turn {
    #[serde(rename = "move")]
    action: Move,
    legal: Vec<i16>,
    observation: Observation,
    ability: Ability,
    rolled: Option<Ability>,
    extra_turn: bool,
    last_move: Option<Coord>,
    win_line: Option<Vec<Coord>>,
    stages: Vec<Board>,
}

#[derive(Deserialize)]
struct Record {
    kind: String,
    seed: u32,
    initial: Observation,
    name: Option<String>,
    decks: Option<[Deck; 2]>,
    bags: Option<[Vec<Ability>; 2]>,
    turn: Option<Turn>,
    turns: Option<Vec<Turn>>,
    acting: Option<Ability>,
    incumbent: Option<Ability>,
}

fn export_sdk_case(
    output: &mut impl Write,
    position: &Observation,
    item: &Turn,
    bags: [Vec<Ability>; 2],
    seed: u32,
) {
    let root = Game::from_observation(position.clone(), bags.clone(), seed).unwrap();
    let seeds = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut branch = root.clone();
    branch.play(item.action, false).unwrap();
    let second = root.observation().legal_moves()[0];
    let mut batch = Batch::default();
    batch.push(root.clone());
    batch.push(root.clone());
    let packed: Vec<_> = [item.action, second]
        .into_iter()
        .flat_map(Move::words)
        .collect();
    let codes = batch.step(&packed).unwrap();
    writeln!(
        output,
        "{}",
        json!({
            "position": position, "bags": bags, "seed": seed, "legal": item.legal,
            "action": item.action.words(), "pre": root.observation().words().to_vec(),
            "post": branch.observation().words().to_vec(), "postObservation": branch.observation(),
            "outcome": outcome_code(branch.observation().outcome),
            "seeds": seeds, "rollouts": root.rollouts(&seeds, 12), "packed": packed,
            "batchCodes": codes, "batchBoards": batch.observations()
        })
    )
    .unwrap();
}

fn compare(large: bool) {
    let mut command = Command::new("node");
    command
        .arg("tests/legacy-fixtures.cjs")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdout(Stdio::piped());
    if large {
        command.arg("--large");
    }
    let mut oracle = command.spawn().expect("Node.js is needed for parity tests");
    let mut export = std::env::var_os("GOMOKU_SDK_CASES")
        .map(|path| BufWriter::new(File::create(path).expect("create SDK fixture output")));
    let mut samples = [0; 2];
    let mut counts = [0; 5];
    let (mut turns, mut legal_actions, mut multi_stage, mut max_stages) = (0, 0, 0, 0);
    let mut pairs = HashSet::new();
    let mut mysteries = HashSet::new();
    for line in BufReader::new(oracle.stdout.take().unwrap()).lines() {
        let row: Record = serde_json::from_str(&line.unwrap()).expect("legacy fixture");
        let kind = match row.kind.as_str() {
            "game" => 0,
            "fixture" => 1,
            "pair" => 2,
            "chain" => 3,
            "mystery" => 4,
            other => panic!("unknown case: {other}"),
        };
        counts[kind] += 1;
        if let (Some(a), Some(b)) = (row.acting, row.incumbent) {
            pairs.insert((a, b));
        }
        let mut game = if let Some(decks) = row.decks {
            Game::new(decks.each_ref(), row.seed).unwrap()
        } else {
            Game::from_observation(row.initial.clone(), row.bags.clone().unwrap(), row.seed)
                .unwrap()
        };
        let name = row.name.unwrap_or_else(|| format!("seed {}", row.seed));
        assert_eq!(
            to_value(game.observation()).unwrap(),
            to_value(&row.initial).unwrap(),
            "{name}: initial"
        );
        for item in row.turns.unwrap_or_else(|| vec![row.turn.unwrap()]) {
            turns += 1;
            legal_actions += item.legal.len() / 5;
            let context = format!("{name}, turn {}", game.observation().move_count + 1);
            let legal = game.observation().legal_moves();
            assert_eq!(
                legal
                    .iter()
                    .copied()
                    .flat_map(Move::words)
                    .collect::<Vec<_>>(),
                item.legal,
                "{context}: legal moves and order"
            );
            assert!(
                legal
                    .iter()
                    .all(|&action| game.observation().validate_move(action).is_ok()),
                "{context}: enumerated illegal action"
            );
            if let Some(output) = &mut export {
                let group = usize::from(kind != 0);
                if samples[group] < 128 && (kind == 1 || turns % 13 == 0) {
                    let bags = row
                        .bags
                        .clone()
                        .unwrap_or_else(|| [vec![Ability::Plain; 3], vec![Ability::Plain; 3]]);
                    export_sdk_case(output, game.observation(), &item, bags, row.seed);
                    samples[group] += 1;
                }
            }
            let result = game
                .play(item.action, true)
                .unwrap_or_else(|error| panic!("{context}: {error}"));
            assert_eq!(
                to_value(game.observation()).unwrap(),
                to_value(&item.observation).unwrap(),
                "{context}: observation"
            );
            assert_eq!(result.ability, item.ability, "{context}: ability");
            assert_eq!(result.rolled, item.rolled, "{context}: mystery");
            assert_eq!(result.extra_turn, item.extra_turn, "{context}: extra turn");
            assert_eq!(result.last_move, item.last_move, "{context}: last move");
            assert_eq!(result.win_line, item.win_line, "{context}: winning line");
            let boards: Vec<_> = result.steps.iter().map(|stage| stage.board).collect();
            assert_eq!(
                to_value(&boards).unwrap(),
                to_value(&item.stages).unwrap(),
                "{context}: animation snapshots"
            );
            multi_stage += usize::from(boards.len() >= 2);
            max_stages = max_stages.max(boards.len());
            if kind == 4 {
                mysteries.insert(result.rolled.unwrap());
            }
        }
    }
    assert!(oracle.wait().unwrap().success());
    if let Some(mut output) = export {
        output.flush().unwrap();
    }
    assert_eq!(
        counts,
        if large {
            [2000, 44, 5476, 1369, 1024]
        } else {
            [64, 44, 0, 0, 0]
        }
    );
    if large {
        assert_eq!(pairs.len(), 37 * 37);
        assert_eq!(mysteries.len(), 34);
    }
    println!("{counts:?} (games, fixed, pair layouts, consecutive pairs, mystery); {turns} turns; {legal_actions} actions; {multi_stage} multi-stage turns (max {max_stages}); SDK samples {samples:?}");
}

#[test]
fn agrees_with_legacy_javascript() {
    compare(false);
}

#[test]
#[ignore = "large validation"]
fn agrees_with_legacy_javascript_at_scale() {
    compare(true);
}

#[test]
fn sniper_requires_a_target_when_one_is_available() {
    let black = Deck::from([("plain".into(), 2)]);
    let white = Deck::from([("sniper".into(), 1)]);
    let mut game = Game::new([&black, &white], 12).unwrap();
    let center = Move {
        slot: 0,
        x: 5,
        y: 5,
        target: None,
    };
    game.play(center, false).unwrap();
    let missing = Move { x: 6, ..center };
    let valid = Move {
        target: Some([5, 5]),
        ..missing
    };
    assert!(game.observation().validate_move(missing).is_err());
    assert!(game.observation().legal_moves().contains(&valid));
}
