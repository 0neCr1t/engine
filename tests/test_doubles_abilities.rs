#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MoveTarget, MOVES};
use poke_engine::decision::{generate_instructions_from_side_actions, get_all_side_options};
use poke_engine::engine::abilities::{
    ability_after_damage_hit, ability_end_of_turn, ability_end_of_turn_branches,
    ability_on_ally_use_item, ability_on_faint, ability_on_side_condition_start,
    ability_on_switch_in, ability_on_switch_in_at_branches, ability_on_switch_in_branches,
    ability_on_switch_out, absorbs_type_with_spa_boost, collect_dancer_activations,
    extra_pressure_pp, foe_has_unnerve, is_commanded, is_commanding,
    lightning_rod_or_storm_drain_absorbs, neutralizing_gas_active, order_up_boost_stat,
    side_has_aroma_veil, veil_blocks_volatile, Abilities, DancerActivation, HEALER_CHANCE,
    WEATHER_ABILITY_TURNS,
};
use poke_engine::engine::damage_calc::{calculate_damage, DamageRolls};
use poke_engine::engine::generate_instructions::{apply_boost_focused, immune_to_status};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Terrain, Weather,
};
#[cfg(any(feature = "gen9", feature = "champions"))]
use poke_engine::instruction::ChangeItemInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeSideConditionInstruction, ChangeTerrain, ChangeWeather, DamageInstruction,
    DecrementPPInstruction, FormeChangeInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions, SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex,
    PokemonNature, PokemonSideCondition, PokemonStatus, PokemonType, Side, SideReference, State,
};

fn make_pkmn(id: PokemonName, ability: Abilities, hp: i16) -> Pokemon {
    Pokemon {
        id,
        ability,
        base_ability: ability,
        hp,
        maxhp: hp.max(200),
        attack: 120,
        defense: 100,
        special_attack: 120,
        special_defense: 100,
        speed: 100,
        types: (PokemonType::NORMAL, PokemonType::TYPELESS),
        base_types: (PokemonType::NORMAL, PokemonType::TYPELESS),
        ..Pokemon::default()
    }
}

fn make_side(p0: Pokemon, p1: Pokemon) -> Side {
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

fn make_state(s1: Side, s2: Side) -> State {
    let state = State {
        side_one: s1,
        side_two: s2,
        ..State::default()
    };
    state.validate().unwrap();
    state
}

fn assert_round_trip(state: &mut State, before: &str, ins: &StateInstructions) {
    state.reverse_instructions(&ins.instruction_list);
    assert_eq!(before, state.serialize(), "reverse did not restore state");
    state.apply_instructions(&ins.instruction_list);
    let after = state.serialize();
    state.reverse_instructions(&ins.instruction_list);
    assert_eq!(before, state.serialize(), "second reverse mismatch");
    state.apply_instructions(&ins.instruction_list);
    assert_eq!(after, state.serialize(), "replay mismatch");
}

fn pos(side: SideReference, slot: usize) -> BattlePosition {
    BattlePosition { side, slot }
}

#[test]
fn test_intimidate_both_foes_and_immunities() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    assert_round_trip(&mut state, &before, &ins);

    for (ab, item) in [
        (Abilities::CLEARBODY, Items::NONE),
        (Abilities::WHITESMOKE, Items::NONE),
        (Abilities::FULLMETALBODY, Items::NONE),
        (Abilities::HYPERCUTTER, Items::NONE),
        (Abilities::NONE, Items::CLEARAMULET),
    ] {
        let mut foe1 = make_pkmn(PokemonName::METAGROSS, ab, 200);
        foe1.item = item;
        let mut st = make_state(
            make_side(
                make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
                make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            ),
            make_side(make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200), foe1),
        );
        let b = st.serialize();
        let mut i = StateInstructions::default();
        ability_on_switch_in(&mut st, &SideReference::SideOne, &mut i);
        assert_eq!(st.side_two.attack_boost, -1);
        assert_eq!(
            st.side_two.slot_b.as_ref().unwrap().attack_boost,
            0,
            "failed immunity for {:?}/{:?}",
            ab,
            item
        );
        assert_round_trip(&mut st, &b, &i);
    }
}

#[test]
fn test_intimidate_mirror_armor_guard_dog_defiant_competitive() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::OKIDOGI, Abilities::GUARDDOG, 200),
            make_pkmn(PokemonName::CORVIKNIGHT, Abilities::MIRRORARMOR, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_two.attack_boost, 1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, 0);
    assert_eq!(state.side_one.attack_boost, -1);
    assert_round_trip(&mut state, &before, &ins);

    let mut state2 = make_state(
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::KINGAMBIT, Abilities::DEFIANT, 200),
            make_pkmn(PokemonName::MILOTIC, Abilities::COMPETITIVE, 200),
        ),
    );
    let before2 = state2.serialize();
    let mut ins2 = StateInstructions::default();
    ability_on_switch_in(&mut state2, &SideReference::SideOne, &mut ins2);
    assert_eq!(state2.side_two.attack_boost, 1);
    assert_eq!(state2.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    assert_eq!(
        state2
            .side_two
            .slot_b
            .as_ref()
            .unwrap()
            .special_attack_boost,
        2
    );
    assert_round_trip(&mut state2, &before2, &ins2);
}

#[test]
fn test_intimidate_gen8_immunities_and_rattled() {
    for immune_ab in [
        Abilities::INNERFOCUS,
        Abilities::OBLIVIOUS,
        Abilities::OWNTEMPO,
        Abilities::SCRAPPY,
    ] {
        let mut state = make_state(
            make_side(
                make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
                make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            ),
            make_side(
                make_pkmn(PokemonName::DRAGONITE, immune_ab, 200),
                make_pkmn(PokemonName::DUNSPARCE, Abilities::RATTLED, 200),
            ),
        );
        let before = state.serialize();
        let mut ins = StateInstructions::default();
        ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
        #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
        {
            assert_eq!(state.side_two.attack_boost, 0);
            assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
            assert_eq!(state.side_two.slot_b.as_ref().unwrap().speed_boost, 1);
        }
        #[cfg(not(any(feature = "gen8", feature = "gen9", feature = "champions")))]
        {
            assert_eq!(state.side_two.attack_boost, -1);
            assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
            assert_eq!(state.side_two.slot_b.as_ref().unwrap().speed_boost, 0);
        }
        assert_round_trip(&mut state, &before, &ins);
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn test_intimidate_adrenaline_orb_blocked_and_clamped() {
    let mut f0 = make_pkmn(PokemonName::METAGROSS, Abilities::CLEARBODY, 200);
    f0.item = Items::ADRENALINEORB;
    let mut f1 = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200);
    f1.item = Items::ADRENALINEORB;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(f0, f1),
    );
    state.side_two.slot_b.as_mut().unwrap().attack_boost = -6;
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);

    assert_eq!(state.side_two.attack_boost, 0);
    assert_eq!(state.side_two.speed_boost, 1);
    assert_eq!(state.side_two.pokemon[PokemonIndex::P0].item, Items::NONE);

    assert_eq!(state.side_two.slot_b.as_ref().unwrap().speed_boost, 0);
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P1].item,
        Items::ADRENALINEORB
    );
    assert_round_trip(&mut state, &before, &ins);
}

#[test]
fn test_supersweet_syrup_both_foes() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DIPPLIN, Abilities::SUPERSWEETSYRUP, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::METAGROSS, Abilities::CLEARBODY, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_two.evasion_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().evasion_boost, 0);
    assert_round_trip(&mut state, &before, &ins);
}

#[test]
fn test_trace_uniform_branches_and_notrace() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::GARDEVOIR, Abilities::TRACE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::LATIOS, Abilities::LEVITATE, 200),
        ),
    );
    let before = state.serialize();
    let branches = ability_on_switch_in_branches(
        &mut state,
        &SideReference::SideOne,
        &StateInstructions::default(),
    );
    assert_eq!(state.serialize(), before);
    assert_eq!(branches.len(), 2);
    let total_pct: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total_pct - 100.0).abs() < 1e-3);
    for b in &branches {
        assert!((b.percentage - 50.0).abs() < 1e-3);
        state.apply_instructions(&b.instruction_list);
        let ab = state.side_one.get_active_immutable().ability;
        assert!(ab == Abilities::INTIMIDATE || ab == Abilities::LEVITATE);
        if ab == Abilities::INTIMIDATE {
            assert_eq!(state.side_two.attack_boost, -1);
            assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
        }
        state.reverse_instructions(&b.instruction_list);
        assert_eq!(state.serialize(), before);
    }

    let mut state2 = make_state(
        make_side(
            make_pkmn(PokemonName::GARDEVOIR, Abilities::TRACE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::ARCEUS, Abilities::MULTITYPE, 200),
            make_pkmn(PokemonName::LATIOS, Abilities::LEVITATE, 200),
        ),
    );
    let before2 = state2.serialize();
    let branches2 = ability_on_switch_in_branches(
        &mut state2,
        &SideReference::SideOne,
        &StateInstructions::default(),
    );
    let total2: f32 = branches2.iter().map(|b| b.percentage).sum();
    assert!((total2 - 100.0).abs() < 1e-3);
    assert_eq!(branches2.len(), 1);
    state2.apply_instructions(&branches2[0].instruction_list);
    assert_eq!(
        state2.side_one.get_active_immutable().ability,
        Abilities::LEVITATE
    );
    state2.reverse_instructions(&branches2[0].instruction_list);
    assert_eq!(state2.serialize(), before2);
}

