#![cfg(feature = "doubles")]

use poke_engine::decision::{
    get_all_side_options, is_none_action, side_action_from_string, side_action_to_string,
};
use poke_engine::engine::state::{MoveChoice, SlotChoice, SlotTarget};
use poke_engine::instruction::Instruction;
use poke_engine::state::{
    ActiveSlot, BattlePosition, PokemonIndex, SideReference, State, DOUBLES_SIDE_FIELDS,
    SINGLES_SIDE_FIELDS,
};

#[cfg(not(feature = "champions"))]
const LAPRAS: &str = "LAPRAS,50,WATER,ICE,WATER,ICE,220,250,NONE,NONE,LEFTOVERS,MODEST,4;0;0;252;0;252,100,120,150,140,90,NONE,0,0,220,ICEBEAM;false;16,SURF;false;24,PROTECT;true;16,TACKLE;false;35,false,false,WATER";
#[cfg(feature = "champions")]
const LAPRAS: &str = "LAPRAS,50,WATER,ICE,WATER,ICE,220,250,NONE,NONE,LEFTOVERS,MODEST,2;0;0;32;0;32,100,120,150,140,90,NONE,0,0,220,ICEBEAM;false;16,SURF;false;24,PROTECT;true;16,TACKLE;false;35,false,false,WATER";
#[cfg(not(feature = "champions"))]
const SCIZOR: &str = "SCIZOR,50,BUG,STEEL,BUG,STEEL,100,150,NONE,NONE,NONE,ADAMANT,252;252;0;0;4;0,200,140,60,100,85,BURN,0,0,118,TACKLE;false;35,PROTECT;false;16,NONE;false;32,NONE;false;32,false,false,BUG";
#[cfg(feature = "champions")]
const SCIZOR: &str = "SCIZOR,50,BUG,STEEL,BUG,STEEL,100,150,NONE,NONE,NONE,ADAMANT,32;32;0;0;2;0,200,140,60,100,85,BURN,0,0,118,TACKLE;false;35,PROTECT;false;16,NONE;false;32,NONE;false;32,false,false,BUG";
const FAINTED: &str = "PIKACHU,50,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,0,110,NONE,NONE,NONE,SERIOUS,0;0;0;0;0;0,60,50,60,60,110,NONE,0,0,6,TACKLE;false;35,NONE;false;32,NONE;false;32,NONE;false;32,false,false,ELECTRIC";

const SLOT_A: &str = "0=0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0=CONFUSION:=1;0;0;0;0;0=0=1=0=0=0=0=0=-1=0=0=0=0=false=NONE=false=false=false=move:0=false";
const SLOT_B_SUFFIX: &str =
    "1==0;0;0;0;0;0=25=0=2=0=0=0=0=0=2=50=1=3=false=TACKLE=false=false=false=switch:1=false=1=0=-2=1";
const FIELD: &str = "/RAIN;3/NONE;0/false;0/false";

fn roster() -> String {
    [LAPRAS, SCIZOR, FAINTED, LAPRAS, SCIZOR, FAINTED].join("=")
}

fn singles_side() -> String {
    format!("{}={}", roster(), SLOT_A)
}

fn doubles_side() -> String {
    format!("{}={}", singles_side(), SLOT_B_SUFFIX)
}

fn doubles_state() -> String {
    format!("{}/{}{}", doubles_side(), doubles_side(), FIELD)
}

fn singles_state() -> String {
    format!("{}/{}{}", singles_side(), singles_side(), FIELD)
}

fn mixed_state() -> String {
    format!("{}/{}{}", doubles_side(), singles_side(), FIELD)
}

fn assert_round_trip(serialized: &str) -> State {
    let state = State::try_deserialize(serialized).unwrap();
    assert_eq!(serialized, state.serialize());
    state
}

