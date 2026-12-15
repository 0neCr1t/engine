#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::engine::evaluate::evaluate;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::PokemonVolatileStatus;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{ActiveSlot, PokemonIndex, PokemonMoveIndex, PokemonStatus, Side, State};

fn make_side(names: [PokemonName; 4], speeds: [i16; 4]) -> Side {
    let mut side = Side::default();
    side.active_index = PokemonIndex::P0;
    side.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..ActiveSlot::default()
    });
    for (idx, (id, speed)) in [
        PokemonIndex::P0,
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
    ]
    .iter()
    .zip(names.iter().zip(speeds.iter()))
    {
        let p = &mut side.pokemon[*idx];
        p.id = *id;
        p.level = 50;
        p.hp = 160;
        p.maxhp = 160;
        p.attack = 120;
        p.defense = 100;
        p.special_attack = 120;
        p.special_defense = 100;
        p.speed = *speed;
        p.item = Items::SITRUSBERRY;
        p.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        p.replace_move(PokemonMoveIndex::M1, Choices::PROTECT);
    }
    for idx in [PokemonIndex::P4, PokemonIndex::P5] {
        side.pokemon[idx].hp = 0;
    }
    side
}

fn base_doubles_state() -> State {
    let mut state = State::default();
    state.side_one = make_side(
        [
            PokemonName::INCINEROAR,
            PokemonName::RILLABOOM,
            PokemonName::GARCHOMP,
            PokemonName::WHIMSICOTT,
        ],
        [80, 105, 169, 184],
    );
    state.side_two = make_side(
        [
            PokemonName::CHARIZARD,
            PokemonName::METAGROSS,
            PokemonName::DRAGONITE,
            PokemonName::GENGAR,
        ],
        [167, 122, 132, 178],
    );
    state
}

fn swap_sides(state: &State) -> State {
    let mut swapped = state.clone();
    std::mem::swap(&mut swapped.side_one, &mut swapped.side_two);
    swapped
}

#[test]
fn test_eval_symmetry_on_side_swap() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[PokemonIndex::P0].hp = 110;
    state.side_one.pokemon[PokemonIndex::P1].hp = 75;
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::PARALYZE;
    state.side_one.attack_boost = 2;
    state.side_one.slot_b.as_mut().unwrap().special_attack_boost = -1;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.side_conditions.tailwind = 3;
    state.side_one.side_conditions.reflect = 4;

    state.side_two.pokemon[PokemonIndex::P0].hp = 140;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    state.side_two.pokemon[PokemonIndex::P2].status = PokemonStatus::BURN;
    state.side_two.speed_boost = 1;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);
    state.side_two.side_conditions.light_screen = 2;

    let forward = evaluate(&state);
    let reversed = evaluate(&swap_sides(&state));
    assert!(
        (forward + reversed).abs() < 1e-4,
        "forward={} reversed={}",
        forward,
        reversed
    );

    state.trick_room.active = true;
    state.trick_room.turns_remaining = 4;
    let tr_forward = evaluate(&state);
    let tr_reversed = evaluate(&swap_sides(&state));
    assert!(
        (tr_forward + tr_reversed).abs() < 1e-4,
        "tr_forward={} tr_reversed={}",
        tr_forward,
        tr_reversed
    );
}

#[test]
fn test_eval_slot_swap_invariance() {
    let mut state = base_doubles_state();
    state.side_one.attack_boost = 2;
    state.side_one.slot_b.as_mut().unwrap().speed_boost = -1;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 3;

    let canonical = evaluate(&state);
    state.side_one.swap_slots();
    let swapped = evaluate(&state);
    state.side_one.swap_slots();
    assert!(
        (canonical - swapped).abs() < 1e-4,
        "canonical={} swapped={}",
        canonical,
        swapped
    );
}

#[test]
fn test_eval_monotonic_with_slot_b_hp() {
    let mut state = base_doubles_state();
    let mut prev = f32::NEG_INFINITY;
    for hp in [0, 1, 40, 80, 120, 160] {
        state.side_one.pokemon[PokemonIndex::P1].hp = hp;
        let score = evaluate(&state);
        assert!(
            score > prev,
            "hp={} score={} not > prev={}",
            hp,
            score,
            prev
        );
        prev = score;
    }

    let mut state = base_doubles_state();
    let mut prev = f32::INFINITY;
    for hp in [0, 1, 40, 80, 120, 160] {
        state.side_two.pokemon[PokemonIndex::P1].hp = hp;
        let score = evaluate(&state);
        assert!(
            score < prev,
            "s2 hp={} score={} not < prev={}",
            hp,
            score,
            prev
        );
        prev = score;
    }
}

