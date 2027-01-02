#![cfg(feature = "doubles")]

use std::collections::HashSet;

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_from_string, side_action_to_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::instruction::Instruction;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, LastUsedMove, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonType, Side,
    SideReference, State,
};

const M0: PokemonMoveIndex = PokemonMoveIndex::M0;
const M1: PokemonMoveIndex = PokemonMoveIndex::M1;
const M2: PokemonMoveIndex = PokemonMoveIndex::M2;
const M3: PokemonMoveIndex = PokemonMoveIndex::M3;

const P0: PokemonIndex = PokemonIndex::P0;
const P1: PokemonIndex = PokemonIndex::P1;
const P2: PokemonIndex = PokemonIndex::P2;
const P3: PokemonIndex = PokemonIndex::P3;
const P4: PokemonIndex = PokemonIndex::P4;
const P5: PokemonIndex = PokemonIndex::P5;

fn slot_choice(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

fn make_pkmn(id: PokemonName, types: (PokemonType, PokemonType), moves: &[Choices]) -> Pokemon {
    let mut p = Pokemon::default();
    p.id = id;
    p.types = types;
    p.base_types = types;
    p.hp = 150;
    p.maxhp = 150;
    p.speed = 100;
    for (mv_idx, slot) in [M0, M1, M2, M3].iter().enumerate() {
        if let Some(&choice) = moves.get(mv_idx) {
            p.replace_move(*slot, choice);
        } else {
            p.moves[slot].id = Choices::NONE;
            p.moves[slot].disabled = true;
            p.moves[slot].pp = 0;
        }
    }
    p
}

fn make_fainted(id: PokemonName) -> Pokemon {
    let mut p = make_pkmn(id, (PokemonType::NORMAL, PokemonType::TYPELESS), &[]);
    p.hp = 0;
    p
}

fn make_side(roster: [Pokemon; 6]) -> Side {
    let mut side = Side::default();
    side.pokemon.pkmn = roster;
    side.active_index = P0;
    side.slot_b = Some(ActiveSlot {
        active_index: P1,
        ..ActiveSlot::default()
    });
    side
}

fn make_state(s1: Side, s2: Side) -> State {
    let mut state = State::default();
    state.side_one = s1;
    state.side_two = s2;
    state
}

fn base_doubles_state() -> State {
    let mut s1 = make_side([
        make_pkmn(
            PokemonName::VENUSAUR,
            (PokemonType::GRASS, PokemonType::POISON),
            &[Choices::TACKLE, Choices::SWORDSDANCE],
        ),
        make_pkmn(
            PokemonName::CHARIZARD,
            (PokemonType::FIRE, PokemonType::FLYING),
            &[Choices::EARTHQUAKE, Choices::PROTECT],
        ),
        make_pkmn(
            PokemonName::BLASTOISE,
            (PokemonType::WATER, PokemonType::TYPELESS),
            &[Choices::TACKLE],
        ),
        make_fainted(PokemonName::PIKACHU),
        make_fainted(PokemonName::SNORLAX),
        make_fainted(PokemonName::GENGAR),
    ]);
    let mut s2 = make_side([
        make_pkmn(
            PokemonName::LAPRAS,
            (PokemonType::WATER, PokemonType::ICE),
            &[Choices::TACKLE],
        ),
        make_pkmn(
            PokemonName::SCIZOR,
            (PokemonType::BUG, PokemonType::STEEL),
            &[Choices::TACKLE],
        ),
        make_fainted(PokemonName::METAGROSS),
        make_fainted(PokemonName::GARDEVOIR),
        make_fainted(PokemonName::SALAMENCE),
        make_fainted(PokemonName::TYRANITAR),
    ]);
    s1.pokemon[P5].terastallized = true;
    s2.pokemon[P5].terastallized = true;
    make_state(s1, s2)
}

fn assert_codec_round_trip(options: &[SideAction], side: &Side) {
    let mut seen = HashSet::with_capacity(options.len());
    for action in options {
        assert!(seen.insert(*action), "duplicate option: {:?}", action);
        let text = side_action_to_string(action, side);
        let parsed = side_action_from_string(&text, side)
            .unwrap_or_else(|e| panic!("failed to parse '{}' for {:?}: {}", text, action, e));
        assert_eq!(*action, parsed, "round-trip mismatch for '{}'", text);
    }
}

fn assert_turn_invariants(state: &mut State, s1: &SideAction, s2: &SideAction) {
    let before = state.serialize();
    let branches = generate_instructions_from_side_actions(state, s1, s2, false);
    assert_eq!(before, state.serialize());
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total - 100.0).abs() < 1e-3, "branches sum to {}", total);
    for branch in &branches {
        for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
            let swaps = branch
                .instruction_list
                .iter()
                .filter(|i| **i == Instruction::SwapSlots(side_ref))
                .count();
            assert_eq!(0, swaps % 2, "non-canonical swaps for {:?}", side_ref);
        }
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, state.serialize());
    }
}