#[test]
fn test_download_sums_both_foes() {
    let mut blissey = make_pkmn(PokemonName::BLISSEY, Abilities::NONE, 200);
    blissey.defense = 30;
    blissey.special_defense = 200;
    let mut cloyster = make_pkmn(PokemonName::CLOYSTER, Abilities::NONE, 200);
    cloyster.defense = 250;
    cloyster.special_defense = 50;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::PORYGON2, Abilities::DOWNLOAD, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(blissey, cloyster),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.special_attack_boost, 1);
    assert_eq!(state.side_one.attack_boost, 0);
    assert_round_trip(&mut state, &before, &ins);

    #[cfg(feature = "gen4")]
    {
        state.reverse_instructions(&ins.instruction_list);
        state
            .side_two
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        let b4 = state.serialize();
        let mut i4 = StateInstructions::default();
        ability_on_switch_in(&mut state, &SideReference::SideOne, &mut i4);
        assert_eq!(state.side_one.attack_boost, 1);
        assert_eq!(state.side_one.special_attack_boost, 0);
        assert_round_trip(&mut state, &b4, &i4);
    }
}

#[test]
fn test_frisk_is_noop() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DUSCLOPS, Abilities::FRISK, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert!(ins.instruction_list.is_empty());
    assert_eq!(state.serialize(), before);
}

#[test]
fn test_unnerve_and_as_one_both_foes() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            make_pkmn(PokemonName::TYRANITAR, Abilities::UNNERVE, 200),
        ),
    );
    assert!(foe_has_unnerve(&state, &SideReference::SideOne));
    assert!(!foe_has_unnerve(&state, &SideReference::SideTwo));

    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    assert!(!foe_has_unnerve(&state, &SideReference::SideOne));
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ASONESPECTRIER;
    assert!(foe_has_unnerve(&state, &SideReference::SideOne));

    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    assert!(!foe_has_unnerve(&state, &SideReference::SideOne));
}

#[test]
fn test_neutralizing_gas_global_suppression_and_end_restart() {
    let mut weezing = make_pkmn(PokemonName::WEEZING, Abilities::NEUTRALIZINGGAS, 200);
    weezing.speed = 60;
    let mut regigigas = make_pkmn(PokemonName::REGIGIGAS, Abilities::SLOWSTART, 200);
    regigigas.speed = 100;
    let mut incin = make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200);
    incin.speed = 110;
    let mut torkoal = make_pkmn(PokemonName::TORKOAL, Abilities::DROUGHT, 200);
    torkoal.speed = 40;

    let mut state = make_state(make_side(regigigas, weezing), make_side(incin, torkoal));
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SLOWSTART);
    state.side_one.volatile_status_durations.slowstart = 5;
    assert!(neutralizing_gas_active(&state));

    let b_enter = state.serialize();
    let mut ins_enter = StateInstructions::default();
    state.side_one.swap_slots();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins_enter);
    state.side_one.swap_slots();
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART));
    assert_eq!(state.side_one.volatile_status_durations.slowstart, 0);

    let mut ins_suppressed = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideTwo, &mut ins_suppressed);
    assert!(ins_suppressed.instruction_list.is_empty());

    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    let b_faint = state.serialize();
    let mut ins_faint = StateInstructions::default();
    ability_on_faint(&mut state, &pos(SideReference::SideOne, 1), &mut ins_faint);
    assert!(!neutralizing_gas_active(&state));
    assert_eq!(state.side_one.attack_boost, -1);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART));
    assert_eq!(state.weather.weather_type, Weather::SUN);
    assert_round_trip(&mut state, &b_faint, &ins_faint);
    let _ = b_enter;
}

#[test]
fn test_air_lock_cloud_nine_global_weather_suppression() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::CHARIZARD, Abilities::NONE, 200),
            make_pkmn(PokemonName::GOLDUCK, Abilities::CLOUDNINE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::VENUSAUR, Abilities::CHLOROPHYLL, 200),
            make_pkmn(PokemonName::FLUTTERMANE, Abilities::PROTOSYNTHESIS, 200),
        ),
    );
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;

    assert_eq!(state.get_weather(), Weather::NONE);
    assert!(!state.weather_is_active(&Weather::SUN));

    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    assert_eq!(state.get_weather(), Weather::SUN);
    assert!(state.weather_is_active(&Weather::SUN));

    state.side_one.pokemon[PokemonIndex::P1].hp = 200;
    assert!(!state.weather_is_active(&Weather::SUN));
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::NEUTRALIZINGGAS;
    assert!(state.weather_is_active(&Weather::SUN));
}

#[test]
fn test_imposter_copies_opposite_foe_and_reverts_on_switch_out() {
    let mut foe0 = make_pkmn(PokemonName::PIKACHU, Abilities::STATIC, 180);
    foe0.types = (PokemonType::ELECTRIC, PokemonType::TYPELESS);
    foe0.attack = 90;
    let mut foe1 = make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 220);
    foe1.types = (PokemonType::FIRE, PokemonType::DARK);
    foe1.attack = 175;
    foe1.speed = 88;

    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150),
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
        make_side(foe0, foe1),
    );
    state.side_two.slot_b.as_mut().unwrap().attack_boost = 2;
    let before = state.serialize();

    let branches = ability_on_switch_in_at_branches(
        &mut state,
        &pos(SideReference::SideOne, 0),
        &StateInstructions::default(),
    );
    assert_eq!(branches.len(), 1);
    state.apply_instructions(&branches[0].instruction_list);
    let ditto = state.side_one.get_active_immutable();
    assert_eq!(ditto.id, PokemonName::INCINEROAR);
    assert_eq!(ditto.types, (PokemonType::FIRE, PokemonType::DARK));
    assert_eq!(ditto.attack, 175);
    assert_eq!(ditto.speed, 88);
    assert_eq!(ditto.hp, 150);
    assert_eq!(ditto.ability, Abilities::INTIMIDATE);
    assert_eq!(state.side_one.attack_boost, 2);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORMED));
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, 1);

    let b_out = state.serialize();
    let mut out_ins = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut out_ins);
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::DITTO);
    assert_eq!(
        state.side_one.get_active_immutable().ability,
        Abilities::IMPOSTER
    );
    assert_round_trip(&mut state, &b_out, &out_ins);
    state.reverse_instructions(&out_ins.instruction_list);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(state.serialize(), before);
}

#[test]
fn test_healer_end_of_turn_branches() {
    let mut ally = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200);
    ally.status = PokemonStatus::BURN;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::BLISSEY, Abilities::HEALER, 200),
            ally,
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let branches = ability_end_of_turn_branches(
        &mut state,
        &SideReference::SideOne,
        &StateInstructions::default(),
    );
    assert_eq!(state.serialize(), before);
    assert_eq!(branches.len(), 2);
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total - 100.0).abs() < 1e-3);
    #[cfg(feature = "champions")]
    assert!((HEALER_CHANCE - 0.5).abs() < 1e-6);
    #[cfg(not(feature = "champions"))]
    assert!((HEALER_CHANCE - 0.3).abs() < 1e-6);
    assert!((branches[0].percentage - 100.0 * HEALER_CHANCE).abs() < 1e-3);

    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(
        state.side_one.pokemon[PokemonIndex::P1].status,
        PokemonStatus::NONE
    );
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(state.serialize(), before);
}

