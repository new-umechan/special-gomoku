mod effects;
mod sdk;
pub use sdk::{outcome_code, Batch, MoveWords, BOARD_WORDS, MOVE_WORDS};
#[cfg(feature = "c-api")]
mod c_api;
#[cfg(feature = "python")]
mod python;
mod random;
#[cfg(feature = "wasm")]
mod wasm;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use effects::{Effects, DIRS4, LINE_DIRS};
use random::Random;

pub const SIZE: usize = 11;
pub const RULES_VERSION: u32 = 8;
pub const DECK_POINTS: usize = 24;
pub const HAND_SIZE: usize = 3;
pub type Coord = [i16; 2];
pub type Board = [[Option<Stone>; SIZE]; SIZE];

macro_rules! abilities {
    ($($variant:ident = $cost:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        #[repr(u8)]
        pub enum Ability { $($variant),+ }

        impl Ability {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn cost(self) -> usize {
                match self { $(Self::$variant => $cost),+ }
            }

            pub fn id(self) -> &'static str {
                const NAMES: &[&str] = &[
                    "plain", "block", "joker", "push", "suck", "nuke", "timeBomb", "bomb",
                    "rowBomb", "colBomb", "diagBomb", "flag", "grow", "othello", "go", "chain",
                    "gravity", "antigravity", "spin", "spinBack", "cataclysm", "mystery",
                    "flipAround", "revolution", "swapHands", "fastForward", "warp", "sniper",
                    "clone", "cloneH", "cloneV", "wall", "takeover", "seal", "jam", "spy",
                    "mine", "weight", "shield",
                ];
                NAMES[self as usize]
            }
        }
    }
}

