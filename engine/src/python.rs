use pyo3::{exceptions::PyValueError, prelude::*};

use crate::{
    outcome_code, sdk::create_game, Batch, Game, Move, MoveWords, Observation, BOARD_WORDS,
    MOVE_WORDS, RULES_VERSION,
};

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

#[pyfunction]
fn legal_moves(observation: &str) -> PyResult<Vec<i16>> {
    let position: Observation = serde_json::from_str(observation).map_err(error)?;
    Ok(position.legal_move_words())
}

#[pyclass]
#[derive(Clone)]
struct Simulation(Game);

#[pymethods]
impl Simulation {
    #[new]
    fn new(input: &str, seed: u32) -> PyResult<Self> {
        create_game(input, seed).map(Self).map_err(error)
    }

    fn duplicate(&self) -> Self {
        self.clone()
    }

    fn observation(&self) -> PyResult<String> {
        serde_json::to_string(self.0.observation()).map_err(error)
    }

    fn board_words(&self) -> Vec<i16> {
        self.0.observation().words().to_vec()
    }

    fn legal_move_words(&self) -> Vec<i16> {
        self.0.observation().legal_move_words()
    }

    fn step(&mut self, words: MoveWords) -> PyResult<i16> {
        let action = Move::from_words(words).map_err(error)?;
        self.0
            .play(action, false)
            .map(|res| outcome_code(res.outcome))
            .map_err(error)
    }

    fn rollouts(&self, py: Python<'_>, seeds: Vec<u32>, max_steps: u16) -> Vec<i16> {
        py.detach(|| self.0.rollouts(&seeds, max_steps))
    }
}

#[pyclass]
#[derive(Default)]
struct Simulations(Batch);

#[pymethods]
impl Simulations {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn push(&mut self, game: &Simulation) {
        self.0.push(game.0.clone());
    }

    fn observations(&self) -> Vec<i16> {
        self.0.observations()
    }

    fn step(&mut self, py: Python<'_>, moves: Vec<i16>) -> PyResult<Vec<i16>> {
        py.detach(|| self.0.step(&moves)).map_err(error)
    }
}

#[pymodule]
fn special_gomoku_engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("RULES_VERSION", RULES_VERSION)?;
    module.add("BOARD_WORDS", BOARD_WORDS)?;
    module.add("MOVE_WORDS", MOVE_WORDS)?;
    module.add_class::<Simulation>()?;
    module.add_class::<Simulations>()?;
    module.add_function(wrap_pyfunction!(legal_moves, module)?)?;
    Ok(())
}