#[test]
fn test_costar_hospitality_curious_medicine() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::FLAMIGO, Abilities::COSTAR, 200),
            make_pkmn(PokemonName::DONDOZO, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    state.side_one.slot_b.as_mut().unwrap().attack_boost = 2;
    state.side_one.slot_b.as_mut().unwrap().speed_boost = -1;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::FOCUSENERGY);
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.attack_boost, 2);
    assert_eq!(state.side_one.speed_boost, -1);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FOCUSENERGY));
    assert_round_trip(&mut state, &before, &ins);

    let mut damaged_ally = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 100);
    damaged_ally.maxhp = 200;
    let mut st_hosp = make_state(
        make_side(
            make_pkmn(PokemonName::SINISTCHA, Abilities::HOSPITALITY, 200),
            damaged_ally,
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let b_h = st_hosp.serialize();
    let mut i_h = StateInstructions::default();
    ability_on_switch_in(&mut st_hosp, &SideReference::SideOne, &mut i_h);
    assert_eq!(st_hosp.side_one.pokemon[PokemonIndex::P1].hp, 150);
    assert_round_trip(&mut st_hosp, &b_h, &i_h);

    let mut st_cm = make_state(
        make_side(
            make_pkmn(PokemonName::SLOWKINGGALAR, Abilities::CURIOUSMEDICINE, 200),
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    st_cm.side_one.slot_b.as_mut().unwrap().special_attack_boost = -2;
    st_cm.side_one.slot_b.as_mut().unwrap().defense_boost = 3;
    let b_cm = st_cm.serialize();
    let mut i_cm = StateInstructions::default();
    ability_on_switch_in(&mut st_cm, &SideReference::SideOne, &mut i_cm);
    assert_eq!(
        st_cm.side_one.slot_b.as_ref().unwrap().special_attack_boost,
        0
    );
    assert_eq!(st_cm.side_one.slot_b.as_ref().unwrap().defense_boost, 0);
    assert_round_trip(&mut st_cm, &b_cm, &i_cm);
}

#[test]
fn test_ally_veils_status_boosts_and_volatiles() {
    let mut poisoned_ally = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200);
    poisoned_ally.status = PokemonStatus::TOXIC;
    let mut st_pv = make_state(
        make_side(
            make_pkmn(PokemonName::WEEZINGGALAR, Abilities::PASTELVEIL, 200),
            poisoned_ally,
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let b_pv = st_pv.serialize();
    let mut i_pv = StateInstructions::default();
    ability_on_switch_in(&mut st_pv, &SideReference::SideOne, &mut i_pv);
    assert_eq!(
        st_pv.side_one.pokemon[PokemonIndex::P1].status,
        PokemonStatus::NONE
    );
    assert_round_trip(&mut st_pv, &b_pv, &i_pv);

    st_pv.side_one.swap_slots();
    assert!(immune_to_status(
        &st_pv,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::POISON
    ));
    assert!(immune_to_status(
        &st_pv,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::TOXIC
    ));
    st_pv.side_one.swap_slots();

    let st_sv = make_state(
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::ALCREMIE, Abilities::SWEETVEIL, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::AROMATISSE, Abilities::AROMAVEIL, 200),
        ),
    );
    assert!(immune_to_status(
        &st_sv,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::SLEEP
    ));
    assert!(veil_blocks_volatile(
        &st_sv,
        &SideReference::SideOne,
        PokemonVolatileStatus::YAWN
    ));
    assert!(side_has_aroma_veil(&st_sv, &SideReference::SideTwo));
    assert!(veil_blocks_volatile(
        &st_sv,
        &SideReference::SideTwo,
        PokemonVolatileStatus::TAUNT
    ));
    assert!(veil_blocks_volatile(
        &st_sv,
        &SideReference::SideTwo,
        PokemonVolatileStatus::ENCORE
    ));

    let mut grass_ally = make_pkmn(PokemonName::RILLABOOM, Abilities::NONE, 200);
    grass_ally.types = (PokemonType::GRASS, PokemonType::TYPELESS);
    let mut st_fv = make_state(
        make_side(
            grass_ally,
            make_pkmn(PokemonName::COMFEY, Abilities::FLOWERVEIL, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    {
        assert!(immune_to_status(
            &st_fv,
            &MoveTarget::Opponent,
            &SideReference::SideOne,
            &PokemonStatus::BURN
        ));
        assert!(!immune_to_status(
            &st_fv,
            &MoveTarget::User,
            &SideReference::SideOne,
            &PokemonStatus::SLEEP
        ));
        let mut b_ins = StateInstructions::default();
        assert!(!apply_boost_focused(
            &mut st_fv,
            &PokemonBoostableStat::Attack,
            &-1,
            &SideReference::SideTwo,
            &SideReference::SideOne,
            &mut b_ins
        ));
        assert_eq!(st_fv.side_one.attack_boost, 0);
    }
    let _ = &mut st_fv;
}

#[test]
fn test_commander_activation_cleanup_and_order_up() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DONDOZO, Abilities::UNAWARE, 250),
            make_pkmn(PokemonName::TATSUGIRIDROOPY, Abilities::COMMANDER, 180),
        ),
        make_side(
            make_pkmn(PokemonName::ESPATHRA, Abilities::OPPORTUNIST, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
    );
    state.side_one.pokemon[PokemonIndex::P2] =
        make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200);
    state.side_one.slot_b.as_mut().unwrap().active_index = PokemonIndex::P2;
    play_turn(
        &mut state,
        [
            SlotChoice::NONE,
            slot(MoveChoice::Switch(PokemonIndex::P1), SlotTarget::None),
        ],
        [SlotChoice::NONE; 2],
    );

    assert!(is_commanded(&state, &pos(SideReference::SideOne, 0)));
    assert!(is_commanding(&state, &pos(SideReference::SideOne, 1)));
    assert_eq!(state.side_one.attack_boost, 2);
    assert_eq!(state.side_one.defense_boost, 2);
    assert_eq!(state.side_one.special_attack_boost, 2);
    assert_eq!(state.side_one.special_defense_boost, 2);
    assert_eq!(state.side_one.speed_boost, 2);
    assert_eq!(state.side_two.attack_boost, 2);
    assert_eq!(state.side_two.speed_boost, 2);
    assert_eq!(
        order_up_boost_stat(&state, &SideReference::SideOne),
        Some(PokemonBoostableStat::Defense)
    );

    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    #[cfg(feature = "champions")]
    assert_eq!(order_up_boost_stat(&state, &SideReference::SideOne), None);
    #[cfg(not(feature = "champions"))]
    assert_eq!(
        order_up_boost_stat(&state, &SideReference::SideOne),
        Some(PokemonBoostableStat::Defense)
    );
    state.side_one.pokemon[PokemonIndex::P1].hp = 180;

    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    let b_faint = state.serialize();
    let mut i_faint = StateInstructions::default();
    ability_on_faint(&mut state, &pos(SideReference::SideOne, 0), &mut i_faint);
    assert!(!is_commanding(&state, &pos(SideReference::SideOne, 1)));
    assert_round_trip(&mut state, &b_faint, &i_faint);
}

#[test]
fn test_wind_rider_and_wind_power() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::BRAMBLEGHAST, Abilities::WINDRIDER, 200),
            make_pkmn(PokemonName::KILOWATTREL, Abilities::WINDPOWER, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_side_condition_start(
        &mut state,
        &SideReference::SideOne,
        PokemonSideCondition::Tailwind,
        &mut ins,
    );
    assert_eq!(state.side_one.attack_boost, 1);
    assert!(state
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CHARGE));
    assert_round_trip(&mut state, &before, &ins);

    let mut st2 = make_state(
        make_side(
            make_pkmn(PokemonName::BRAMBLEGHAST, Abilities::WINDRIDER, 200),
            make_pkmn(PokemonName::KILOWATTREL, Abilities::WINDPOWER, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    st2.side_one.side_conditions.tailwind = 4;
    let b2 = st2.serialize();
    let mut i2 = StateInstructions::default();
    ability_on_switch_in(&mut st2, &SideReference::SideOne, &mut i2);
    assert_eq!(st2.side_one.attack_boost, 1);
    assert_round_trip(&mut st2, &b2, &i2);

    let mut st3 = make_state(
        make_side(
            make_pkmn(PokemonName::TORNADUS, Abilities::NONE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::KILOWATTREL, Abilities::WINDPOWER, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let b3 = st3.serialize();
    let mut i3 = StateInstructions::default();
    let mut wind_choice = MOVES[&Choices::HEATWAVE].clone();
    wind_choice.flags.wind = true;
    ability_after_damage_hit(
        &mut st3,
        &mut wind_choice,
        &SideReference::SideOne,
        40,
        &mut i3,
    );
    assert!(st3
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CHARGE));
    assert_round_trip(&mut st3, &b3, &i3);
}

#[test]
fn test_opportunist_copies_positive_boosts_only() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            make_pkmn(PokemonName::ESPATHRA, Abilities::OPPORTUNIST, 200),
        ),
    );
    let user = &mut state.side_one.pokemon[PokemonIndex::P0];
    user.replace_move(PokemonMoveIndex::M0, Choices::SHELLSMASH);
    user.speed = 200;
    play_turn(
        &mut state,
        [use_move(SlotTarget::None), SlotChoice::NONE],
        [SlotChoice::NONE; 2],
    );
    let espathra = state.side_two.slot_b.as_ref().unwrap();
    assert_eq!(espathra.attack_boost, 2);
    assert_eq!(espathra.defense_boost, 0);
    assert_eq!(espathra.special_attack_boost, 2);
    assert_eq!(espathra.special_defense_boost, 0);
    assert_eq!(espathra.speed_boost, 2);
}

#[test]
fn test_dancer_collection_speed_order_and_targeting() {
    let mut slow_dancer = make_pkmn(PokemonName::ORICORIO, Abilities::DANCER, 200);
    slow_dancer.speed = 80;
    let mut fast_dancer = make_pkmn(PokemonName::ORICORIO, Abilities::DANCER, 200);
    fast_dancer.speed = 130;
    let state = make_state(
        make_side(
            make_pkmn(PokemonName::VOLCARONA, Abilities::NONE, 200),
            fast_dancer,
        ),
        make_side(
            slow_dancer,
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
    );
    let dance = MOVES[&Choices::FIERYDANCE].clone();
    let acts = collect_dancer_activations(
        &state,
        &pos(SideReference::SideOne, 0),
        &pos(SideReference::SideTwo, 1),
        &dance,
    );
    assert_eq!(
        acts,
        vec![
            DancerActivation {
                dancer: pos(SideReference::SideTwo, 0),
                target: pos(SideReference::SideOne, 0),
            },
            DancerActivation {
                dancer: pos(SideReference::SideOne, 1),
                target: pos(SideReference::SideTwo, 1),
            },
        ]
    );
    assert!(collect_dancer_activations(
        &state,
        &pos(SideReference::SideOne, 0),
        &pos(SideReference::SideTwo, 1),
        &MOVES[&Choices::TACKLE],
    )
    .is_empty());
}

#[test]
fn test_receiver_and_power_of_alchemy_copy_fainted_ally() {
    for ab in [Abilities::RECEIVER, Abilities::POWEROFALCHEMY] {
        let mut state = make_state(
            make_side(
                make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 0),
                make_pkmn(PokemonName::PASSIMIAN, ab, 200),
            ),
            make_side(
                make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
                make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            ),
        );
        let before = state.serialize();
        let mut ins = StateInstructions::default();
        ability_on_faint(&mut state, &pos(SideReference::SideOne, 0), &mut ins);
        assert_eq!(
            state.side_one.pokemon[PokemonIndex::P1].ability,
            Abilities::INTIMIDATE
        );
        assert_eq!(state.side_two.attack_boost, -1);
        assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
        assert_round_trip(&mut state, &before, &ins);
    }

    let mut st_wg = make_state(
        make_side(
            make_pkmn(PokemonName::SHEDINJA, Abilities::WONDERGUARD, 0),
            make_pkmn(PokemonName::PASSIMIAN, Abilities::RECEIVER, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let mut i_wg = StateInstructions::default();
    ability_on_faint(&mut st_wg, &pos(SideReference::SideOne, 0), &mut i_wg);
    assert_eq!(
        st_wg.side_one.pokemon[PokemonIndex::P1].ability,
        Abilities::RECEIVER
    );
}

#[test]
fn test_symbiosis_transfers_item_to_ally() {
    let mut oranguru = make_pkmn(PokemonName::ORANGURU, Abilities::SYMBIOSIS, 200);
    oranguru.item = Items::CHOICESPECS;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            oranguru,
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_ally_use_item(&mut state, &pos(SideReference::SideOne, 0), &mut ins);
    assert_eq!(
        state.side_one.pokemon[PokemonIndex::P0].item,
        Items::CHOICESPECS
    );
    assert_eq!(state.side_one.pokemon[PokemonIndex::P1].item, Items::NONE);
    assert_round_trip(&mut state, &before, &ins);
}

#[test]
fn test_perish_body_ignores_soundproof() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::KOMMOO, Abilities::SOUNDPROOF, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::CURSOLA, Abilities::PERISHBODY, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    let mut contact_move = MOVES[&Choices::TACKLE].clone();
    contact_move.flags.contact = true;
    ability_after_damage_hit(
        &mut state,
        &mut contact_move,
        &SideReference::SideOne,
        30,
        &mut ins,
    );
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH4));
    assert!(state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH4));
    assert_round_trip(&mut state, &before, &ins);
}

#[test]
fn test_victory_star_pressure_lightning_rod_damp_strong_weather_and_cotton_down() {
    let mut st_vs = make_state(
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::VICTINI, Abilities::VICTORYSTAR, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    st_vs
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::HYDROPUMP);
    st_vs.side_one.get_active().moves[&PokemonMoveIndex::M0].pp = 12;
    let actions = [use_move(SlotTarget::Foe(0)), SlotChoice::NONE];
    let idle = [SlotChoice::NONE; 2];
    for (user, partner) in [
        (Abilities::NONE, Abilities::VICTORYSTAR),
        (Abilities::VICTORYSTAR, Abilities::NONE),
    ] {
        st_vs.side_one.get_active().ability = user;
        st_vs.side_one.pokemon[PokemonIndex::P1].ability = partner;
        let before = st_vs.serialize();
        let branches = generate_instructions_from_side_actions(&mut st_vs, &actions, &idle, false);
        assert_eq!(st_vs.serialize(), before);
        assert_eq!(branches.len(), 2);
        let hit = branches
            .iter()
            .find(|branch| {
                branch.instruction_list.iter().any(|instruction| {
                    matches!(
                        instruction,
                        Instruction::Damage(DamageInstruction {
                            side_ref: SideReference::SideTwo,
                            ..
                        })
                    )
                })
            })
            .unwrap();
        assert_eq!(hit.percentage, 88.0);
        for branch in branches {
            st_vs.apply_instructions(&branch.instruction_list);
            assert_round_trip(&mut st_vs, &before, &branch);
            st_vs.reverse_instructions(&branch.instruction_list);
        }
    }
    let st_pr = make_state(
        make_side(
            make_pkmn(PokemonName::CHARIZARD, Abilities::NONE, 200),
            make_pkmn(PokemonName::SUICUNE, Abilities::PRESSURE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::DIALGA, Abilities::PRESSURE, 200),
            make_pkmn(PokemonName::PALKIA, Abilities::PRESSURE, 200),
        ),
    );
    let spread_targets = [
        pos(SideReference::SideTwo, 0),
        pos(SideReference::SideTwo, 1),
    ];
    assert_eq!(
        extra_pressure_pp(
            &st_pr,
            &pos(SideReference::SideOne, 0),
            &spread_targets,
            &MOVES[&Choices::HEATWAVE]
        ),
        2
    );
    assert_eq!(
        extra_pressure_pp(
            &st_pr,
            &pos(SideReference::SideOne, 0),
            &[],
            &MOVES[&Choices::STEALTHROCK]
        ),
        2
    );
    let ally_target = [pos(SideReference::SideOne, 1)];
    #[cfg(feature = "gen4")]
    assert_eq!(
        extra_pressure_pp(
            &st_pr,
            &pos(SideReference::SideOne, 0),
            &ally_target,
            &MOVES[&Choices::TACKLE]
        ),
        1
    );
    #[cfg(not(feature = "gen4"))]
    assert_eq!(
        extra_pressure_pp(
            &st_pr,
            &pos(SideReference::SideOne, 0),
            &ally_target,
            &MOVES[&Choices::TACKLE]
        ),
        0
    );

    let st_lr = make_state(
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::RAICHU, Abilities::LIGHTNINGROD, 200),
            make_pkmn(PokemonName::GASTRODON, Abilities::STORMDRAIN, 200),
        ),
    );
    #[cfg(feature = "gen4")]
    {
        assert!(!absorbs_type_with_spa_boost(
            Abilities::LIGHTNINGROD,
            PokemonType::ELECTRIC
        ));
        assert!(!lightning_rod_or_storm_drain_absorbs(
            &st_lr,
            &pos(SideReference::SideOne, 0),
            &pos(SideReference::SideTwo, 0),
            &MOVES[&Choices::THUNDERBOLT]
        ));
    }
    #[cfg(not(feature = "gen4"))]
    {
        assert!(absorbs_type_with_spa_boost(
            Abilities::LIGHTNINGROD,
            PokemonType::ELECTRIC
        ));
        assert!(lightning_rod_or_storm_drain_absorbs(
            &st_lr,
            &pos(SideReference::SideOne, 0),
            &pos(SideReference::SideTwo, 0),
            &MOVES[&Choices::THUNDERBOLT]
        ));
        assert!(lightning_rod_or_storm_drain_absorbs(
            &st_lr,
            &pos(SideReference::SideOne, 0),
            &pos(SideReference::SideTwo, 1),
            &MOVES[&Choices::SURF]
        ));
    }

    for (partner, hp_left) in [(Abilities::NONE, 150), (Abilities::DAMP, 200)] {
        let mut st_damp = make_state(
            make_side(
                make_pkmn(PokemonName::ELECTRODE, Abilities::NONE, 200),
                make_pkmn(PokemonName::GOLDUCK, partner, 200),
            ),
            make_side(
                make_pkmn(PokemonName::DRIFBLIM, Abilities::AFTERMATH, 0),
                make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            ),
        );
        let mut i_damp = StateInstructions::default();
        let mut contact = MOVES[&Choices::TACKLE].clone();
        contact.flags.contact = true;
        ability_after_damage_hit(
            &mut st_damp,
            &mut contact,
            &SideReference::SideOne,
            50,
            &mut i_damp,
        );
        assert_eq!(st_damp.side_one.pokemon[PokemonIndex::P0].hp, hp_left);
    }

    let mut st_sw = make_state(
        make_side(
            make_pkmn(PokemonName::GROUDONPRIMAL, Abilities::DESOLATELAND, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            make_pkmn(PokemonName::GROUDONPRIMAL, Abilities::DESOLATELAND, 200),
        ),
    );
    st_sw.weather.weather_type = Weather::HARSHSUN;
    st_sw.weather.turns_remaining = -1;
    let b_sw1 = st_sw.serialize();
    let mut i_sw1 = StateInstructions::default();
    ability_on_switch_out(&mut st_sw, &SideReference::SideOne, &mut i_sw1);
    assert_eq!(st_sw.weather.weather_type, Weather::HARSHSUN);
    assert_round_trip(&mut st_sw, &b_sw1, &i_sw1);

    st_sw.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NONE;
    let b_sw2 = st_sw.serialize();
    let mut i_sw2 = StateInstructions::default();
    ability_on_switch_out(&mut st_sw, &SideReference::SideOne, &mut i_sw2);
    assert_eq!(st_sw.weather.weather_type, Weather::NONE);
    assert_round_trip(&mut st_sw, &b_sw2, &i_sw2);

    let mut st_cd = make_state(
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::ELDEGOSS, Abilities::COTTONDOWN, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let b_cd = st_cd.serialize();
    let mut i_cd = StateInstructions::default();
    let mut hit = MOVES[&Choices::TACKLE].clone();
    ability_after_damage_hit(&mut st_cd, &mut hit, &SideReference::SideOne, 30, &mut i_cd);
    assert_eq!(st_cd.side_one.speed_boost, -1);
    assert_eq!(st_cd.side_one.slot_b.as_ref().unwrap().speed_boost, -1);
    assert_eq!(st_cd.side_two.speed_boost, 0);
    assert_eq!(st_cd.side_two.slot_b.as_ref().unwrap().speed_boost, -1);
    assert_round_trip(&mut st_cd, &b_cd, &i_cd);

    let mut st_eot = make_state(
        make_side(
            make_pkmn(PokemonName::BLAZIKEN, Abilities::SPEEDBOOST, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            make_pkmn(PokemonName::WEEZING, Abilities::NEUTRALIZINGGAS, 200),
        ),
    );
    let mut i_eot = StateInstructions::default();
    ability_end_of_turn(&mut st_eot, &SideReference::SideOne, &mut i_eot);
    assert_eq!(st_eot.side_one.speed_boost, 0);
    assert!(i_eot.instruction_list.is_empty());
}

#[test]
fn test_neutralizing_gas_switch_out_and_second_carrier_and_no_imposter() {
    let mut weezing = make_pkmn(PokemonName::WEEZING, Abilities::NEUTRALIZINGGAS, 200);
    weezing.speed = 60;
    let kingambit = make_pkmn(PokemonName::KINGAMBIT, Abilities::DEFIANT, 200);
    let incin = make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200);
    let ditto = make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150);

    let mut state = make_state(make_side(weezing, kingambit), make_side(incin, ditto));
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 1);
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P1].id,
        PokemonName::DITTO
    );
    assert_round_trip(&mut state, &before, &ins);

    state.reverse_instructions(&ins.instruction_list);
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    let b2 = state.serialize();
    let mut i2 = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut i2);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
    assert_round_trip(&mut state, &b2, &i2);
}