#[test]
fn test_basic_2v2_enumeration_exact_count_and_order() {
    let mut state = base_doubles_state();
    let (s1_opts, s2_opts) = get_all_side_options(&state);

    assert_eq!(14, s1_opts.len());
    assert_eq!(9, s2_opts.len());

    let expected_s1 = vec![
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(0)),
            slot_choice(MoveChoice::Move(M0), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(0)),
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(0)),
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(1)),
            slot_choice(MoveChoice::Move(M0), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(1)),
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Foe(1)),
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Own(1)),
            slot_choice(MoveChoice::Move(M0), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Own(1)),
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M0), SlotTarget::Own(1)),
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
            slot_choice(MoveChoice::Move(M0), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
            slot_choice(MoveChoice::Move(M0), SlotTarget::None),
        ],
        [
            slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
            slot_choice(MoveChoice::Move(M1), SlotTarget::None),
        ],
    ];
    assert_eq!(expected_s1, s1_opts);
    assert_eq!(
        "tackle,0;earthquake",
        side_action_to_string(&s1_opts[0], &state.side_one)
    );
    assert_eq!(
        "tackle,-2;switch blastoise",
        side_action_to_string(&s1_opts[8], &state.side_one)
    );
    assert_eq!(
        "switch blastoise;protect",
        side_action_to_string(&s1_opts[13], &state.side_one)
    );

    assert_codec_round_trip(&s1_opts, &state.side_one);
    assert_codec_round_trip(&s2_opts, &state.side_two);
    assert_turn_invariants(&mut state, &s1_opts[0], &s2_opts[0]);
    assert_turn_invariants(&mut state, &s1_opts[13], &s2_opts[1]);
}

#[test]
fn test_target_categories_and_curse_by_user_type() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P2].hp = 0;

    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::SNORLAX,
        (PokemonType::NORMAL, PokemonType::TYPELESS),
        &[
            Choices::TACKLE,
            Choices::EARTHQUAKE,
            Choices::HELPINGHAND,
            Choices::CURSE,
        ],
    );
    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::GENGAR,
        (PokemonType::GHOST, PokemonType::POISON),
        &[
            Choices::ACUPRESSURE,
            Choices::SWORDSDANCE,
            Choices::MEFIRST,
            Choices::CURSE,
        ],
    );

    let (s1_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&s1_opts, &state.side_one);

    let s0_texts: Vec<String> = {
        let mut set = Vec::new();
        for opt in &s1_opts {
            let t = side_action_to_string(opt, &state.side_one)
                .split(';')
                .next()
                .unwrap()
                .to_string();
            if !set.contains(&t) {
                set.push(t);
            }
        }
        set
    };
    assert_eq!(
        vec![
            "tackle,0",
            "tackle,1",
            "tackle,-2",
            "earthquake",
            "helpinghand,-2",
            "curse",
        ],
        s0_texts
    );

    let s1_texts: Vec<String> = {
        let mut set = Vec::new();
        for opt in &s1_opts {
            let t = side_action_to_string(opt, &state.side_one)
                .split(';')
                .nth(1)
                .unwrap()
                .to_string();
            if !set.contains(&t) {
                set.push(t);
            }
        }
        set
    };
    assert_eq!(
        vec![
            "acupressure,-1",
            "acupressure,-2",
            "swordsdance",
            "mefirst,0",
            "mefirst,1",
            "curse,0",
            "curse,1",
            "curse,-1",
        ],
        s1_texts
    );
    assert_eq!(6 * 8, s1_opts.len());
}

#[test]
fn test_only_one_live_foe_restricts_foe_targets() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P2].hp = 0;
    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::TACKLE, Choices::MEFIRST],
    );
    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::CHARIZARD,
        (PokemonType::FIRE, PokemonType::FLYING),
        &[Choices::PROTECT],
    );
    state.side_two.pokemon[P0].hp = 0;

    let (s1_opts, s2_opts) = get_all_side_options(&state);
    assert_codec_round_trip(&s1_opts, &state.side_one);
    assert_codec_round_trip(&s2_opts, &state.side_two);

    let s1_texts: Vec<String> = s1_opts
        .iter()
        .map(|a| side_action_to_string(a, &state.side_one))
        .collect();
    assert_eq!(
        vec!["tackle,1;protect", "tackle,-2;protect", "mefirst,1;protect",],
        s1_texts
    );
}

