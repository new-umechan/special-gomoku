use std::{
    ffi::{c_char, CStr},
    ptr, slice,
};

use crate::{
    outcome_code, sdk::create_game, Batch, Game, Move, Observation, MOVE_WORDS, RULES_VERSION,
};

#[no_mangle]
pub extern "C" fn sg_rules_version() -> u32 {
    RULES_VERSION
}

// All pointer functions follow the contracts in include/special_gomoku.h.
#[no_mangle]
pub unsafe extern "C" fn sg_new(input: *const c_char, seed: u32) -> *mut Game {
    if input.is_null() {
        return ptr::null_mut();
    }
    CStr::from_ptr(input)
        .to_str()
        .ok()
        .and_then(|text| create_game(text, seed).ok())
        .map_or(ptr::null_mut(), |game| Box::into_raw(Box::new(game)))
}

#[no_mangle]
pub unsafe extern "C" fn sg_clone(game: *const Game) -> *mut Game {
    game.as_ref().map_or(ptr::null_mut(), |game| {
        Box::into_raw(Box::new(game.clone()))
    })
}

#[no_mangle]
pub unsafe extern "C" fn sg_free(game: *mut Game) {
    if !game.is_null() {
        drop(Box::from_raw(game));
    }
}

unsafe fn write_words(output: *mut i16, capacity: usize, words: &[i16]) -> usize {
    if !output.is_null() && capacity >= words.len() && !words.is_empty() {
        ptr::copy_nonoverlapping(words.as_ptr(), output, words.len());
    }
    words.len()
}

#[no_mangle]
pub unsafe extern "C" fn sg_board(game: *const Game, output: *mut i16, capacity: usize) -> usize {
    game.as_ref().map_or(0, |game| {
        write_words(output, capacity, &game.observation().words())
    })
}

#[no_mangle]
pub unsafe extern "C" fn sg_legal_moves(
    game: *const Game,
    output: *mut i16,
    capacity: usize,
) -> usize {
    game.as_ref().map_or(0, |game| {
        write_words(output, capacity, &game.observation().legal_move_words())
    })
}

#[no_mangle]
pub unsafe extern "C" fn sg_observation_legal_moves(
    input: *const c_char,
    output: *mut i16,
    capacity: usize,
) -> usize {
    if input.is_null() {
        return usize::MAX;
    }
    let Ok(position) = serde_json::from_slice::<Observation>(CStr::from_ptr(input).to_bytes())
    else {
        return usize::MAX;
    };
    write_words(output, capacity, &position.legal_move_words())
}

#[no_mangle]
pub unsafe extern "C" fn sg_step(game: *mut Game, action: *const i16) -> i16 {
    let Some(game) = game.as_mut().filter(|_| !action.is_null()) else {
        return -1;
    };
    Move::from_words(
        slice::from_raw_parts(action, MOVE_WORDS)
            .try_into()
            .expect("fixed action width"),
    )
    .and_then(|action| game.play(action, false))
    .map_or(-1, |result| outcome_code(result.outcome))
}

#[no_mangle]
pub unsafe extern "C" fn sg_rollouts(
    game: *const Game,
    seeds: *const u32,
    count: usize,
    steps: u16,
    output: *mut i16,
) -> usize {
    let Some(game) = game
        .as_ref()
        .filter(|_| !seeds.is_null() && !output.is_null())
    else {
        return 0;
    };
    write_words(
        output,
        count,
        &game.rollouts(slice::from_raw_parts(seeds, count), steps),
    )
}

#[no_mangle]
pub extern "C" fn sg_batch_new() -> *mut Batch {
    Box::into_raw(Box::new(Batch::default()))
}

#[no_mangle]
pub unsafe extern "C" fn sg_batch_free(batch: *mut Batch) {
    if !batch.is_null() {
        drop(Box::from_raw(batch));
    }
}

#[no_mangle]
pub unsafe extern "C" fn sg_batch_push(batch: *mut Batch, game: *const Game) -> bool {
    if let (Some(batch), Some(game)) = (batch.as_mut(), game.as_ref()) {
        batch.push(game.clone());
        true
    } else {
        false
    }
}

#[no_mangle]
pub unsafe extern "C" fn sg_batch_boards(
    batch: *const Batch,
    output: *mut i16,
    capacity: usize,
) -> usize {
    batch.as_ref().map_or(0, |batch| {
        write_words(output, capacity, &batch.observations())
    })
}

#[no_mangle]
pub unsafe extern "C" fn sg_batch_step(
    batch: *mut Batch,
    actions: *const i16,
    count: usize,
    output: *mut i16,
) -> bool {
    let Some(batch) = batch
        .as_mut()
        .filter(|_| !actions.is_null() && !output.is_null())
    else {
        return false;
    };
    let Some(length) = count.checked_mul(MOVE_WORDS) else {
        return false;
    };
    if let Ok(results) = batch.step(slice::from_raw_parts(actions, length)) {
        write_words(output, count, &results);
        true
    } else {
        false
    }
}