#[test]
fn test_imposter_fails_against_fainted_or_substitute_opposite_foe() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::INTIMIDATE, 0),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::DITTO);
    assert!(ins.instruction_list.is_empty());
    assert_eq!(state.serialize(), before);

    state.side_two.pokemon[PokemonIndex::P1].hp = 200;
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let b2 = state.serialize();
    let mut i2 = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut i2);
    #[cfg(not(feature = "gen4"))]
    {
        assert_eq!(state.side_one.get_active_immutable().id, PokemonName::DITTO);
        assert!(i2.instruction_list.is_empty());
        assert_eq!(state.serialize(), b2);
    }
    #[cfg(feature = "gen4")]
    assert_round_trip(&mut state, &b2, &i2);
}

#[test]
fn test_pastel_veil_cures_incoming_poisoned_ally() {
    let mut poisoned_entrant = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200);
    poisoned_entrant.status = PokemonStatus::POISON;
    let mut state = make_state(
        make_side(
            poisoned_entrant,
            make_pkmn(PokemonName::WEEZINGGALAR, Abilities::PASTELVEIL, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(
        state.side_one.pokemon[PokemonIndex::P0].status,
        PokemonStatus::NONE
    );
    assert_round_trip(&mut state, &before, &ins);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn test_cloud_nine_enter_and_exit_syncs_protosynthesis() {
    let mut flutter = make_pkmn(PokemonName::FLUTTERMANE, Abilities::PROTOSYNTHESIS, 200);
    flutter.special_attack = 180;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::GOLDUCK, Abilities::CLOUDNINE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            flutter,
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTOSYNTHESISSPA);

    let b_in = state.serialize();
    let mut i_in = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut i_in);
    assert!(!state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA));
    assert_round_trip(&mut state, &b_in, &i_in);

    let b_out = state.serialize();
    let mut i_out = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut i_out);
    assert!(state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA));
    assert_round_trip(&mut state, &b_out, &i_out);
}