#[test]
fn test_eval_monotonic_with_slot_b_boosts() {
    for stat_idx in 0..5 {
        let mut state = base_doubles_state();
        let mut prev = f32::NEG_INFINITY;
        for boost in -6..=6i8 {
            let slot = state.side_one.slot_b.as_mut().unwrap();
            match stat_idx {
                0 => slot.attack_boost = boost,
                1 => slot.defense_boost = boost,
                2 => slot.special_attack_boost = boost,
                3 => slot.special_defense_boost = boost,
                _ => slot.speed_boost = boost,
            }
            let score = evaluate(&state);
            assert!(
                score > prev,
                "stat={} boost={} score={} not > prev={}",
                stat_idx,
                boost,
                score,
                prev
            );
            prev = score;
        }
    }
}

#[test]
fn test_eval_slot_b_status_and_volatiles() {
    let base = base_doubles_state();
    let base_score = evaluate(&base);

    for status in [
        PokemonStatus::BURN,
        PokemonStatus::FREEZE,
        PokemonStatus::SLEEP,
        PokemonStatus::PARALYZE,
        PokemonStatus::TOXIC,
        PokemonStatus::POISON,
    ] {
        let mut s = base.clone();
        s.side_one.pokemon[PokemonIndex::P1].status = status;
        assert!(
            evaluate(&s) < base_score,
            "status {:?} should lower slot 1 score",
            status
        );
    }

    let mut sub = base.clone();
    sub.side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    assert!(evaluate(&sub) > base_score);

    for vol in [
        PokemonVolatileStatus::LEECHSEED,
        PokemonVolatileStatus::CONFUSION,
    ] {
        let mut s = base.clone();
        s.side_one
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(vol);
        assert!(
            evaluate(&s) < base_score,
            "volatile {:?} should lower slot 1 score",
            vol
        );
    }
}

#[test]
fn test_eval_empty_slot_ignores_boosts_and_volatiles() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    let empty_slot_b = evaluate(&state);
    {
        let slot = state.side_one.slot_b.as_mut().unwrap();
        slot.attack_boost = 6;
        slot.speed_boost = 6;
        slot.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
    }
    assert_eq!(empty_slot_b, evaluate(&state));

    let mut state0 = base_doubles_state();
    state0.side_one.pokemon[PokemonIndex::P0].hp = 0;
    let empty_slot_0 = evaluate(&state0);
    state0.side_one.attack_boost = 6;
    state0
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    assert_eq!(empty_slot_0, evaluate(&state0));
}

#[test]
fn test_eval_doubles_tailwind_and_trick_room() {
    let mut doubles = base_doubles_state();
    let mut singles = doubles.clone();
    singles.side_one.slot_b = None;
    singles.side_two.slot_b = None;

    let base_doubles = evaluate(&doubles);
    let base_singles = evaluate(&singles);
    assert_eq!(base_doubles, base_singles);

    doubles.side_one.side_conditions.tailwind = 4;
    singles.side_one.side_conditions.tailwind = 4;
    let tw_doubles_gain = evaluate(&doubles) - base_doubles;
    let tw_singles_gain = evaluate(&singles) - base_singles;
    assert!(
        tw_doubles_gain > tw_singles_gain,
        "doubles tailwind gain {} should exceed singles {}",
        tw_doubles_gain,
        tw_singles_gain
    );

    let mut tr = base_doubles_state();
    tr.side_one.pokemon[PokemonIndex::P0].speed = 40;
    tr.side_one.pokemon[PokemonIndex::P1].speed = 60;
    tr.side_two.pokemon[PokemonIndex::P0].speed = 160;
    tr.side_two.pokemon[PokemonIndex::P1].speed = 180;
    let no_tr = evaluate(&tr);

    tr.trick_room.active = true;
    tr.trick_room.turns_remaining = 4;
    let with_tr = evaluate(&tr);
    assert!(
        with_tr > no_tr,
        "slower side_one should benefit from Trick Room: {} vs {}",
        with_tr,
        no_tr
    );

    // Tailwind under Trick Room reduces advantage rather than adding to it.
    let mut tr_tw = tr.clone();
    tr_tw.side_one.side_conditions.tailwind = 3;
    assert!(evaluate(&tr_tw) < with_tr);

    // Legacy singles ignores Trick Room in evaluate().
    let mut singles_tr = tr.clone();
    singles_tr.side_one.slot_b = None;
    singles_tr.side_two.slot_b = None;
    let mut singles_no_tr = singles_tr.clone();
    singles_no_tr.trick_room.active = false;
    singles_no_tr.trick_room.turns_remaining = 0;
    assert_eq!(evaluate(&singles_tr), evaluate(&singles_no_tr));
}
