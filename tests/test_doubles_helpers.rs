#![cfg(feature = "doubles")]

use poke_engine::choices::{Choice, Choices, MOVES};
use poke_engine::instruction::Instruction;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, Pokemon, PokemonIndex, Side, SideReference, State,
};

fn make_pokemon(id: PokemonName, hp: i16) -> Pokemon {
    Pokemon {
        id,
        hp,
        maxhp: hp.max(100),
        ..Pokemon::default()
    }
}

fn make_doubles_side(p0: Pokemon, p1: Pokemon) -> Side {
    let mut side = Side::default();
    side.pokemon[PokemonIndex::P0] = p0;
    side.pokemon[PokemonIndex::P1] = p1;
    side.active_index = PokemonIndex::P0;
    side.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..ActiveSlot::default()
    });
    side
}

fn make_singles_side(p0: Pokemon) -> Side {
    let mut side = Side::default();
    side.pokemon[PokemonIndex::P0] = p0;
    side.active_index = PokemonIndex::P0;
    side.slot_b = None;
    side
}

fn make_state(side_one: Side, side_two: Side) -> State {
    let state = State {
        side_one,
        side_two,
        ..State::default()
    };
    state.validate().unwrap();
    state
}

fn pos(side: SideReference, slot: usize) -> BattlePosition {
    BattlePosition { side, slot }
}

// Showdown 7aa073f sim/pokemon.ts:741 (allies): partner is the living active occupant of slot_b.
#[test]
fn test_partner_helpers_alive_fainted_and_absent() {
    let alive = make_doubles_side(
        make_pokemon(PokemonName::LAPRAS, 200),
        make_pokemon(PokemonName::SCIZOR, 150),
    );
    assert_eq!(Some(PokemonIndex::P1), alive.partner_index());
    assert_eq!(Some(PokemonName::SCIZOR), alive.partner().map(|p| p.id));

    let fainted = make_doubles_side(
        make_pokemon(PokemonName::LAPRAS, 200),
        make_pokemon(PokemonName::SCIZOR, 0),
    );
    assert_eq!(None, fainted.partner_index());
    assert!(fainted.partner().is_none());

    let absent = make_singles_side(make_pokemon(PokemonName::LAPRAS, 200));
    assert_eq!(None, absent.partner_index());
    assert!(absent.partner().is_none());
}

// Showdown 7aa073f sim/pokemon.ts:741 & sim/pokemon.ts:791: focus semantics under SwapSlots round-trip.
#[test]
fn test_partner_and_active_at_after_swap_slots_round_trip() {
    let mut state = make_state(
        make_doubles_side(
            make_pokemon(PokemonName::LAPRAS, 200),
            make_pokemon(PokemonName::SCIZOR, 150),
        ),
        make_doubles_side(
            make_pokemon(PokemonName::PIKACHU, 110),
            make_pokemon(PokemonName::CHARIZARD, 0),
        ),
    );
    let original = state.serialize();
    let swaps = vec![
        Instruction::SwapSlots(SideReference::SideOne),
        Instruction::SwapSlots(SideReference::SideTwo),
    ];

    assert_eq!(Some(PokemonIndex::P1), state.side_one.partner_index());
    assert_eq!(
        Some(PokemonName::SCIZOR),
        state.side_one.partner().map(|p| p.id)
    );
    assert_eq!(None, state.side_two.partner_index());
    assert!(state.side_two.partner().is_none());

    state.apply_instructions(&swaps);

    assert_eq!(Some(PokemonIndex::P0), state.side_one.partner_index());
    assert_eq!(
        Some(PokemonName::LAPRAS),
        state.side_one.partner().map(|p| p.id)
    );
    assert_eq!(
        Some(PokemonName::SCIZOR),
        state
            .active_at(&pos(SideReference::SideOne, 0))
            .map(|p| p.id)
    );
    assert_eq!(
        Some(PokemonName::LAPRAS),
        state
            .active_at(&pos(SideReference::SideOne, 1))
            .map(|p| p.id)
    );

    assert_eq!(Some(PokemonIndex::P0), state.side_two.partner_index());
    assert_eq!(
        Some(PokemonName::PIKACHU),
        state.side_two.partner().map(|p| p.id)
    );
    assert!(state.active_at(&pos(SideReference::SideTwo, 0)).is_none());
    assert_eq!(
        Some(PokemonName::PIKACHU),
        state
            .active_at(&pos(SideReference::SideTwo, 1))
            .map(|p| p.id)
    );
    assert_eq!(
        vec![
            pos(SideReference::SideOne, 0),
            pos(SideReference::SideOne, 1),
            pos(SideReference::SideTwo, 1),
        ],
        state.live_active_positions()
    );

    state.reverse_instructions(&swaps);
    assert_eq!(original, state.serialize());
    assert_eq!(Some(PokemonIndex::P1), state.side_one.partner_index());
    assert_eq!(None, state.side_two.partner_index());
}