#[test]
fn test_clear_amulet_blocks_before_mirror_armor() {
    let mut corv = make_pkmn(PokemonName::CORVIKNIGHT, Abilities::MIRRORARMOR, 200);
    corv.item = Items::CLEARAMULET;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::INCINEROAR, Abilities::INTIMIDATE, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(corv, make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200)),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.attack_boost, 0);
    assert_eq!(state.side_two.attack_boost, 0);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    assert_round_trip(&mut state, &before, &ins);

    let mut corv2 = make_pkmn(PokemonName::CORVIKNIGHT, Abilities::MIRRORARMOR, 200);
    corv2.item = Items::CLEARAMULET;
    let mut st2 = make_state(
        make_side(
            make_pkmn(PokemonName::DIPPLIN, Abilities::SUPERSWEETSYRUP, 200),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            corv2,
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
    );
    let b2 = st2.serialize();
    let mut i2 = StateInstructions::default();
    ability_on_switch_in(&mut st2, &SideReference::SideOne, &mut i2);
    assert_eq!(st2.side_one.evasion_boost, 0);
    assert_eq!(st2.side_two.evasion_boost, 0);
    assert_eq!(st2.side_two.slot_b.as_ref().unwrap().evasion_boost, -1);
    assert_round_trip(&mut st2, &b2, &i2);
}

#[test]
fn test_leaf_guard_and_shields_down_preserve_normal_immunities() {
    let mut leafeon = make_pkmn(PokemonName::LEAFEON, Abilities::LEAFGUARD, 200);
    leafeon.status = PokemonStatus::PARALYZE;
    let mut minior = make_pkmn(PokemonName::MINIOR, Abilities::SHIELDSDOWN, 80);
    minior.maxhp = 200;
    minior.types = (PokemonType::FIRE, PokemonType::TYPELESS);
    let mut state = make_state(
        make_side(leafeon, minior),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    );
    assert!(immune_to_status(
        &state,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::BURN
    ));
    state.side_one.swap_slots();
    assert!(immune_to_status(
        &state,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::BURN
    ));
    assert!(!immune_to_status(
        &state,
        &MoveTarget::Opponent,
        &SideReference::SideOne,
        &PokemonStatus::PARALYZE
    ));
}

#[test]
fn test_imposter_notransform_abilities_stay_suppressed() {
    let mut flutter = make_pkmn(PokemonName::FLUTTERMANE, Abilities::PROTOSYNTHESIS, 200);
    flutter.special_attack = 180;
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            flutter,
        ),
    );
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(
        state.side_one.get_active_immutable().ability,
        Abilities::PROTOSYNTHESIS
    );
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORMED));
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA));
    assert_round_trip(&mut state, &before, &ins);
}

#[test]
fn test_neutralizing_gas_on_any_active_suppresses_clear_body_against_snarl() {
    let make = |gas: Abilities| {
        make_state(
            make_side(
                make_pkmn(PokemonName::INCINEROAR, Abilities::NONE, 200),
                make_pkmn(PokemonName::WEEZINGGALAR, gas, 200),
            ),
            make_side(
                make_pkmn(PokemonName::METAGROSS, Abilities::CLEARBODY, 200),
                make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
            ),
        )
    };
    let snarl = |state: &mut State| {
        let mut ins = StateInstructions::default();
        let applied = apply_boost_focused(
            state,
            &PokemonBoostableStat::SpecialAttack,
            &-1,
            &SideReference::SideOne,
            &SideReference::SideTwo,
            &mut ins,
        );
        (applied, ins)
    };

    let mut blocked = make(Abilities::NONE);
    assert!(!snarl(&mut blocked).0);
    assert_eq!(blocked.side_two.special_attack_boost, 0);

    let mut gas = make(Abilities::NEUTRALIZINGGAS);
    let before = gas.serialize();
    let (applied, ins) = snarl(&mut gas);
    assert!(applied);
    assert_eq!(gas.side_two.special_attack_boost, -1);
    assert_round_trip(&mut gas, &before, &ins);
}

#[test]
fn test_imposter_revert_recalculates_ditto_stats_with_nature() {
    let mut ditto = make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150);
    ditto.nature = PokemonNature::ADAMANT;
    ditto.level = 50;
    ditto.evs = (0, 0, 20, 0, 0, 30);
    let expected = ditto.calculate_stats_from_base_stats();
    ditto.attack = expected.1;
    ditto.defense = expected.2;
    ditto.special_attack = expected.3;
    ditto.special_defense = expected.4;
    ditto.speed = expected.5;
    let mut state = make_state(
        make_side(
            ditto,
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
            make_pkmn(PokemonName::INCINEROAR, Abilities::NONE, 200),
        ),
    );
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(
        state.side_one.get_active_immutable().id,
        PokemonName::INCINEROAR
    );
    let before_out = state.serialize();
    let mut out_ins = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut out_ins);
    let reverted = state.side_one.get_active_immutable();
    assert_eq!(reverted.id, PokemonName::DITTO);
    assert_eq!(
        (
            reverted.attack,
            reverted.defense,
            reverted.special_attack,
            reverted.special_defense,
            reverted.speed
        ),
        (expected.1, expected.2, expected.3, expected.4, expected.5)
    );
    assert_ne!(
        expected.1, expected.3,
        "Adamant must change Attack vs Sp. Atk"
    );
    assert_round_trip(&mut state, &before_out, &out_ins);
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn dragon_cheer_is_copied_by_costar_and_imposter() {
    use PokemonVolatileStatus as V;
    let crit_volatiles = [V::FOCUSENERGY, V::DRAGONCHEER1, V::DRAGONCHEER2];
    let options = [
        None,
        Some(V::FOCUSENERGY),
        Some(V::DRAGONCHEER1),
        Some(V::DRAGONCHEER2),
    ];
    for ability in [Abilities::COSTAR, Abilities::IMPOSTER] {
        for held in options {
            for copied in options {
                let mut state = make_state(
                    make_side(
                        make_pkmn(PokemonName::DITTO, ability, 200),
                        make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
                    ),
                    make_side(
                        make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
                        make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
                    ),
                );
                if let Some(status) = held {
                    state.side_one.volatile_statuses.insert(status);
                }
                if let Some(status) = copied {
                    let source_side = if ability == Abilities::COSTAR {
                        &mut state.side_one
                    } else {
                        &mut state.side_two
                    };
                    let source = source_side.slot_b.as_mut().unwrap();
                    source.volatile_statuses.insert(status);
                }
                let before = format!("{state:?}");
                let mut ins = StateInstructions::default();
                ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
                state.validate().unwrap();
                for status in crit_volatiles {
                    assert_eq!(
                        state.side_one.volatile_statuses.contains(&status),
                        copied == Some(status),
                        "{ability:?} holding {held:?}, copying {copied:?}"
                    );
                }
                state.reverse_instructions(&ins.instruction_list);
                assert_eq!(format!("{state:?}"), before);
            }
        }
    }
}