#[test]
fn test_pruning_double_mega_same_switch_and_spent_mega() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P5].terastallized = false;
    state.side_one.pokemon[P0] = {
        let mut p = make_pkmn(
            PokemonName::VENUSAUR,
            (PokemonType::GRASS, PokemonType::POISON),
            &[Choices::SWORDSDANCE],
        );
        p.item = Items::VENUSAURITE;
        p
    };
    state.side_one.pokemon[P1] = {
        let mut p = make_pkmn(
            PokemonName::CHARIZARD,
            (PokemonType::FIRE, PokemonType::FLYING),
            &[Choices::PROTECT],
        );
        p.item = Items::CHARIZARDITEX;
        p
    };
    state.side_one.pokemon[P3] = make_pkmn(
        PokemonName::PIKACHU,
        (PokemonType::ELECTRIC, PokemonType::TYPELESS),
        &[Choices::TACKLE],
    );

    let (s1_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&s1_opts, &state.side_one);

    let expected = if cfg!(feature = "terastallization") {
        21
    } else {
        13
    };
    assert_eq!(expected, s1_opts.len());
    assert!(s1_opts
        .iter()
        .all(|a| !(matches!(a[0].choice, MoveChoice::MoveMega(_))
            && matches!(a[1].choice, MoveChoice::MoveMega(_)))));
    assert!(s1_opts
        .iter()
        .all(|a| !matches!((a[0].choice, a[1].choice), (MoveChoice::Switch(x), MoveChoice::Switch(y)) if x == y)));
    assert!(s1_opts
        .iter()
        .any(|a| matches!(a[0].choice, MoveChoice::MoveMega(_))
            && matches!(a[1].choice, MoveChoice::Move(_))));
    assert!(s1_opts
        .iter()
        .any(|a| matches!(a[0].choice, MoveChoice::Move(_))
            && matches!(a[1].choice, MoveChoice::MoveMega(_))));
    assert!(s1_opts.contains(&[
        slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
        slot_choice(MoveChoice::Switch(P3), SlotTarget::None),
    ]));
    assert!(s1_opts.contains(&[
        slot_choice(MoveChoice::Switch(P3), SlotTarget::None),
        slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
    ]));

    state.side_one.pokemon[P3].mega_evolved = true;
    let (spent_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&spent_opts, &state.side_one);
    assert!(spent_opts
        .iter()
        .all(|a| !matches!(a[0].choice, MoveChoice::MoveMega(_))
            && !matches!(a[1].choice, MoveChoice::MoveMega(_))));
    assert!(side_action_from_string("swordsdance-mega;protect", &state.side_one).is_err());
}

#[cfg(feature = "terastallization")]
#[test]
fn test_pruning_double_tera_and_spent_tera() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P5].terastallized = false;
    state.side_one.pokemon[P2].hp = 0;
    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::SWORDSDANCE],
    );
    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::CHARIZARD,
        (PokemonType::FIRE, PokemonType::FLYING),
        &[Choices::PROTECT],
    );

    let (opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts, &state.side_one);
    assert_eq!(3, opts.len());
    assert!(opts
        .iter()
        .all(|a| !(matches!(a[0].choice, MoveChoice::MoveTera(_))
            && matches!(a[1].choice, MoveChoice::MoveTera(_)))));
    assert!(side_action_from_string("swordsdance-tera;protect-tera", &state.side_one).is_err());

    state.side_one.pokemon[P0].terastallized = true;
    let (spent, _) = get_all_side_options(&state);
    assert_eq!(1, spent.len());
    assert!(side_action_from_string("swordsdance;protect-tera", &state.side_one).is_err());
}

#[cfg(not(feature = "terastallization"))]
#[test]
fn test_tera_disabled_without_feature() {
    let state = base_doubles_state();
    let (opts, _) = get_all_side_options(&state);
    assert!(opts
        .iter()
        .all(|a| !matches!(a[0].choice, MoveChoice::MoveTera(_))
            && !matches!(a[1].choice, MoveChoice::MoveTera(_))));
    assert!(side_action_from_string("swordsdance-tera;protect", &state.side_one).is_err());
}