#[test]
fn test_doubles_state_round_trip() {
    assert_eq!(SINGLES_SIDE_FIELDS, singles_side().split('=').count());
    assert_eq!(DOUBLES_SIDE_FIELDS, doubles_side().split('=').count());

    let state = assert_round_trip(&doubles_state());
    let side = &state.side_one;
    let slot_b = side.slot_b.as_ref().unwrap();
    assert_eq!(PokemonIndex::P0, side.active_index);
    assert_eq!(1, side.side_conditions.protect);
    assert_eq!(2, side.side_conditions.toxic_count);
    assert_eq!(SlotTarget::Foe(1), side.saved_move_target);
    assert_eq!(PokemonIndex::P1, slot_b.active_index);
    assert_eq!(25, slot_b.substitute_health);
    assert_eq!(2, slot_b.defense_boost);
    assert_eq!((2, 50), slot_b.wish);
    assert_eq!((1, PokemonIndex::P3), slot_b.future_sight);
    assert_eq!(1, slot_b.protect);
    assert_eq!(0, slot_b.toxic_count);
    assert_eq!(SlotTarget::Own(1), slot_b.saved_move_target);
}

#[test]
fn test_singles_state_loads_without_slot_b() {
    let serialized = singles_state();
    let state = assert_round_trip(&serialized);
    assert!(state.side_one.slot_b.is_none());
    assert!(state.side_two.slot_b.is_none());
    assert_eq!(SlotTarget::None, state.side_one.saved_move_target);
}

#[test]
fn test_mixed_sides_round_trip() {
    let state = assert_round_trip(&mixed_state());
    assert!(state.side_one.slot_b.is_some());
    assert!(state.side_two.slot_b.is_none());
}

#[test]
fn test_swap_slots_apply_and_reverse() {
    let serialized = doubles_state();
    let mut state = State::try_deserialize(&serialized).unwrap();
    let swap = vec![Instruction::SwapSlots(SideReference::SideOne)];

    state.apply_instructions(&swap);
    assert_eq!(PokemonIndex::P1, state.side_one.active_index);
    assert_eq!(25, state.side_one.substitute_health);
    assert_eq!(1, state.side_one.side_conditions.protect);
    assert_eq!(0, state.side_one.side_conditions.toxic_count);
    assert_eq!(SlotTarget::Own(1), state.side_one.saved_move_target);
    let slot_b = state.side_one.slot_b.as_ref().unwrap();
    assert_eq!(PokemonIndex::P0, slot_b.active_index);
    assert_eq!(2, slot_b.toxic_count);
    assert_ne!(serialized, state.serialize());

    state.reverse_instructions(&swap);
    assert_eq!(serialized, state.serialize());
}

#[test]
fn test_double_swap_is_identity() {
    let serialized = doubles_state();
    let mut state = State::try_deserialize(&serialized).unwrap();
    state.side_two.swap_slots();
    state.side_two.swap_slots();
    assert_eq!(serialized, state.serialize());
}

#[test]
fn test_swap_without_slot_b_is_noop() {
    let serialized = singles_state();
    let mut state = State::try_deserialize(&serialized).unwrap();
    state.apply_instructions(&vec![Instruction::SwapSlots(SideReference::SideTwo)]);
    assert_eq!(serialized, state.serialize());
}

#[test]
fn test_swap_slots_debug() {
    assert_eq!(
        "SwapSlots SideTwo",
        format!("{:?}", Instruction::SwapSlots(SideReference::SideTwo))
    );
}

#[test]
fn test_focus_instructions() {
    let state = State::try_deserialize(&mixed_state()).unwrap();
    let position = |side, slot| BattlePosition { side, slot };
    assert!(state
        .focus_instructions(&position(SideReference::SideOne, 0))
        .is_empty());
    assert_eq!(
        vec![Instruction::SwapSlots(SideReference::SideOne)],
        state.focus_instructions(&position(SideReference::SideOne, 1))
    );
    assert!(state
        .focus_instructions(&position(SideReference::SideTwo, 1))
        .is_empty());
}

#[test]
fn test_slot_and_bench_helpers() {
    let mut state = State::try_deserialize(&mixed_state()).unwrap();
    let doubles = &state.side_one;
    assert!(doubles.slot_present(1));
    assert!(doubles.slot_alive(1));
    assert!(!doubles.slot_present(2));
    assert_eq!(Some(PokemonIndex::P1), doubles.active_index_of(1));
    assert_eq!(
        vec![PokemonIndex::P3, PokemonIndex::P4],
        doubles.bench_indices()
    );
    assert!(doubles.has_alive_reserve());

    let singles = &state.side_two;
    assert!(!singles.slot_present(1));
    assert!(!singles.slot_alive(1));
    assert_eq!(
        vec![PokemonIndex::P1, PokemonIndex::P3, PokemonIndex::P4],
        singles.bench_indices()
    );
    assert!(singles.has_alive_reserve());

    for index in [PokemonIndex::P3, PokemonIndex::P4] {
        state.side_one.pokemon[index].hp = 0;
        state.side_two.pokemon[index].hp = 0;
    }
    assert!(state.side_one.bench_indices().is_empty());
    assert!(!state.side_one.has_alive_reserve());
    assert!(state.side_two.has_alive_reserve());

    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    assert!(state.side_one.slot_present(1));
    assert!(!state.side_one.slot_alive(1));
}