fn overlord_state() -> State {
    let mon = |id, ability, speed, mv| {
        let mut mon = make_pkmn(id, ability, 300);
        mon.speed = speed;
        mon.replace_move(PokemonMoveIndex::M0, mv);
        mon
    };
    let mut kingambit = mon(
        PokemonName::KINGAMBIT,
        Abilities::SUPREMEOVERLORD,
        50,
        Choices::KOWTOWCLEAVE,
    );
    kingambit.types = (PokemonType::DARK, PokemonType::STEEL);
    let partner = mon(
        PokemonName::PIKACHU,
        Abilities::INNERFOCUS,
        30,
        Choices::SPLASH,
    );
    let foe = mon(PokemonName::PIKACHU, Abilities::NONE, 20, Choices::SPLASH);
    let fast_foe = mon(PokemonName::PIKACHU, Abilities::NONE, 200, Choices::SPLASH);
    let mut side_one = make_side(kingambit, partner);
    side_one.pokemon[PokemonIndex::P2] =
        mon(PokemonName::SNORLAX, Abilities::NONE, 10, Choices::SPLASH);
    let mut side_two = make_side(foe, fast_foe);
    for side in [&mut side_one, &mut side_two] {
        for index in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
            side.pokemon[index].hp = 0;
        }
    }
    side_two.pokemon[PokemonIndex::P2].hp = 0;
    make_state(side_one, side_two)
}

fn slot(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

fn use_move(target: SlotTarget) -> SlotChoice {
    slot(MoveChoice::Move(PokemonMoveIndex::M0), target)
}

fn turn(state: &mut State, side_one: [SlotChoice; 2]) -> StateInstructions {
    let idle = [use_move(SlotTarget::None), use_move(SlotTarget::None)];
    play_turn(state, side_one, idle)
}

fn play_turn(
    state: &mut State,
    side_one: [SlotChoice; 2],
    side_two: [SlotChoice; 2],
) -> StateInstructions {
    let before = state.serialize();
    let mut branches = generate_instructions_from_side_actions(state, &side_one, &side_two, false);
    assert_eq!(before, state.serialize());
    assert_eq!(branches.len(), 1);
    let branch = branches.remove(0);
    state.apply_instructions(&branch.instruction_list);
    assert_round_trip(state, &before, &branch);
    branch
}

fn recorded(volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status,
    })
}

fn newly_switched(side_ref: SideReference) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref,
        volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
    })
}

fn no_longer_newly_switched(side_ref: SideReference) -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref,
        volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
    })
}

fn switched(previous_index: PokemonIndex, next_index: PokemonIndex) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref: SideReference::SideOne,
        previous_index,
        next_index,
    })
}

fn spend_pp(side_ref: SideReference) -> Instruction {
    Instruction::DecrementPP(DecrementPPInstruction {
        side_ref,
        move_index: PokemonMoveIndex::M0,
        amount: 1,
    })
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn kowtow_damage(state: &State) -> i16 {
    let choice = MOVES.get(&Choices::KOWTOWCLEAVE).unwrap();
    calculate_damage(state, &SideReference::SideOne, choice, DamageRolls::Max)
        .unwrap()
        .0
}

#[test]
fn test_supreme_overlord_keeps_its_count_when_a_partner_faints_before_it_moves() {
    let mut state = overlord_state();
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    state.side_two.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    let unboosted = kowtow_damage(&state);
    let attack = [use_move(SlotTarget::Foe(0)), use_move(SlotTarget::None)];
    let tackle = [use_move(SlotTarget::None), use_move(SlotTarget::Foe(1))];
    let before = state.serialize();
    let mut branches = generate_instructions_from_side_actions(&mut state, &attack, &tackle, false);
    assert_eq!(before, state.serialize());
    assert_eq!(branches.len(), 1);
    let branch = branches.remove(0);
    let swap_one = Instruction::SwapSlots(SideReference::SideOne);
    let swap_two = Instruction::SwapSlots(SideReference::SideTwo);
    assert_eq!(
        branch.instruction_list,
        vec![
            recorded(PokemonVolatileStatus::FALLEN0),
            swap_two.clone(),
            spend_pp(SideReference::SideTwo),
            swap_one.clone(),
            damage(SideReference::SideOne, 1),
            swap_one,
            swap_two,
            spend_pp(SideReference::SideOne),
            damage(SideReference::SideTwo, 120),
            spend_pp(SideReference::SideTwo),
        ]
    );
    state.apply_instructions(&branch.instruction_list);
    assert_round_trip(&mut state, &before, &branch);
    assert_eq!(state.side_one.num_fainted_pkmn(), 1);
    assert_eq!(kowtow_damage(&state), unboosted);

    let text = state.serialize();
    let reloaded = State::try_deserialize(&text).unwrap();
    assert_eq!(reloaded.serialize(), text);
    assert_eq!(kowtow_damage(&reloaded), unboosted);

    state
        .side_one
        .volatile_statuses
        .remove(&PokemonVolatileStatus::FALLEN0);
    let legacy_text = state.serialize();
    let legacy = State::try_deserialize(&legacy_text).unwrap();
    assert_eq!(legacy.serialize(), legacy_text);
    assert!(kowtow_damage(&legacy) > unboosted);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::FALLEN0);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::FALLEN1);
    assert!(state.validate().is_err());
}

#[test]
fn test_supreme_overlord_counts_again_each_time_it_enters() {
    let mut state = overlord_state();
    state.side_one.pokemon.pkmn.swap(0, 2);
    state.side_one.pokemon[PokemonIndex::P3].id = PokemonName::MEW;
    let switch = |index| {
        [
            slot(MoveChoice::Switch(index), SlotTarget::None),
            use_move(SlotTarget::None),
        ]
    };

    let entry = turn(&mut state, switch(PokemonIndex::P2));
    assert_eq!(
        entry.instruction_list[..3],
        [
            switched(PokemonIndex::P0, PokemonIndex::P2),
            recorded(PokemonVolatileStatus::NEWLYSWITCHED),
            recorded(PokemonVolatileStatus::FALLEN1),
        ]
    );
    let boosted = kowtow_damage(&state);

    state.side_one.pokemon[PokemonIndex::P3].hp = 100;
    assert_eq!(kowtow_damage(&state), boosted);
    state.side_one.pokemon[PokemonIndex::P3].hp = 0;
    state.side_one.pokemon[PokemonIndex::P4].id = PokemonName::DITTO;
    assert_eq!(kowtow_damage(&state), boosted);

    let exit = turn(&mut state, switch(PokemonIndex::P0));
    assert_eq!(
        exit.instruction_list[..2],
        [
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FALLEN1,
            }),
            switched(PokemonIndex::P2, PokemonIndex::P0),
        ]
    );
    let again = turn(&mut state, switch(PokemonIndex::P2));
    assert_eq!(
        again.instruction_list[..3],
        [
            switched(PokemonIndex::P0, PokemonIndex::P2),
            recorded(PokemonVolatileStatus::NEWLYSWITCHED),
            recorded(PokemonVolatileStatus::FALLEN2),
        ]
    );
    assert!(kowtow_damage(&state) > boosted);
}

#[test]
fn test_supreme_overlord_counts_when_the_ability_is_gained() {
    let mut state = overlord_state();
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::SKILLSWAP);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::FALLEN0);
    state.side_one.pokemon[PokemonIndex::P3].id = PokemonName::MEW;

    for (ability, expected_count) in [
        (Abilities::NONE, PokemonVolatileStatus::FALLEN1),
        (Abilities::NEUTRALIZINGGAS, PokemonVolatileStatus::FALLEN0),
    ] {
        let mut state = state.clone();
        state.side_two.pokemon[PokemonIndex::P0].ability = ability;
        turn(
            &mut state,
            [use_move(SlotTarget::None), use_move(SlotTarget::Own(0))],
        );
        let partner = state.side_one.slot_b.as_ref().unwrap();
        assert!(partner.volatile_statuses.contains(&expected_count));
        assert!(!state
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FALLEN0));
    }
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn test_supreme_overlord_tricked_ability_shield_does_not_restart_the_count() {
    let mut state = overlord_state();
    let unboosted = kowtow_damage(&state);
    state.side_one.pokemon.pkmn.swap(0, 2);
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::NEUTRALIZINGGAS;
    let trickster = &mut state.side_two.pokemon[PokemonIndex::P1];
    trickster.id = PokemonName::MEOWSCARADA;
    trickster.item = Items::ABILITYSHIELD;
    trickster.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    let idle = SlotChoice::NONE;
    let one = SideReference::SideOne;
    let two = SideReference::SideTwo;
    let swap_one = Instruction::SwapSlots(one);
    let swap_two = Instruction::SwapSlots(two);

    let entry = play_turn(
        &mut state,
        [
            slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
            idle,
        ],
        [idle, use_move(SlotTarget::Foe(1))],
    );
    assert_eq!(
        entry.instruction_list,
        vec![
            switched(PokemonIndex::P0, PokemonIndex::P2),
            recorded(PokemonVolatileStatus::NEWLYSWITCHED),
            recorded(PokemonVolatileStatus::FALLEN0),
            swap_two.clone(),
            spend_pp(two),
            swap_one.clone(),
            damage(one, 1),
            swap_one.clone(),
            swap_two.clone(),
            no_longer_newly_switched(one),
        ]
    );
    let replacement = play_turn(
        &mut state,
        [
            idle,
            slot(MoveChoice::Switch(PokemonIndex::P0), SlotTarget::None),
        ],
        [idle, idle],
    );
    assert_eq!(
        replacement.instruction_list,
        vec![
            swap_one.clone(),
            switched(PokemonIndex::P1, PokemonIndex::P0),
            swap_one,
        ]
    );

    state.side_two.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::TRICK);
    let trick = play_turn(
        &mut state,
        [idle, idle],
        [idle, use_move(SlotTarget::Foe(0))],
    );
    assert_eq!(
        trick.instruction_list,
        vec![
            swap_two.clone(),
            spend_pp(two),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: two,
                current_item: Items::ABILITYSHIELD,
                new_item: Items::NONE,
            }),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: one,
                current_item: Items::NONE,
                new_item: Items::ABILITYSHIELD,
            }),
            swap_two,
        ]
    );
    assert_eq!(kowtow_damage(&state), unboosted);
    let attack = play_turn(
        &mut state,
        [use_move(SlotTarget::Foe(0)), idle],
        [idle, idle],
    );
    assert_eq!(
        attack.instruction_list,
        vec![spend_pp(one), damage(two, 120)]
    );
}