#[test]
fn test_choice_lock_encore_taunt_assault_vest_per_slot() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P2].hp = 0;

    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::EARTHQUAKE, Choices::SWORDSDANCE],
    );
    state.side_one.pokemon[P0].item = Items::CHOICEBAND;
    state.side_one.pokemon[P0].moves[&M1].disabled = true;

    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::CHARIZARD,
        (PokemonType::FIRE, PokemonType::FLYING),
        &[Choices::EARTHQUAKE, Choices::PROTECT],
    );
    let slot_b = state.side_one.slot_b.as_mut().unwrap();
    slot_b
        .volatile_statuses
        .insert(PokemonVolatileStatus::ENCORE);
    slot_b.last_used_move = LastUsedMove::Move(M1);

    let (opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts, &state.side_one);
    assert_eq!(
        vec!["earthquake;protect"],
        opts.iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect::<Vec<_>>()
    );

    state.side_one.pokemon[P0].item = Items::NONE;
    state.side_one.pokemon[P0].moves[&M1].disabled = false;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);

    let slot_b = state.side_one.slot_b.as_mut().unwrap();
    slot_b
        .volatile_statuses
        .remove(&PokemonVolatileStatus::ENCORE);
    slot_b.last_used_move = LastUsedMove::None;
    state.side_one.pokemon[P1].item = Items::ASSAULTVEST;

    let (opts2, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts2, &state.side_one);
    assert_eq!(
        vec!["earthquake;earthquake"],
        opts2
            .iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect::<Vec<_>>()
    );

    state.side_one.pokemon[P1].item = Items::NONE;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    let (opts3, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts3, &state.side_one);
    assert_eq!(
        vec!["earthquake;earthquake"],
        opts3
            .iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_recharge_charge_and_struggle_per_slot() {
    let mut state = base_doubles_state();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    let (opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts, &state.side_one);
    assert_eq!(3, opts.len());
    assert!(opts.iter().all(|a| a[0] == SlotChoice::NONE));

    state
        .side_one
        .volatile_statuses
        .remove(&PokemonVolatileStatus::MUSTRECHARGE);
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    let (slot1_recharge_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&slot1_recharge_opts, &state.side_one);
    assert_eq!(5, slot1_recharge_opts.len());
    assert!(slot1_recharge_opts.iter().all(|a| a[1] == SlotChoice::NONE));
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .remove(&PokemonVolatileStatus::MUSTRECHARGE);

    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::SOLARBEAM, Choices::SWORDSDANCE],
    );
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SOLARBEAM);
    let (charge_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&charge_opts, &state.side_one);
    assert_eq!(9, charge_opts.len());
    assert!(charge_opts
        .iter()
        .all(|a| a[0].choice == MoveChoice::Move(M0)));

    state
        .side_one
        .volatile_statuses
        .remove(&PokemonVolatileStatus::SOLARBEAM);
    state.side_one.pokemon[P2].hp = 0;
    state.side_one.pokemon[P0].moves[&M0].pp = 0;
    state.side_one.pokemon[P0].moves[&M1].pp = 0;
    let (fallback_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&fallback_opts, &state.side_one);
    assert_eq!(2, fallback_opts.len());
    assert!(fallback_opts.iter().all(|a| a[0]
        == SlotChoice {
            choice: MoveChoice::Struggle,
            target: SlotTarget::None,
        }));

    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::STRUGGLE],
    );
    let (struggle_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&struggle_opts, &state.side_one);
    assert_eq!(
        vec!["struggle;earthquake", "struggle;protect"],
        struggle_opts
            .iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_trapped_by_shadow_tag_and_arena_trap_in_either_foe_slot() {
    let mut state = base_doubles_state();
    state.side_two.pokemon[P1].ability = Abilities::SHADOWTAG;
    let (opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&opts, &state.side_one);
    assert!(opts
        .iter()
        .all(|a| !matches!(a[0].choice, MoveChoice::Switch(_))
            && !matches!(a[1].choice, MoveChoice::Switch(_))));

    state.side_two.pokemon[P1].hp = 0;
    let (opts_dead, _) = get_all_side_options(&state);
    assert!(opts_dead
        .iter()
        .any(|a| matches!(a[0].choice, MoveChoice::Switch(P2))));
    assert!(opts_dead
        .iter()
        .any(|a| matches!(a[1].choice, MoveChoice::Switch(P2))));

    state.side_two.pokemon[P1].hp = 150;
    state.side_two.pokemon[P1].ability = Abilities::NONE;
    state.side_two.pokemon[P0].ability = Abilities::ARENATRAP;
    let (arena_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&arena_opts, &state.side_one);
    assert!(arena_opts
        .iter()
        .all(|a| !matches!(a[0].choice, MoveChoice::Switch(_))));
    assert!(arena_opts
        .iter()
        .any(|a| matches!(a[1].choice, MoveChoice::Switch(P2))));
}

#[test]
fn test_vgc_team_preview_counts_and_round_trip() {
    let team = || {
        make_side([
            make_pkmn(
                PokemonName::VENUSAUR,
                (PokemonType::GRASS, PokemonType::POISON),
                &[Choices::TACKLE],
            ),
            make_pkmn(
                PokemonName::CHARIZARD,
                (PokemonType::FIRE, PokemonType::FLYING),
                &[Choices::TACKLE],
            ),
            make_pkmn(
                PokemonName::BLASTOISE,
                (PokemonType::WATER, PokemonType::TYPELESS),
                &[Choices::TACKLE],
            ),
            make_pkmn(
                PokemonName::PIKACHU,
                (PokemonType::ELECTRIC, PokemonType::TYPELESS),
                &[Choices::TACKLE],
            ),
            make_pkmn(
                PokemonName::SNORLAX,
                (PokemonType::NORMAL, PokemonType::TYPELESS),
                &[Choices::TACKLE],
            ),
            make_pkmn(
                PokemonName::GENGAR,
                (PokemonType::GHOST, PokemonType::POISON),
                &[Choices::TACKLE],
            ),
        ])
    };
    let mut state = make_state(team(), team());
    state.team_preview = true;

    let (s1_opts, s2_opts) = get_all_side_options(&state);
    assert_eq!(90, s1_opts.len());
    assert_eq!(90, s2_opts.len());
    for opt in &s1_opts {
        assert_eq!(SlotChoice::NONE, opt[1]);
        match opt[0].choice {
            MoveChoice::TeamPreviewDoubles([l0, l1, r0, r1]) => {
                assert!((l0 as usize) < (l1 as usize));
                assert!((r0 as usize) < (r1 as usize));
                let uniq: HashSet<PokemonIndex> = [l0, l1, r0, r1].iter().copied().collect();
                assert_eq!(4, uniq.len());
            }
            other => panic!("expected TeamPreviewDoubles, got {:?}", other),
        }
    }
    assert_codec_round_trip(&s1_opts, &state.side_one);
    assert_turn_invariants(&mut state, &s1_opts[0], &s2_opts[1]);

    assert_eq!(
        Ok([
            slot_choice(
                MoveChoice::TeamPreviewDoubles([P0, P2, P3, P5]),
                SlotTarget::None
            ),
            SlotChoice::NONE,
        ]),
        side_action_from_string("venusaur,blastoise,pikachu,gengar", &state.side_one)
    );
    assert!(side_action_from_string("blastoise,venusaur,pikachu,gengar", &state.side_one).is_err());
    assert!(side_action_from_string("venusaur,blastoise,gengar,pikachu", &state.side_one).is_err());

    let mut fainted_lead_side = state.side_one.clone();
    fainted_lead_side.pokemon[P0].hp = 0;
    assert!(
        side_action_from_string("venusaur,charizard,blastoise,pikachu", &fainted_lead_side)
            .is_err()
    );

    for (faint_idx, expected) in [(P5, 30), (P4, 6), (P3, 3), (P2, 1), (P1, 1)] {
        state.side_one.pokemon[faint_idx].hp = 0;
        let (opts, _) = get_all_side_options(&state);
        assert_eq!(expected, opts.len());
        assert_codec_round_trip(&opts, &state.side_one);
    }
}

#[test]
#[cfg(not(feature = "gen4"))]
fn test_faint_replacement_two_fainted_one_and_two_bench() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P0].hp = 0;
    state.side_one.pokemon[P1].hp = 0;

    let (s1_opts, s2_opts) = get_all_side_options(&state);
    assert_eq!(
        vec![
            [
                slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
                SlotChoice::NONE,
            ],
            [
                SlotChoice::NONE,
                slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
            ],
        ],
        s1_opts
    );
    assert_eq!(vec![[SlotChoice::NONE, SlotChoice::NONE]], s2_opts);
    assert_codec_round_trip(&s1_opts, &state.side_one);
    assert_codec_round_trip(&s2_opts, &state.side_two);
    assert_turn_invariants(&mut state, &s1_opts[0], &s2_opts[0]);
    assert_turn_invariants(&mut state, &s1_opts[1], &s2_opts[0]);

    state.side_one.pokemon[P3].hp = 150;
    let (s1_two, _) = get_all_side_options(&state);
    assert_eq!(
        vec![
            [
                slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
                slot_choice(MoveChoice::Switch(P3), SlotTarget::None),
            ],
            [
                slot_choice(MoveChoice::Switch(P3), SlotTarget::None),
                slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
            ],
        ],
        s1_two
    );
    assert_codec_round_trip(&s1_two, &state.side_one);
}