#[test]
fn test_active_slot_default_matches_side_default() {
    let mut state = State::default();
    let singles = state.serialize();
    state.side_one.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..Default::default()
    });
    let serialized = state.serialize();
    assert!(serialized.starts_with(&singles.split('/').next().unwrap()));
    assert_eq!(
        serialized,
        State::try_deserialize(&serialized).unwrap().serialize()
    );
}

#[test]
fn test_malformed_states_are_errors() {
    let valid = doubles_state();
    let side = doubles_side();
    let mut malformed = vec![
        String::new(),
        "/".to_string(),
        valid.replacen("/false", "", 1),
        format!("{}/{}{}", side, side.rsplitn(2, '=').nth(1).unwrap(), FIELD),
        format!("{}=x/{}{}", side, side, FIELD),
        valid.replacen("=0=0;0;0;", "=6=0;0;0;", 1),
        valid.replacen("CONFUSION:", "NOTAVOLATILE:", 1),
        valid.replacen("CONFUSION:", "CONFUSION::", 1),
        valid.replacen("WATER,ICE", "WATER,NOTATYPE", 1),
        valid.replacen("MODEST", "NOTANATURE", 1),
        valid.replacen("ICEBEAM;false;16", "NOTAMOVE;false;16", 1),
        valid.replacen("ICEBEAM;false;16", "ICEBEAM;false", 1),
        valid.replacen(LAPRAS.split(',').nth(12).unwrap(), "4;0;0;32;0", 1),
        valid.replacen("move:0", "move:4", 1),
        valid.replacen("switch:1", "switch:6", 1),
        valid.replacen("=1=0=-2=1/", "=1=0=-3=1/", 1),
        valid.replacen("=1=0=-2=1/", "=1=0=-2=2/", 1),
        valid.replacen("RAIN;3", "NOTAWEATHER;3", 1),
        valid.replacen("NONE;0/false;0", "NONE;0/maybe;0", 1),
        valid.replacen("=1==0;0;0;0;0;0=25", "=0==0;0;0;0;0;0=25", 1),
    ];
    malformed.push(valid.replacen("0;0;0;0;0;0;0;0;1;", "0;0;0;0;0;0;0;0;300;", 1));
    for (from, to) in [
        ("=1=0=0=0=0=0=-1=", "=7=0=0=0=0=0=-1="),
        ("=1=0=0=0=0=0=-1=", "=1=0=0=0=0=0=-7="),
        ("=25=0=2=0=0=0=0=0=", "=25=0=2=0=0=0=0=-128="),
        (",220,ICEBEAM", ",NaN,ICEBEAM"),
        (",220,ICEBEAM", ",inf,ICEBEAM"),
        (",220,ICEBEAM", ",-1,ICEBEAM"),
        ("220,250", "251,250"),
        ("220,250", "-1,250"),
        ("0,110", "0,0"),
        ("NONE,0,0,220", "NONE,4,0,220"),
        ("NONE,0,0,220", "NONE,-1,0,220"),
        ("NONE,0,0,220", "NONE,0,9,220"),
        ("NONE,0,0,220", "NONE,0,-1,220"),
        ("=1;0;0;0;0;0=", "=-1;0;0;0;0;0="),
        ("=1;0;0;0;0;0=", "=1;0;0;0;3;0="),
        ("=1;0;0;0;0;0=", "=1;0;0;0;0;2="),
        ("=1==0;0;0;0;0;0=25", "=1=ENCORE:=0;0;0;0;0;0=25"),
    ] {
        malformed.push(valid.replacen(from, to, 1));
    }
    for serialized in malformed {
        assert!(
            State::try_deserialize(&serialized).is_err(),
            "accepted: {}",
            serialized
        );
    }
}

