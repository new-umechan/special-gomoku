use crate::{random::Random, Color, Game, Move, Observation, Outcome, RuleError, SIZE};

pub const MOVE_WORDS: usize = 5;
pub const BOARD_WORDS: usize = SIZE * SIZE * 5 + 12;
pub type MoveWords = [i16; MOVE_WORDS];

impl Move {
    pub fn from_words([slot, x, y, tx, ty]: MoveWords) -> Result<Self, RuleError> {
        if slot < 0 || (tx == -1) != (ty == -1) {
            return Err(RuleError("invalid packed move"));
        }
        Ok(Self {
            slot: slot as usize,
            x,
            y,
            target: (tx != -1).then_some([tx, ty]),
        })
    }

    pub fn words(self) -> MoveWords {
        let [tx, ty] = self.target.unwrap_or([-1, -1]);
        [self.slot as i16, self.x, self.y, tx, ty]
    }
}

pub fn outcome_code(outcome: Option<Outcome>) -> i16 {
    match outcome {
        None => 0,
        Some(Outcome::Line(Color::Black)) => 1,
        Some(Outcome::Line(Color::White)) => 2,
        Some(Outcome::Flag(Color::Black)) => 3,
        Some(Outcome::Flag(Color::White)) => 4,
        Some(Outcome::Draw) => 5,
    }
}

impl Observation {
    pub fn words(&self) -> [i16; BOARD_WORDS] {
        let mut result = [0; BOARD_WORDS];
        let color = |c| match c {
            None => -1,
            Some(Color::Black) => 0,
            Some(Color::White) => 1,
        };
        for (out, stone) in result.chunks_exact_mut(5).zip(self.board.iter().flatten()) {
            let Some(s) = stone else {
                out[0] = -1;
                continue;
            };
            out.copy_from_slice(&[
                s.ability as i16,
                color(s.color),
                color(s.owner),
                s.age.map_or(-1, |age| age as i16),
                s.fuse.unwrap_or(-1),
            ]);
        }
        let start = SIZE * SIZE * 5;
        result[start..start + 6].copy_from_slice(&[
            color(Some(self.turn)),
            color(self.sealed),
            color(self.chain_turn),
            self.move_count as i16,
            outcome_code(self.outcome),
            0,
        ]);
        for (out, hand) in result[start + 6..].chunks_exact_mut(3).zip(&self.hands) {
            out.fill(-1);
            for (entry, &ability) in out.iter_mut().zip(hand) {
                *entry = ability as i16;
            }
        }
        result
    }

    pub fn legal_move_words(&self) -> Vec<i16> {
        self.legal_moves()
            .into_iter()
            .flat_map(Move::words)
            .collect()
    }
}

impl Game {
    /// Run independent uniform-random playouts without modifying the starting game.
    /// -1 denotes a rollout that did not reach a terminal state.
    pub fn rollouts(&self, seeds: &[u32], max_steps: u16) -> Vec<i16> {
        let mut moves = Vec::new();
        seeds
            .iter()
            .map(|&seed| {
                let mut game = self.clone();
                game.random = Random::legacy(seed);
                let mut choice = Random::legacy(seed ^ 0xAF691DF3);
                for _ in 0..max_steps {
                    game.observation().legal_moves_into(&mut moves);
                    if moves.is_empty() {
                        break;
                    }
                    let action = moves[choice.index(moves.len())];
                    if game.play(action, false).is_err() {
                        break;
                    }
                }
                match outcome_code(game.observation().outcome) {
                    0 => -1,
                    code => code,
                }
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Batch {
    games: Vec<Game>,
}

impl Batch {
    pub fn push(&mut self, game: Game) {
        self.games.push(game);
    }

    pub fn observations(&self) -> Vec<i16> {
        self.games
            .iter()
            .flat_map(|game| game.observation().words())
            .collect()
    }

    /// Each game advances independently. -1 denotes an illegal action.
    pub fn step(&mut self, words: &[i16]) -> Result<Vec<i16>, RuleError> {
        if words.len() != self.games.len() * MOVE_WORDS {
            return Err(RuleError("expected one packed action per game"));
        }
        Ok(self
            .games
            .iter_mut()
            .zip(words.chunks_exact(MOVE_WORDS))
            .map(|(game, action)| {
                Move::from_words(action.try_into().expect("fixed action width"))
                    .and_then(|action| game.play(action, false))
                    .map_or(-1, |result| outcome_code(result.outcome))
            })
            .collect())
    }
}

#[cfg(any(feature = "wasm", feature = "python", feature = "c-api"))]
pub(crate) fn create_game(input: &str, seed: u32) -> Result<Game, String> {
    use crate::{Ability, Deck};
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StartingPoint {
        New {
            decks: [Deck; 2],
        },
        Position {
            position: Box<Observation>,
            bags: [Vec<Ability>; 2],
        },
    }

    match serde_json::from_str(input).map_err(|e| e.to_string())? {
        StartingPoint::New {
            decks: [black, white],
        } => Game::new([&black, &white], seed),
        StartingPoint::Position { position, bags } => Game::from_observation(*position, bags, seed),
    }
    .map_err(|e| e.to_string())
}