#[test]
fn test_pending_pivot_force_switch() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P3].hp = 150;
    state.side_one.slot_b.as_mut().unwrap().force_switch = true;
    state.side_two.switch_out_move_second_saved_move = Choices::TACKLE;
    state.side_two.saved_move_target = SlotTarget::Foe(0);

    let (s1_opts, s2_opts) = get_all_side_options(&state);
    assert_eq!(
        vec![
            [
                SlotChoice::NONE,
                slot_choice(MoveChoice::Switch(P2), SlotTarget::None),
            ],
            [
                SlotChoice::NONE,
                slot_choice(MoveChoice::Switch(P3), SlotTarget::None),
            ],
        ],
        s1_opts
    );
    assert_eq!(vec![[SlotChoice::NONE, SlotChoice::NONE]], s2_opts);
    assert_codec_round_trip(&s1_opts, &state.side_one);
    assert_codec_round_trip(&s2_opts, &state.side_two);
    assert_turn_invariants(&mut state, &s1_opts[0], &s2_opts[0]);
}

#[test]
fn test_empty_slot_cannot_act_or_be_targeted() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P1].hp = 0;
    state.side_one.pokemon[P2].hp = 0;
    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::TACKLE, Choices::HELPINGHAND, Choices::ACUPRESSURE],
    );

    let (s1_opts, _) = get_all_side_options(&state);
    assert_codec_round_trip(&s1_opts, &state.side_one);
    let texts: Vec<String> = s1_opts
        .iter()
        .map(|a| side_action_to_string(a, &state.side_one))
        .collect();
    assert_eq!(
        vec![
            "tackle,0;none",
            "tackle,1;none",
            "helpinghand,-2;none",
            "acupressure,-1;none",
        ],
        texts
    );
}