abilities! {
    Plain = 1, Block = 0, Joker = 2, Push = 2, Suck = 3, Nuke = 6, TimeBomb = 3,
    Bomb = 4, RowBomb = 3, ColBomb = 3, DiagBomb = 4, Flag = 3, Grow = 4, Othello = 5,
    Go = 2, Chain = 5, Gravity = 2, Antigravity = 2, Spin = 3, SpinBack = 3, Cataclysm = 5,
    Mystery = 2, FlipAround = 6, Revolution = 8, SwapHands = 3, FastForward = 2, Warp = 3,
    Sniper = 5, Clone = 3, CloneH = 3, CloneV = 3, Wall = 2, Takeover = 4, Seal = 3,
    Jam = 2, Spy = 3, Mine = 2, Weight = 2, Shield = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Color {
    #[serde(rename = "b")]
    Black,
    #[serde(rename = "w")]
    White,
}

impl Color {
    pub fn other(self) -> Self {
        match self {
            Self::Black => Self::White,
            Self::White => Self::Black,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Black => 0,
            Self::White => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stone {
    pub color: Option<Color>,
    pub ability: Ability,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuse: Option<i16>,
    #[serde(default)]
    pub placed_at: u16,
    #[serde(default, skip_serializing)]
    uid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub slot: usize,
    pub x: i16,
    pub y: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Coord>,
}

impl Move {
    fn coord(self) -> Coord {
        [self.x, self.y]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Line(Color),
    Flag(Color),
    Draw,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observation {
    pub board: Board,
    pub hands: [Vec<Ability>; 2],
    pub turn: Color,
    pub sealed: Option<Color>,
    pub chain_turn: Option<Color>,
    pub move_count: u16,
    pub outcome: Option<Outcome>,
}

pub type Deck = BTreeMap<String, u8>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleError(pub &'static str);

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for RuleError {}

pub fn validate_deck(deck: &Deck) -> Result<Vec<Ability>, RuleError> {
    let mut cards = Vec::new();
    let mut points = 0;
    for (id, &count) in deck {
        let ability = Ability::ALL
            .iter()
            .copied()
            .find(|a| a.id() == id && a.cost() > 0)
            .ok_or(RuleError("unknown deck ability"))?;
        if count == 0 || (ability != Ability::Plain && count > 3) {
            return Err(RuleError("invalid copy count"));
        }
        points += ability.cost() * usize::from(count);
        if points > DECK_POINTS {
            return Err(RuleError("deck exceeds 24 points"));
        }
        cards.extend(std::iter::repeat_n(ability, usize::from(count)));
    }
    if cards.is_empty() {
        return Err(RuleError("deck is empty"));
    }
    Ok(cards)
}

impl Observation {
    fn effective_ability(&self, slot: usize) -> Option<Ability> {
        let ability = *self.hands[self.turn.index()].get(slot)?;
        if self.chain_turn == Some(self.turn) && ability != Ability::Plain {
            return None;
        }
        Some(if self.sealed == Some(self.turn) {
            Ability::Plain
        } else {
            ability
        })
    }

    fn can_place(&self, ability: Ability, at: Coord) -> bool {
        if !inside(at) {
            return false;
        }
        match get(&self.board, at) {
            Some(stone) => {
                ability == Ability::Takeover
                    && stone.color == Some(self.turn.other())
                    && stone.ability != Ability::Shield
            }
            None if ability == Ability::Spy => {
                let enemy = self.turn.other();
                // Match the existing rule, which tests an ordinary enemy stone on this square.
                let mut board = self.board;
                set(
                    &mut board,
                    at,
                    Some(Stone {
                        color: Some(enemy),
                        ability: Ability::Plain,
                        owner: None,
                        age: None,
                        fuse: None,
                        placed_at: 0,
                        uid: 0,
                    }),
                );
                find_line(&board, enemy).is_none()
            }
            None => true,
        }
    }

    fn sniper_targets(&self) -> impl Iterator<Item = Coord> + '_ {
        coords().filter(|&at| get(&self.board, at).is_some_and(|s| s.ability != Ability::Shield))
    }

    pub fn validate_move(&self, action: Move) -> Result<Ability, RuleError> {
        if self.outcome.is_some() {
            return Err(RuleError("the game has ended"));
        }
        let ability = self
            .effective_ability(action.slot)
            .ok_or(RuleError("card cannot be played"))?;
        if !self.can_place(ability, action.coord()) {
            return Err(RuleError("illegal placement"));
        }
        match (ability, action.target) {
            (Ability::Sniper, Some(target)) if self.sniper_targets().any(|at| at == target) => {}
            (Ability::Sniper, None) if self.sniper_targets().next().is_none() => {}
            (Ability::Sniper, _) => return Err(RuleError("missing or invalid sniper target")),
            (_, Some(_)) => return Err(RuleError("this card does not take a target")),
            _ => {}
        }
        Ok(ability)
    }

    pub fn legal_moves_into(&self, moves: &mut Vec<Move>) {
        moves.clear();
        if self.outcome.is_some() {
            return;
        }
        for slot in 0..self.hands[self.turn.index()].len() {
            let Some(ability) = self.effective_ability(slot) else {
                continue;
            };
            for [x, y] in coords().filter(|&pos| self.can_place(ability, pos)) {
                let action = Move {
                    slot,
                    x,
                    y,
                    target: None,
                };
                if ability == Ability::Sniper && self.sniper_targets().next().is_some() {
                    moves.extend(self.sniper_targets().map(|target| Move {
                        target: Some(target),
                        ..action
                    }));
                } else {
                    moves.push(action);
                }
            }
        }
    }

    pub fn has_legal_move(&self) -> bool {
        self.outcome.is_none()
            && (0..self.hands[self.turn.index()].len())
                .filter_map(|slot| self.effective_ability(slot))
                .any(|ability| coords().any(|at| self.can_place(ability, at)))
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        self.legal_moves_into(&mut moves);
        moves
    }
}

#[derive(Debug, Clone)]
pub struct Game {
    position: Observation,
    bags: [Vec<Ability>; 2],
    bag_ids: [Vec<u32>; 2],
    hand_ids: [Vec<u32>; 2],
    random: Random,
    next_uid: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub kind: &'static str,
    pub x: i16,
    pub y: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_x: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_y: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Ability>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub last_move: Option<Coord>,
    pub board: Board,
    pub fx: Vec<Event>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnResult {
    pub ability: Ability,
    pub played: Ability,
    pub rolled: Option<Ability>,
    pub extra_turn: bool,
    pub last_move: Option<Coord>,
    pub win_line: Option<Vec<Coord>>,
    pub outcome: Option<Outcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Board>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Stage>,
}

impl Game {
    pub fn new(decks: [&Deck; 2], seed: u32) -> Result<Self, RuleError> {
        Self::start(decks, Random::legacy(seed))
    }

    pub fn new_competitive(decks: [&Deck; 2], seed: [u8; 32]) -> Result<Self, RuleError> {
        Self::start(decks, Random::secret(seed))
    }

    fn start(decks: [&Deck; 2], mut random: Random) -> Result<Self, RuleError> {
        let mut bags = [validate_deck(decks[0])?, validate_deck(decks[1])?];
        let mut next_card = 1;
        let mut bag_ids = bags.each_ref().map(|bag| {
            let start = next_card;
            next_card += bag.len() as u32;
            (start..next_card).collect::<Vec<_>>()
        });
        for (bag, ids) in bags.iter_mut().zip(&mut bag_ids) {
            for i in (1..bag.len()).rev() {
                let index = random.index(i + 1);
                bag.swap(i, index);
                ids.swap(i, index);
            }
        }
        let mut game = Self {
            position: Observation {
                board: [[None; SIZE]; SIZE],
                hands: [Vec::new(), Vec::new()],
                turn: Color::Black,
                sealed: None,
                chain_turn: None,
                move_count: 0,
                outcome: None,
            },
            bags,
            bag_ids,
            hand_ids: [Vec::new(), Vec::new()],
            random,
            next_uid: 0,
        };
        game.refill(Color::Black);
        game.refill(Color::White);
        Ok(game)
    }

    /// Each bag is supplied in draw order. The first element is the next card.
    pub fn from_observation(
        mut position: Observation,
        mut remaining_bags: [Vec<Ability>; 2],
        seed: u32,
    ) -> Result<Self, RuleError> {
        for (bag, hand) in remaining_bags.iter_mut().zip(&position.hands) {
            if hand.len() > HAND_SIZE
                || hand.len() + bag.len() > DECK_POINTS
                || hand.iter().chain(bag.iter()).any(|a| *a == Ability::Block)
            {
                return Err(RuleError("invalid simulated hand or bag"));
            }
            bag.reverse();
        }
        let mut next_uid = 0;
        for stone in position.board.iter_mut().flatten().flatten() {
            next_uid += 1;
            stone.uid = next_uid;
        }
        let mut next_card = 1;
        let mut assign_ids = |cards: &Vec<Ability>| {
            let start = next_card;
            next_card += cards.len() as u32;
            (start..next_card).collect::<Vec<_>>()
        };
        let hand_ids = position.hands.each_ref().map(&mut assign_ids);
        let bag_ids = remaining_bags.each_ref().map(assign_ids);
        Ok(Self {
            position,
            bags: remaining_bags,
            bag_ids,
            hand_ids,
            random: Random::legacy(seed),
            next_uid,
        })
    }

    pub fn observation(&self) -> &Observation {
        &self.position
    }

    #[cfg(feature = "wasm")]
    fn browser_players(&self) -> [serde_json::Value; 2] {
        use serde_json::json;
        let cards = |list: &[Ability], ids: &[u32]| {
            list.iter()
                .zip(ids)
                .map(|(&ability, &id)| json!({ "id": id, "ability": ability }))
                .collect::<Vec<_>>()
        };
        [Color::Black, Color::White].map(|color| {
            let i = color.index();
            json!({ "color": color, "hand": cards(&self.position.hands[i], &self.hand_ids[i]),
                "bag": cards(&self.bags[i], &self.bag_ids[i]) })
        })
    }

    fn remaining(&self, color: Color) -> usize {
        self.position.hands[color.index()].len() + self.bags[color.index()].len()
    }

    fn refill(&mut self, color: Color) {
        let i = color.index();
        while self.position.hands[i].len() < HAND_SIZE {
            let Some(card) = self.bags[i].pop() else {
                break;
            };
            self.position.hands[i].push(card);
            self.hand_ids[i].push(self.bag_ids[i].pop().expect("card IDs follow the bag"));
        }
    }

    pub fn play(&mut self, action: Move, record_stages: bool) -> Result<TurnResult, RuleError> {
        self.play_inner(action, record_stages, false)
    }

    fn play_inner(
        &mut self,
        action: Move,
        record_stages: bool,
        plain_mystery: bool,
    ) -> Result<TurnResult, RuleError> {
        let played = self.position.validate_move(action)?;
        let color = self.position.turn;
        let enemy = color.other();
        self.position.hands[color.index()].remove(action.slot);
        self.hand_ids[color.index()].remove(action.slot);
        if self.position.sealed == Some(color) {
            self.position.sealed = None;
        }
        self.position.move_count = self.position.move_count.saturating_add(1);
        let rolled = (played == Ability::Mystery).then(|| {
            if plain_mystery {
                return Ability::Plain;
            }
            let pool: Vec<_> = Ability::ALL
                .iter()
                .copied()
                .filter(|a| {
                    !matches!(
                        a,
                        Ability::Plain
                            | Ability::Block
                            | Ability::Mystery
                            | Ability::Sniper
                            | Ability::Spy
                    )
                })
                .collect();
            pool[self.random.index(pool.len())]
        });
        let ability = rolled.unwrap_or(played);
        if ability == Ability::Seal {
            self.position.sealed = Some(enemy);
        }
        if ability == Ability::SwapHands {
            self.position.hands.swap(0, 1);
            self.hand_ids.swap(0, 1);
        }

        let resolved = Effects::new(self, record_stages).resolve(action, color, ability);
        self.refill(color);
        if ability == Ability::SwapHands {
            self.refill(enemy);
        }

        let mut win_line = None;
        for candidate in [color, enemy] {
            let board = &self.position.board;
            let line = find_line(board, candidate);
            let is_line = line.is_some();
            if let Some(cells) = line.or_else(|| flag_line(board, candidate)) {
                let winner = cells
                    .iter()
                    .filter_map(|&at| get(board, at))
                    .find_map(|stone| {
                        (stone.ability == Ability::Spy)
                            .then_some(stone.owner)
                            .flatten()
                            .filter(|&owner| owner != candidate)
                    })
                    .unwrap_or(candidate);
                self.position.outcome = Some(if is_line {
                    Outcome::Line(winner)
                } else {
                    Outcome::Flag(winner)
                });
                win_line = Some(cells);
                break;
            }
        }

        let mut extra_turn = false;
        if self.position.outcome.is_none() {
            extra_turn = ability == Ability::Chain
                && self.position.hands[color.index()].contains(&Ability::Plain);
            self.position.chain_turn = extra_turn.then_some(color);
            let mut next = if extra_turn { color } else { enemy };
            if self.remaining(next) == 0 {
                next = next.other();
            }
            if self.remaining(next) == 0
                || self.position.board.iter().flatten().all(Option::is_some)
            {
                self.position.outcome = Some(Outcome::Draw);
                extra_turn = false;
            } else {
                self.position.turn = next;
            }
        }

        Ok(TurnResult {
            ability,
            played,
            rolled,
            extra_turn,
            last_move: resolved.last_move,
            win_line,
            outcome: self.position.outcome,
            before: resolved.before,
            steps: resolved.steps,
        })
    }
}

fn add(at: Coord, dir: Coord) -> Coord {
    [at[0] + dir[0], at[1] + dir[1]]
}

fn offset(at: Coord, dir: Coord, scale: i16) -> Coord {
    add(at, [dir[0] * scale, dir[1] * scale])
}

fn inside([x, y]: Coord) -> bool {
    (0..SIZE as i16).contains(&x) && (0..SIZE as i16).contains(&y)
}

fn coords() -> impl Iterator<Item = Coord> {
    (0..SIZE as i16).flat_map(|y| (0..SIZE as i16).map(move |x| [x, y]))
}

fn get(board: &Board, [x, y]: Coord) -> Option<Stone> {
    board.get(y as usize)?.get(x as usize).copied().flatten()
}

fn set(board: &mut Board, [x, y]: Coord, stone: Option<Stone>) {
    board[y as usize][x as usize] = stone;
}

fn find_line(board: &Board, color: Color) -> Option<Vec<Coord>> {
    let counts =
        |at| get(board, at).is_some_and(|s| s.color == Some(color) || s.ability == Ability::Joker);
    for direction in LINE_DIRS {
        for start in coords().filter(|&at| counts(at) && !counts(offset(at, direction, -1))) {
            let mut cursor = start;
            let mut length = 0;
            let mut own = false;
            while counts(cursor) {
                own |= get(board, cursor).and_then(|s| s.color) == Some(color);
                length += 1;
                cursor = add(cursor, direction);
            }
            if length >= 5 && own {
                return Some((0..length).map(|n| offset(start, direction, n)).collect());
            }
        }
    }
    None
}

fn flag_line(board: &Board, color: Color) -> Option<Vec<Coord>> {
    let own = |at| get(board, at).and_then(|s| s.color) == Some(color);
    for at in
        coords().filter(|&at| own(at) && get(board, at).is_some_and(|s| s.ability == Ability::Flag))
    {
        if DIRS4.iter().all(|&dir| own(add(at, dir))) {
            return Some(
                std::iter::once(at)
                    .chain(DIRS4.map(|dir| add(at, dir)))
                    .collect(),
            );
        }
    }
    None
}