#[test]
fn test_supreme_overlord_keeps_its_count_until_neutralizing_gas_leaves() {
    let mut state = overlord_state();
    let one = SideReference::SideOne;
    let two = SideReference::SideTwo;
    let swap_one = Instruction::SwapSlots(one);
    let swap_two = Instruction::SwapSlots(two);
    state.apply_one_instruction(&swap_one);
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    state.side_one.pokemon[PokemonIndex::P2].id = PokemonName::NONE;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::FALLEN0);
    state.side_two.pokemon[PokemonIndex::P2] =
        make_pkmn(PokemonName::WEEZING, Abilities::NEUTRALIZINGGAS, 200);
    state.side_two.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    let idle = SlotChoice::NONE;
    let switch = |index| slot(MoveChoice::Switch(index), SlotTarget::None);
    let switch_foe = |previous_index, next_index| {
        Instruction::Switch(SwitchInstruction {
            side_ref: two,
            previous_index,
            next_index,
        })
    };

    let entry = play_turn(
        &mut state,
        [idle, idle],
        [switch(PokemonIndex::P2), use_move(SlotTarget::Foe(0))],
    );
    assert_eq!(
        entry.instruction_list,
        vec![
            switch_foe(PokemonIndex::P0, PokemonIndex::P2),
            newly_switched(two),
            swap_two.clone(),
            spend_pp(two),
            damage(one, 1),
            swap_two,
            no_longer_newly_switched(two),
        ]
    );
    let exit = play_turn(&mut state, [idle, idle], [switch(PokemonIndex::P0), idle]);
    assert_eq!(
        exit.instruction_list,
        vec![
            swap_one.clone(),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: one,
                volatile_status: PokemonVolatileStatus::FALLEN0,
            }),
            recorded(PokemonVolatileStatus::FALLEN1),
            switch_foe(PokemonIndex::P2, PokemonIndex::P0),
            newly_switched(two),
            swap_one,
            no_longer_newly_switched(two),
        ]
    );
}

fn knockout_state(ability: Abilities, target_hp: i16) -> State {
    let mut attacker = make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200);
    attacker.speed = 200;
    attacker.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    make_state(
        make_side(
            attacker,
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::SNORLAX, ability, target_hp),
            make_pkmn(PokemonName::SALAMENCE, Abilities::NONE, 200),
        ),
    )
}

fn attack(state: &mut State, target: SlotTarget) -> Vec<Instruction> {
    turn(state, [use_move(target), use_move(SlotTarget::None)]).instruction_list
}

fn replaced_with_mummy(previous: Abilities) -> Instruction {
    Instruction::ChangeAbility(ChangeAbilityInstruction {
        side_ref: SideReference::SideOne,
        ability_change: Abilities::MUMMY as i16 - previous as i16,
    })
}

fn boosted(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

#[test]
fn reactions_to_a_hit_act_on_the_knockout_hit() {
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    let slowed = |side_ref| boosted(side_ref, PokemonBoostableStat::Speed, -1);
    let mut sandstorm = vec![Instruction::ChangeWeather(ChangeWeather {
        new_weather: Weather::SAND,
        new_weather_turns_remaining: WEATHER_ABILITY_TURNS,
        previous_weather: Weather::NONE,
        previous_weather_turns_remaining: -1,
    })];
    if WEATHER_ABILITY_TURNS > 0 {
        sandstorm.push(Instruction::DecrementWeatherTurnsRemaining);
    }
    for (ability, reaction) in [
        (Abilities::ROUGHSKIN, vec![damage(one, 25)]),
        (Abilities::IRONBARBS, vec![damage(one, 25)]),
        (Abilities::AFTERMATH, vec![damage(one, 50)]),
        (Abilities::INNARDSOUT, vec![damage(one, 1)]),
        (Abilities::MUMMY, vec![replaced_with_mummy(Abilities::NONE)]),
        (
            Abilities::LINGERINGAROMA,
            vec![replaced_with_mummy(Abilities::NONE)],
        ),
        (
            Abilities::PERISHBODY,
            vec![
                recorded(PokemonVolatileStatus::PERISH4),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: one,
                    volatile_status: PokemonVolatileStatus::PERISH4,
                }),
                recorded(PokemonVolatileStatus::PERISH3),
            ],
        ),
        (Abilities::SANDSPIT, sandstorm),
        (
            Abilities::SEEDSOWER,
            vec![
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::GRASSYTERRAIN,
                    new_terrain_turns_remaining: 5,
                    previous_terrain: Terrain::NONE,
                    previous_terrain_turns_remaining: 0,
                }),
                Instruction::DecrementTerrainTurnsRemaining,
            ],
        ),
        (
            Abilities::TOXICDEBRIS,
            vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: one,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: 1,
                },
            )],
        ),
        (
            Abilities::COTTONDOWN,
            vec![
                slowed(one),
                Instruction::SwapSlots(one),
                slowed(one),
                Instruction::SwapSlots(one),
                Instruction::SwapSlots(two),
                slowed(two),
                Instruction::SwapSlots(two),
            ],
        ),
    ] {
        let mut state = knockout_state(ability, 1);
        for side in [&mut state.side_one, &mut state.side_two] {
            for index in [PokemonIndex::P0, PokemonIndex::P1] {
                side.pokemon[index].types = (PokemonType::ROCK, PokemonType::TYPELESS);
            }
        }
        let mut expected = vec![spend_pp(one), damage(two, 1)];
        expected.extend(reaction);
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            expected,
            "{ability:?}"
        );
    }

    let mut state = knockout_state(Abilities::GULPMISSILE, 1);
    state.side_two.pokemon[PokemonIndex::P0].id = PokemonName::CRAMORANTGULPING;
    assert_eq!(
        attack(&mut state, SlotTarget::Foe(0)),
        vec![
            spend_pp(one),
            damage(two, 1),
            Instruction::FormeChange(FormeChangeInstruction {
                side_ref: two,
                name_change: PokemonName::CRAMORANT as i16 - PokemonName::CRAMORANTGULPING as i16,
            }),
            damage(one, 50),
            boosted(one, PokemonBoostableStat::Defense, -1),
        ]
    );
}

#[test]
fn knockout_reactions_respect_suppression_and_blockers() {
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    let only_the_hit = vec![spend_pp(one), damage(two, 1)];
    for ability in [
        Abilities::ROUGHSKIN,
        Abilities::AFTERMATH,
        Abilities::INNARDSOUT,
        Abilities::MUMMY,
        Abilities::SANDSPIT,
        Abilities::COTTONDOWN,
    ] {
        let mut state = knockout_state(ability, 1);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::GASTROACID);
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            only_the_hit,
            "{ability:?} under Gastro Acid"
        );

        let mut state = knockout_state(ability, 1);
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            only_the_hit,
            "{ability:?} under Neutralizing Gas"
        );
    }

    if !cfg!(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7",
        feature = "gen8"
    )) {
        let mut state = knockout_state(Abilities::ROUGHSKIN, 1);
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        state.side_two.pokemon[PokemonIndex::P0].item = Items::ABILITYSHIELD;
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            vec![spend_pp(one), damage(two, 1), damage(one, 25)]
        );

        let mut state = knockout_state(Abilities::MUMMY, 1);
        state.side_one.pokemon[PokemonIndex::P0].item = Items::ABILITYSHIELD;
        assert_eq!(attack(&mut state, SlotTarget::Foe(0)), only_the_hit);
    }

    for ability in [
        Abilities::ROUGHSKIN,
        Abilities::IRONBARBS,
        Abilities::AFTERMATH,
        Abilities::INNARDSOUT,
    ] {
        let mut state = knockout_state(ability, 1);
        state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::MAGICGUARD;
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            only_the_hit,
            "{ability:?} against Magic Guard"
        );
    }

    let mut state = knockout_state(Abilities::GULPMISSILE, 1);
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::MAGICGUARD;
    state.side_two.pokemon[PokemonIndex::P0].id = PokemonName::CRAMORANTGULPING;
    assert_eq!(
        attack(&mut state, SlotTarget::Foe(0)),
        vec![
            spend_pp(one),
            damage(two, 1),
            Instruction::FormeChange(FormeChangeInstruction {
                side_ref: two,
                name_change: PokemonName::CRAMORANT as i16 - PokemonName::CRAMORANTGULPING as i16,
            }),
            boosted(one, PokemonBoostableStat::Defense, -1),
        ]
    );

    let mut state = knockout_state(Abilities::AFTERMATH, 1);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DAMP;
    assert_eq!(attack(&mut state, SlotTarget::Foe(0)), only_the_hit);

    let mut state = knockout_state(Abilities::AFTERMATH, 1);
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::MOLDBREAKER;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DAMP;
    assert_eq!(
        attack(&mut state, SlotTarget::Foe(0)),
        vec![spend_pp(one), damage(two, 1), damage(one, 50)]
    );
}