#[test]
fn test_root_options_force_trapped_and_slow_uturn() {
    let mut state = base_doubles_state();
    state.side_one.force_trapped = true;

    let (non_root, _) = get_all_side_options(&state);
    let (root, _) = root_get_all_side_options(&state);
    assert!(non_root
        .iter()
        .any(|a| matches!(a[0].choice, MoveChoice::Switch(_))));
    assert!(root
        .iter()
        .all(|a| !matches!(a[0].choice, MoveChoice::Switch(_))));
    assert!(root
        .iter()
        .any(|a| matches!(a[1].choice, MoveChoice::Switch(_))));
    assert_codec_round_trip(&root, &state.side_one);

    state.side_one.force_trapped = false;
    state.side_one.slot_b.as_mut().unwrap().slow_uturn_move = true;
    let (root_uturn, _) = root_get_all_side_options(&state);
    assert!(root_uturn
        .iter()
        .any(|a| matches!(a[0].choice, MoveChoice::Switch(_))));
    assert!(root_uturn
        .iter()
        .all(|a| !matches!(a[1].choice, MoveChoice::Switch(_))));
    assert_codec_round_trip(&root_uturn, &state.side_one);
}

#[test]
fn test_pruning_reduces_joint_action_product() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[Choices::SWORDSDANCE],
    );
    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::CHARIZARD,
        (PokemonType::FIRE, PokemonType::FLYING),
        &[Choices::PROTECT],
    );
    state.side_one.pokemon[P0].item = Items::VENUSAURITE;
    state.side_one.pokemon[P1].item = Items::CHARIZARDITEX;

    let (opts, _) = get_all_side_options(&state);
    let slot0_unique: HashSet<SlotChoice> = opts.iter().map(|a| a[0]).collect();
    let slot1_unique: HashSet<SlotChoice> = opts.iter().map(|a| a[1]).collect();
    let unpruned_product = slot0_unique.len() * slot1_unique.len();
    assert_eq!(9, unpruned_product);
    assert_eq!(7, opts.len());
    assert!(opts.len() < unpruned_product);
}

#[test]
fn test_branching_bound_per_slot_and_side() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P5].terastallized = false;
    for &idx in &[P0, P1, P2, P3, P4, P5] {
        state.side_one.pokemon[idx] = make_pkmn(
            PokemonName::VENUSAUR,
            (PokemonType::GRASS, PokemonType::POISON),
            &[
                Choices::TACKLE,
                Choices::SCRATCH,
                Choices::POUND,
                Choices::QUICKATTACK,
            ],
        );
    }
    state.side_one.pokemon[P0].item = Items::VENUSAURITE;
    state.side_one.pokemon[P1].item = Items::VENUSAURITE;

    let (opts, _) = get_all_side_options(&state);
    let bound = if cfg!(feature = "terastallization") {
        1600
    } else {
        784
    };
    assert!(opts.len() <= bound, "got {} > {}", opts.len(), bound);
}

