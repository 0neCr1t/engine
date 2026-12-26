#![cfg(any(feature = "champions", feature = "gen9"))]

#[cfg(feature = "champions")]
use poke_engine::choices::MoveTarget;
use poke_engine::choices::{Choices, MOVES};

#[cfg(feature = "champions")]
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
#[cfg(feature = "champions")]
use poke_engine::engine::state::MoveChoice;
#[cfg(feature = "champions")]
use poke_engine::instruction::Instruction;
#[cfg(feature = "champions")]
use poke_engine::state::{PokemonMoveIndex, SideReference, State};

#[cfg(feature = "champions")]
#[test]
fn champions_move_data_matches_pinned_values() {
    // Pokemon Showdown 7aa073f, data/mods/champions/moves.ts and base moves.
    for (id, power, accuracy) in [
        (Choices::CRABHAMMER, 100.0, 95.0),
        (Choices::DRAGONHAMMER, 100.0, 100.0),
        (Choices::SYRUPBOMB, 60.0, 90.0),
        (Choices::MAKEITRAIN, 120.0, 95.0),
    ] {
        let choice = &MOVES[&id];
        assert_eq!(
            (choice.base_power, choice.accuracy),
            (power, accuracy),
            "{:?}",
            id
        );
    }
    let boost = MOVES[&Choices::MAKEITRAIN].boost.as_ref().unwrap();
    assert_eq!(boost.target, MoveTarget::User);
    assert_eq!(boost.boosts.special_attack, -2);
}

#[cfg(feature = "champions")]
#[test]
fn make_it_rain_hits_and_drops_special_attack() {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::MAKEITRAIN);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let before = format!("{:?}", state);
    let action = MoveChoice::Move(PokemonMoveIndex::M0);
    let branches = generate_instructions_from_move_pair(&mut state, &action, &action, false);
    assert_eq!(format!("{:?}", state), before);
    let mut hit = 0.0;
    let mut miss = 0.0;
    for branch in branches {
        let damage = branch.instruction_list.iter().any(|i| {
            matches!(i,
            Instruction::Damage(d) if d.side_ref == SideReference::SideTwo && d.damage_amount > 0)
        });
        let drop = branch.instruction_list.iter().any(|i| {
            matches!(i,
            Instruction::Boost(b) if b.side_ref == SideReference::SideOne && b.amount == -2
                && b.stat == poke_engine::state::PokemonBoostableStat::SpecialAttack)
        });
        assert_eq!(damage, drop);
        if damage {
            hit += branch.percentage;
        } else {
            miss += branch.percentage;
        }
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    assert!((hit - 95.0).abs() < 0.01, "{}", hit);
    assert!((miss - 5.0).abs() < 0.01, "{}", miss);
}

#[cfg(all(feature = "gen9", not(feature = "champions")))]
#[test]
fn gen9_move_data_is_unchanged() {
    for (id, power, accuracy) in [
        (Choices::CRABHAMMER, 100.0, 90.0),
        (Choices::DRAGONHAMMER, 90.0, 100.0),
        (Choices::SYRUPBOMB, 60.0, 85.0),
        (Choices::MAKEITRAIN, 120.0, 100.0),
    ] {
        let choice = &MOVES[&id];
        assert_eq!(
            (choice.base_power, choice.accuracy),
            (power, accuracy),
            "{:?}",
            id
        );
    }
    assert_eq!(
        MOVES[&Choices::MAKEITRAIN]
            .boost
            .as_ref()
            .unwrap()
            .boosts
            .special_attack,
        -1
    );
}
