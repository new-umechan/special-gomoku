use wasm_bindgen::prelude::*;

use crate::{outcome_code, sdk::create_game, Batch, Game, Move, Observation, RULES_VERSION};

fn error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
pub fn rules_version() -> u32 {
    RULES_VERSION
}

#[wasm_bindgen]
pub fn browser_ability_order() -> String {
    crate::Ability::ALL
        .iter()
        .map(|a| a.id())
        .collect::<Vec<_>>()
        .join(",")
}

#[wasm_bindgen]
pub fn legal_moves(observation: &str) -> Result<Vec<i16>, JsError> {
    let position: Observation = serde_json::from_str(observation).map_err(error)?;
    Ok(position.legal_move_words())
}

#[wasm_bindgen]
pub fn preview_placement(input: &str, seed: u32) -> Result<String, JsError> {
    use crate::{effects::Effects, Ability, Board, Color, Coord};
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Preview {
        board: Board,
        color: Color,
        ability: Ability,
        x: i16,
        y: i16,
        target: Option<Coord>,
        move_count: u16,
    }

    let Preview {
        board,
        color,
        ability,
        x,
        y,
        target,
        move_count,
    } = serde_json::from_str(input).map_err(error)?;
    if !crate::inside([x, y]) {
        return Err(error("invalid preview coordinates"));
    }
    let position = Observation {
        board,
        hands: [Vec::new(), Vec::new()],
        turn: color,
        sealed: None,
        chain_turn: None,
        move_count,
        outcome: None,
    };
    let mut game =
        Game::from_observation(position, [Vec::new(), Vec::new()], seed).map_err(error)?;
    let resolved = Effects::new(&mut game, true).resolve(
        Move {
            slot: 0,
            x,
            y,
            target,
        },
        color,
        ability,
    );
    serde_json::to_string(&(game.observation().board, resolved.before, resolved.steps))
        .map_err(error)
}

#[wasm_bindgen]
#[derive(Clone)]
pub struct Simulation(Game);

#[wasm_bindgen]
impl Simulation {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &str, seed: u32) -> Result<Simulation, JsError> {
        create_game(input, seed).map(Simulation).map_err(error)
    }

    pub fn duplicate(&self) -> Simulation {
        self.clone()
    }

    pub fn board_words(&self) -> Vec<i16> {
        self.0.observation().words().to_vec()
    }

    pub fn legal_move_words(&self) -> Vec<i16> {
        self.0.observation().legal_move_words()
    }

    pub fn step(&mut self, words: &[i16]) -> Result<i16, JsError> {
        let action = Move::from_words(words.try_into().map_err(error)?).map_err(error)?;
        self.0
            .play(action, false)
            .map(|res| outcome_code(res.outcome))
            .map_err(error)
    }

    pub fn rollouts(&self, seeds: &[u32], max_steps: u16) -> Vec<i16> {
        self.0.rollouts(seeds, max_steps)
    }

    pub fn observation(&self) -> Result<String, JsError> {
        serde_json::to_string(self.0.observation()).map_err(error)
    }

    pub fn browser_trial_step(
        &mut self,
        slot: usize,
        x: i16,
        y: i16,
        tx: i16,
        ty: i16,
    ) -> Vec<i16> {
        let target = (tx != -1 || ty != -1).then_some([tx, ty]);
        let action = Move { slot, x, y, target };
        if self.0.play_inner(action, false, true).is_err() {
            return Vec::new();
        }
        self.board_words()
    }

    pub fn browser_frame(&self) -> Result<String, JsError> {
        serde_json::to_string(&(self.0.observation(), self.0.browser_players())).map_err(error)
    }

    pub fn browser_play(&mut self, action: &str, trial: bool) -> Result<String, JsError> {
        let action = serde_json::from_str(action).map_err(error)?;
        let result = self.0.play_inner(action, !trial, trial).map_err(error)?;
        serde_json::to_string(&result).map_err(error)
    }
}

#[wasm_bindgen]
#[derive(Default)]
pub struct Simulations(Batch);

#[wasm_bindgen]
impl Simulations {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Simulations {
        Self::default()
    }

    pub fn push(&mut self, game: &Simulation) {
        self.0.push(game.0.clone());
    }

    pub fn observations(&self) -> Vec<i16> {
        self.0.observations()
    }

    pub fn step(&mut self, words: &[i16]) -> Result<Vec<i16>, JsError> {
        self.0.step(words).map_err(error)
    }
}