#[test]
fn test_codec_rejects_malformed_inputs() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P0] = make_pkmn(
        PokemonName::VENUSAUR,
        (PokemonType::GRASS, PokemonType::POISON),
        &[
            Choices::TACKLE,
            Choices::HELPINGHAND,
            Choices::ACUPRESSURE,
            Choices::CURSE,
        ],
    );
    state.side_one.pokemon[P1] = make_pkmn(
        PokemonName::GENGAR,
        (PokemonType::GHOST, PokemonType::POISON),
        &[Choices::EARTHQUAKE, Choices::MEFIRST, Choices::CURSE],
    );
    let side = &state.side_one;

    let invalid_cases = [
        "",
        "none",
        "tackle,0",
        "switch blastoise",
        ";",
        "none;",
        ";none",
        "none;none;none",
        "tackle,0,1;none",
        "tackle,;none",
        ",0;none",
        "tackle,2;none",
        "tackle,-3;none",
        "tackle,999;none",
        "tackle,abc;none",
        "tackle,none;none",
        "tackle,-1;none",
        "none;mefirst,-1",
        "none;mefirst,-2",
        "helpinghand,0;none",
        "helpinghand,-1;none",
        "helpinghand;none",
        "acupressure,0;none",
        "acupressure;none",
        "tackle;none",
        "curse,0;none",
        "none;curse",
        "none;earthquake,0",
        "notamove,0;none",
        "none;none-mega",
        "none;none-tera",
        "none;none,0",
        "switch ;none",
        "switch blastoise extra;none",
        "switch blastoise,0;none",
        "switch unknownpkmn;none",
        "switch venusaur;none",
        "switch gengar;none",
        "switch pikachu;none",
        "blastoise;none",
        "tackle-mega,0;none",
        "tackle-mega-tera,0;none",
        "switch blastoise;switch blastoise",
        "venusaur,gengar,blastoise",
        "venusaur,gengar,blastoise,pikachu,snorlax",
        "venusaur,venusaur,blastoise,pikachu",
        "venusaur,gengar,blastoise,notapkmn",
        "venusaur,gengar,blastoise,",
        "gengar,venusaur,blastoise,pikachu",
        "venusaur,gengar,blastoise,snorlax",
        "é;none",
        "tackle,٣;none",
        "switch é;none",
        "é,gengar,blastoise,pikachu",
    ];
    for input in &invalid_cases {
        assert!(
            side_action_from_string(input, side).is_err(),
            "expected Err for '{}'",
            input
        );
    }

    let mut mega_side = state.side_one.clone();
    mega_side.pokemon[P5].terastallized = false;
    mega_side.pokemon[P0].item = Items::VENUSAURITE;
    mega_side.pokemon[P1].item = Items::GENGARITE;
    assert!(side_action_from_string("tackle-mega,0;earthquake-mega", &mega_side).is_err());
    assert!(side_action_from_string("none;earthquake-mega", &mega_side).is_ok());
    assert!(side_action_from_string("none;none-mega", &mega_side)
        .unwrap_err()
        .contains("empty move slot"));
    if cfg!(feature = "terastallization") {
        assert!(side_action_from_string("none;earthquake-tera", &mega_side).is_ok());
        assert!(side_action_from_string("none;none-tera", &mega_side)
            .unwrap_err()
            .contains("empty move slot"));
    } else {
        assert!(side_action_from_string("none;none-tera", &mega_side).is_err());
    }

    let mut empty_side = state.side_one.clone();
    empty_side.pokemon[P1].hp = 0;
    empty_side.pokemon[P2].hp = 0;
    for input in [
        "tackle,0;earthquake",
        "tackle,0;switch blastoise",
        "tackle,-2;none",
        "acupressure,-2;none",
    ] {
        assert!(
            side_action_from_string(input, &empty_side).is_err(),
            "expected Err on empty slot for '{}'",
            input
        );
    }
    assert!(side_action_from_string("tackle,0;none", &empty_side).is_ok());
    assert!(side_action_from_string("helpinghand,-2;none", &empty_side).is_ok());
}