// Showdown 7aa073f sim/battle.ts:1389 (getAllActive): side_one 0, 1 then side_two 0, 1.
#[test]
fn test_live_active_positions_order_and_active_at() {
    let full = make_state(
        make_doubles_side(
            make_pokemon(PokemonName::LAPRAS, 200),
            make_pokemon(PokemonName::SCIZOR, 150),
        ),
        make_doubles_side(
            make_pokemon(PokemonName::PIKACHU, 110),
            make_pokemon(PokemonName::CHARIZARD, 180),
        ),
    );
    let positions = full.live_active_positions();
    assert_eq!(
        vec![
            pos(SideReference::SideOne, 0),
            pos(SideReference::SideOne, 1),
            pos(SideReference::SideTwo, 0),
            pos(SideReference::SideTwo, 1),
        ],
        positions
    );
    let ids: Vec<PokemonName> = positions
        .iter()
        .map(|p| full.active_at(p).unwrap().id)
        .collect();
    assert_eq!(
        vec![
            PokemonName::LAPRAS,
            PokemonName::SCIZOR,
            PokemonName::PIKACHU,
            PokemonName::CHARIZARD,
        ],
        ids
    );
    assert!(full.active_at(&pos(SideReference::SideOne, 2)).is_none());

    let mixed = make_state(
        make_doubles_side(
            make_pokemon(PokemonName::LAPRAS, 0),
            make_pokemon(PokemonName::SCIZOR, 150),
        ),
        make_singles_side(make_pokemon(PokemonName::PIKACHU, 110)),
    );
    assert_eq!(
        vec![
            pos(SideReference::SideOne, 1),
            pos(SideReference::SideTwo, 0),
        ],
        mixed.live_active_positions()
    );
    assert!(mixed.active_at(&pos(SideReference::SideOne, 0)).is_none());
    assert_eq!(
        Some(PokemonName::SCIZOR),
        mixed
            .active_at(&pos(SideReference::SideOne, 1))
            .map(|p| p.id)
    );
    assert_eq!(
        Some(PokemonName::PIKACHU),
        mixed
            .active_at(&pos(SideReference::SideTwo, 0))
            .map(|p| p.id)
    );
    assert!(mixed.active_at(&pos(SideReference::SideTwo, 1)).is_none());

    let empty = make_state(
        make_doubles_side(
            make_pokemon(PokemonName::LAPRAS, 0),
            make_pokemon(PokemonName::SCIZOR, 0),
        ),
        make_singles_side(make_pokemon(PokemonName::PIKACHU, 0)),
    );
    assert!(empty.live_active_positions().is_empty());
}

// Showdown 7aa073f sim/battle-actions.ts:617 (trySpreadMoveHit): spread_hit defaults to false.
#[test]
fn test_choice_default_spread_hit_is_false() {
    assert!(!Choice::default().spread_hit);
    assert!(!MOVES[&Choices::SURF].spread_hit);
}