#[test]
fn doubles_effects_suffix_accepts_short_and_lunar_dance_widths() {
    let occupant = "0,0,0,0,0";
    let with_side = |side: &str| {
        doubles_state().replacen(
            ";2;0;0=CONFUSION:",
            &format!(";2;0;0;d:{side}:{occupant}:{occupant}=CONFUSION:"),
            1,
        )
    };
    let sources = (1..=24).map(|source| format!("0,0,0,2,{source},1,{},0,0,0,0,0,0", 25 - source));
    for side in sources.chain(
        [
            "1,0,1,0,0,0,0,0,0,0,0,0,0",
            "0,0,0,0,0,0,0,0,0,0,0,0,0,1,0",
            "0,1,0,3,13,0,0,0,0,0,0,0,1,0,1",
        ]
        .map(String::from),
    ) {
        assert_round_trip(&with_side(&side));
    }
    let effects = assert_round_trip(&with_side("0,0,0,2,24,0,0,0,0,0,0,0,0,0,1"))
        .side_one
        .doubles_effects;
    assert_eq!(effects.future_strike_source, [24, 0]);
    assert_eq!(effects.lunar_dance, [false, true]);
    assert_eq!(
        State::try_deserialize(&with_side("0,0,0,0,0,0,0,0,0,0,0,0,0,0,0"))
            .unwrap()
            .serialize(),
        doubles_state()
    );

    let valid = with_side("0,0,0,2,24,0,0,0,0,0,0,0,0,0,1");
    let mut malformed = [
        "",
        "0,0,0,0,0,0,0,0,0,0,0,0",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,1",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,2,0",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,0,-1",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,1,",
        "0,0,0,0,0,0,0,0,0,0,0,0,0,1,x",
        "0,0,0,2,25,0,0,0,0,0,0,0,0",
        "0,0,0,2,-1,0,0,0,0,0,0,0,0",
        "0,0,0,2,999,0,0,0,0,0,0,0,0",
        "0,0,0,0,13,0,0,0,0,0,0,0,0",
        "0,0,0,2,0,0,0,0,0,0,0,0,0",
        "0,0,0,4,13,0,0,0,0,0,0,0,0",
    ]
    .map(with_side)
    .to_vec();
    for block in [
        "0,0,0,0",
        "0,0,0,0,0,0",
        "0,0,0,0,0,1",
        "0,0,0,0,2",
        "0,0,0,0,",
    ] {
        malformed.push(valid.replacen(":0,0,0,0,0:", &format!(":{block}:"), 1));
        malformed.push(valid.replacen(":0,0,0,0,0=", &format!(":{block}="), 1));
    }
    for serialized in malformed {
        assert_ne!(serialized, valid);
        assert!(
            State::try_deserialize(&serialized).is_err(),
            "accepted: {}",
            serialized
        );
    }
}

#[test]
fn test_encore_with_last_used_move_is_valid() {
    assert_round_trip(&doubles_state().replacen("CONFUSION:", "ENCORE:", 1));
}

#[test]
fn test_decision_legacy_path_wraps_singles() {
    let state = State::try_deserialize(&singles_state()).unwrap();
    let (s1, s2) = get_all_side_options(&state);
    let (singles_s1, singles_s2) = state.get_all_options();
    assert_eq!(singles_s1.len(), s1.len());
    assert_eq!(singles_s2.len(), s2.len());
    for (action, choice) in s1.iter().zip(singles_s1.iter()) {
        assert_eq!(*choice, action[0].choice);
        assert_eq!(SlotTarget::None, action[0].target);
        assert_eq!(SlotChoice::NONE, action[1]);
        let text = side_action_to_string(action, &state.side_one);
        assert_eq!(choice.to_string(&state.side_one), text);
    }
    assert_eq!(
        MoveChoice::Move(poke_engine::state::PokemonMoveIndex::M0),
        side_action_from_string("icebeam", &state.side_one).unwrap()[0].choice
    );
    assert!(side_action_from_string("notamove", &state.side_one).is_err());
    assert!(is_none_action(&[SlotChoice::NONE, SlotChoice::NONE]));
}