#[test]
fn pollen_puff_under_heal_block_omits_ally_target_and_keeps_foes() {
    let mut state = base_doubles_state();
    state.side_one.pokemon[P0].replace_move(M0, Choices::POLLENPUFF);
    state.side_one.pokemon[P0].moves[&M1].id = Choices::NONE;
    state.side_one.pokemon[P0].moves[&M1].disabled = true;
    state.side_one.pokemon[P1].replace_move(M0, Choices::PROTECT);
    state.side_one.pokemon[P1].moves[&M1].id = Choices::NONE;
    state.side_one.pokemon[P1].moves[&M1].disabled = true;
    state.side_one.pokemon[P2].hp = 0;

    let (normal_s1, _) = get_all_side_options(&state);
    let normal_slot0: HashSet<SlotTarget> = normal_s1.iter().map(|a| a[0].target).collect();
    assert_eq!(
        normal_slot0,
        HashSet::from([SlotTarget::Foe(0), SlotTarget::Foe(1), SlotTarget::Own(1)])
    );
    assert!(side_action_from_string("pollenpuff,-2;protect", &state.side_one).is_ok());

    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::HEALBLOCK);
    let (partner_blocked_s1, _) = get_all_side_options(&state);
    let partner_blocked_slot0: HashSet<SlotTarget> =
        partner_blocked_s1.iter().map(|a| a[0].target).collect();
    assert_eq!(
        partner_blocked_slot0,
        HashSet::from([SlotTarget::Foe(0), SlotTarget::Foe(1), SlotTarget::Own(1)])
    );

    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HEALBLOCK);
    let (blocked_s1, _) = get_all_side_options(&state);
    let blocked_slot0: HashSet<SlotTarget> = blocked_s1.iter().map(|a| a[0].target).collect();
    assert_eq!(
        blocked_slot0,
        HashSet::from([SlotTarget::Foe(0), SlotTarget::Foe(1)])
    );
    assert!(side_action_from_string("pollenpuff,-2;protect", &state.side_one).is_err());
    for action_text in ["pollenpuff,0;protect", "pollenpuff,1;protect"] {
        let parsed = side_action_from_string(action_text, &state.side_one).unwrap();
        assert_eq!(side_action_to_string(&parsed, &state.side_one), action_text);
    }
}

#[test]
fn adjacent_ally_moves_offered_and_parsed_with_fainted_partner() {
    for (move_id, name) in [
        (Choices::HELPINGHAND, "helpinghand"),
        (Choices::COACHING, "coaching"),
        (Choices::AROMATICMIST, "aromaticmist"),
        (Choices::DRAGONCHEER, "dragoncheer"),
        (Choices::HOLDHANDS, "holdhands"),
    ] {
        let mut state = base_doubles_state();
        state.side_one.pokemon[P0].replace_move(M0, move_id);
        state.side_one.pokemon[P0].replace_move(M1, Choices::TACKLE);
        state.side_one.pokemon[P1].hp = 0;
        state.side_one.pokemon[P2].hp = 0;

        let expected = format!("{name},-2;none");
        let (s1_opts, _) = get_all_side_options(&state);
        let texts: Vec<String> = s1_opts
            .iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect();
        assert!(
            texts.contains(&expected),
            "missing {} in {:?}",
            expected,
            texts
        );
        let parsed = side_action_from_string(&expected, &state.side_one).unwrap();
        assert_eq!(side_action_to_string(&parsed, &state.side_one), expected);

        state.side_one.pokemon[P0].item = Items::CHOICESCARF;
        state.side_one.pokemon[P0].moves[&M1].disabled = true;
        let (locked_opts, _) = get_all_side_options(&state);
        let locked_texts: Vec<String> = locked_opts
            .iter()
            .map(|a| side_action_to_string(a, &state.side_one))
            .collect();
        assert_eq!(locked_texts, vec![expected]);
    }

    let mut slot1_only = base_doubles_state();
    slot1_only.side_one.pokemon[P0].hp = 0;
    slot1_only.side_one.pokemon[P2].hp = 0;
    slot1_only.side_one.pokemon[P1].replace_move(M0, Choices::HELPINGHAND);
    slot1_only.side_one.pokemon[P1].moves[&M1].id = Choices::NONE;
    slot1_only.side_one.pokemon[P1].moves[&M1].disabled = true;
    let (opts, _) = get_all_side_options(&slot1_only);
    let texts: Vec<String> = opts
        .iter()
        .map(|a| side_action_to_string(a, &slot1_only.side_one))
        .collect();
    assert_eq!(texts, vec!["none;helpinghand,-1".to_string()]);
    assert!(side_action_from_string("none;helpinghand,-1", &slot1_only.side_one).is_ok());
}