#[test]
fn mummy_on_the_knockout_hit_replaces_the_ability_before_it_triggers() {
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    for (attacker, reaction) in [
        (Abilities::MOXIE, replaced_with_mummy(Abilities::MOXIE)),
        (
            Abilities::ASONEGLASTRIER,
            boosted(one, PokemonBoostableStat::Attack, 1),
        ),
    ] {
        let mut state = knockout_state(Abilities::MUMMY, 1);
        state.side_one.pokemon[PokemonIndex::P0].ability = attacker;
        assert_eq!(
            attack(&mut state, SlotTarget::Foe(0)),
            vec![spend_pp(one), damage(two, 1), reaction],
            "{attacker:?}"
        );
    }
}

#[test]
fn knockout_reactions_reach_the_second_slot_and_allies() {
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    let mut state = knockout_state(Abilities::NONE, 200);
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::NONE);
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ROUGHSKIN;
    state.side_two.pokemon[PokemonIndex::P1].hp = 1;
    assert_eq!(
        turn(
            &mut state,
            [use_move(SlotTarget::None), use_move(SlotTarget::Foe(1))]
        )
        .instruction_list,
        vec![
            Instruction::SwapSlots(one),
            spend_pp(one),
            Instruction::SwapSlots(two),
            damage(two, 1),
            damage(one, 25),
            Instruction::SwapSlots(two),
            Instruction::SwapSlots(one),
        ]
    );

    let mut state = knockout_state(Abilities::NONE, 200);
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::ROUGHSKIN;
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    let hit = attack(&mut state, SlotTarget::Own(1));
    assert_eq!(state.side_one.pokemon[PokemonIndex::P1].hp, 0, "{hit:?}");
    assert_eq!(state.side_one.pokemon[PokemonIndex::P0].hp, 175, "{hit:?}");

    let mut state = knockout_state(Abilities::NONE, 200);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::COTTONDOWN;
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    let hit = attack(&mut state, SlotTarget::Own(1));
    assert_eq!(state.side_one.speed_boost, -1, "{hit:?}");
    assert_eq!(state.side_two.speed_boost, -1, "{hit:?}");
    assert_eq!(
        state.side_two.slot_b.as_ref().unwrap().speed_boost,
        -1,
        "{hit:?}"
    );
}

#[test]
fn knockout_reactions_follow_every_hit_of_a_multi_hit_move() {
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    let first_hit = |instructions: &[Instruction]| match instructions[1] {
        Instruction::Damage(ref hit) => hit.damage_amount,
        ref other => panic!("expected damage, got {:?}", other),
    };
    let mut state = knockout_state(Abilities::INNARDSOUT, 90);
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::DOUBLEKICK);
    let hits = attack(&mut state, SlotTarget::Foe(0));
    let first = first_hit(&hits);
    assert_eq!(
        hits,
        vec![
            spend_pp(one),
            damage(two, first),
            damage(two, 90 - first),
            damage(one, 90),
        ]
    );

    let mut state = knockout_state(Abilities::ROUGHSKIN, 90);
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::DOUBLEKICK);
    assert_eq!(
        attack(&mut state, SlotTarget::Foe(0)),
        vec![
            spend_pp(one),
            damage(two, first),
            damage(one, 25),
            damage(two, 90 - first),
            damage(one, 25),
        ]
    );

    let mut state = knockout_state(Abilities::INNARDSOUT, 25);
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::BEATUP);
    let hits = attack(&mut state, SlotTarget::Foe(0));
    let lost: Vec<i16> = hits
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Damage(hit) if hit.side_ref == two => Some(hit.damage_amount),
            _ => None,
        })
        .collect();
    assert!(lost.len() > 1, "{:?}", hits);
    assert_eq!(lost.iter().sum::<i16>(), 25, "{hits:?}");
    assert_eq!(hits.last(), Some(&damage(one, 25)), "{hits:?}");

    let mut state = knockout_state(Abilities::COTTONDOWN, 1);
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::BEATUP);
    let hits = attack(&mut state, SlotTarget::Foe(0));
    assert_eq!(state.side_one.speed_boost, -1, "{hits:?}");
    assert_eq!(
        state.side_two.slot_b.as_ref().unwrap().speed_boost,
        -1,
        "{hits:?}"
    );
}

#[test]
fn double_knockout_by_a_reaction_awards_the_winner_of_each_generation() {
    for ability in [
        Abilities::ROUGHSKIN,
        Abilities::IRONBARBS,
        Abilities::AFTERMATH,
        Abilities::INNARDSOUT,
    ] {
        let attacker_faints_first =
            cfg!(any(feature = "gen5", feature = "gen6")) && ability != Abilities::INNARDSOUT;
        for (move_id, holder_hp, attacker_hp) in
            [(Choices::TACKLE, 30, 20), (Choices::DOUBLEKICK, 90, 30)]
        {
            for mirrored in [false, true] {
                let mut state = knockout_state(ability, holder_hp);
                state.side_one.pokemon[PokemonIndex::P0].hp = attacker_hp;
                state.side_one.pokemon[PokemonIndex::P0]
                    .replace_move(PokemonMoveIndex::M0, move_id);
                for side in [&mut state.side_one, &mut state.side_two] {
                    for index in [
                        PokemonIndex::P1,
                        PokemonIndex::P2,
                        PokemonIndex::P3,
                        PokemonIndex::P4,
                        PokemonIndex::P5,
                    ] {
                        side.pokemon[index].hp = 0;
                    }
                }
                let idle = [use_move(SlotTarget::None), use_move(SlotTarget::None)];
                let attacking = [use_move(SlotTarget::Foe(0)), use_move(SlotTarget::None)];
                let attacking_side_wins = if mirrored {
                    std::mem::swap(&mut state.side_one, &mut state.side_two);
                    play_turn(&mut state, idle, attacking);
                    -1.0
                } else {
                    play_turn(&mut state, attacking, idle);
                    1.0
                };
                let winner = if cfg!(feature = "gen4") {
                    -1.0
                } else if attacker_faints_first {
                    -attacking_side_wins
                } else {
                    attacking_side_wins
                };
                assert_eq!(
                    state.side_one.pokemon[PokemonIndex::P0].hp,
                    0,
                    "{ability:?}"
                );
                assert_eq!(
                    state.side_two.pokemon[PokemonIndex::P0].hp,
                    0,
                    "{ability:?}"
                );
                assert_eq!(
                    state.battle_is_over(),
                    winner,
                    "{ability:?} {move_id:?} {mirrored}"
                );
            }
        }
    }
}

fn boosts(branch: &StateInstructions) -> Vec<&Instruction> {
    branch
        .instruction_list
        .iter()
        .filter(|instruction| matches!(instruction, Instruction::Boost(_)))
        .collect()
}

#[test]
fn test_special_order_raises_special_attack_after_mega_evolution_and_entry() {
    let special_order = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideOne,
        stat: PokemonBoostableStat::SpecialAttack,
        amount: 1,
    });
    for (position, index) in [(0, PokemonIndex::P0), (1, PokemonIndex::P1)] {
        for enters in [false, true] {
            let mut state = make_state(
                make_side(
                    make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                    make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                ),
                make_side(
                    make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                    make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                ),
            );
            let mut actions = [SlotChoice::NONE; 2];
            let tatsugiri = if enters {
                state.side_one.pokemon[PokemonIndex::P2] = make_pkmn(
                    PokemonName::TATSUGIRIDROOPYMEGA,
                    Abilities::SPECIALORDER,
                    200,
                );
                actions[position] = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
                PokemonIndex::P2
            } else {
                state.side_one.pokemon[index] =
                    make_pkmn(PokemonName::TATSUGIRI, Abilities::COMMANDER, 200);
                state.side_one.pokemon[index].item = Items::TATSUGIRINITE;
                actions[position] =
                    slot(MoveChoice::MoveMega(PokemonMoveIndex::M0), SlotTarget::None);
                index
            };

            let branch = play_turn(&mut state, actions, [SlotChoice::NONE; 2]);

            assert_eq!(boosts(&branch), vec![&special_order]);
            assert_eq!(
                state.side_one.pokemon[tatsugiri].ability,
                Abilities::SPECIALORDER
            );
        }
    }
}

#[test]
fn test_greninja_bond_can_mega_evolve_in_either_doubles_slot() {
    for (position, index) in [(0, PokemonIndex::P0), (1, PokemonIndex::P1)] {
        let mut state = make_state(
            make_side(
                make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
            ),
            make_side(
                make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
                make_pkmn(PokemonName::SNORLAX, Abilities::NONE, 200),
            ),
        );
        state.side_one.pokemon[index] =
            make_pkmn(PokemonName::GRENINJABOND, Abilities::BATTLEBOND, 200);
        state.side_one.pokemon[index].item = Items::GRENINJITE;
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        let (options, _) = get_all_side_options(&state);
        assert!(options
            .iter()
            .any(|action| matches!(action[position].choice, MoveChoice::MoveMega(_))));
        let mut actions = [SlotChoice::NONE; 2];
        actions[position] = slot(MoveChoice::MoveMega(PokemonMoveIndex::M0), SlotTarget::None);

        play_turn(&mut state, actions, [SlotChoice::NONE; 2]);

        let greninja = &state.side_one.pokemon[index];
        assert_eq!(
            (greninja.id, greninja.ability),
            (PokemonName::GRENINJAMEGA, Abilities::PROTEAN)
        );
    }
}
