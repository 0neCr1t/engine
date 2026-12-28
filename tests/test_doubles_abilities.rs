#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MoveTarget, MOVES};
use poke_engine::engine::abilities::{
    ability_after_damage_hit, ability_before_move, ability_end_of_turn,
    ability_end_of_turn_branches, ability_on_ally_use_item, ability_on_faint,
    ability_on_side_condition_start, ability_on_switch_in, ability_on_switch_in_at_branches,
    ability_on_switch_in_branches, ability_on_switch_out, ability_opportunist_on_boosts,
    absorbs_type_with_spa_boost, collect_dancer_activations, extra_pressure_pp, foe_has_unnerve,
    is_commanded, is_commanding, lightning_rod_or_storm_drain_absorbs, neutralizing_gas_active,
    order_up_boost_stat, side_has_aroma_veil, veil_blocks_volatile, Abilities, DancerActivation,
    HEALER_CHANCE,
};
use poke_engine::engine::generate_instructions::{apply_boost_focused, immune_to_status};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{PokemonVolatileStatus, Weather};
use poke_engine::instruction::StateInstructions;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonNature,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideReference, State,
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

// Showdown 7aa073f data/abilities.ts:2194-2213 (Intimidate hits both adjacent foes)
// & Clear Body/White Smoke/Full Metal Body/Hyper Cutter/Clear Amulet/Substitute immunities.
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

    // Clear Body, White Smoke, Full Metal Body, Hyper Cutter, Clear Amulet all block Intimidate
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

// Showdown 7aa073f data/abilities.ts:1728-1745 (Guard Dog), 2658-2680 (Mirror Armor),
// 901-921 (Defiant), 645-665 (Competitive).
#[test]
fn test_intimidate_mirror_armor_guard_dog_defiant_competitive() {
    // Guard Dog (+1 Atk) + Mirror Armor (reflects -1 Atk to Intimidator)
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

    // Defiant (+2 Atk -> net +1) + Competitive (-1 Atk, +2 SpA)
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

// Showdown 7aa073f data/abilities.ts:2154,3009,3145,3772,4080 & data/mods/gen7/abilities.ts:34-81.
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

// Showdown 7aa073f data/items.ts:111-134 (Adrenaline Orb activates even when Intimidate is blocked,
// but not if Atk is already -6 or Spe is already +6).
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

    // Slot 0 blocked by Clear Body -> Adrenaline Orb STILL activates (+1 Spe, item consumed)
    assert_eq!(state.side_two.attack_boost, 0);
    assert_eq!(state.side_two.speed_boost, 1);
    assert_eq!(state.side_two.pokemon[PokemonIndex::P0].item, Items::NONE);

    // Slot 1 already at -6 Atk -> Adrenaline Orb does NOT activate
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().speed_boost, 0);
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P1].item,
        Items::ADRENALINEORB
    );
    assert_round_trip(&mut state, &before, &ins);
}

// Showdown 7aa073f data/abilities.ts:4723-4740 (Supersweet Syrup lowers evasion of both foes).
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

// Showdown 7aa073f data/abilities.ts:5130-5163 & data/mods/gen4/abilities.ts:555-567 (Trace).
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

    // Multitype (notrace) + Levitate: Gen5+ 100% Levitate, Gen4 50% fail / 50% Levitate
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
    #[cfg(not(feature = "gen4"))]
    {
        assert_eq!(branches2.len(), 1);
        state2.apply_instructions(&branches2[0].instruction_list);
        assert_eq!(
            state2.side_one.get_active_immutable().ability,
            Abilities::LEVITATE
        );
        state2.reverse_instructions(&branches2[0].instruction_list);
        assert_eq!(state2.serialize(), before2);
    }
    #[cfg(feature = "gen4")]
    {
        assert_eq!(branches2.len(), 2);
        let mut saw_trace = false;
        let mut saw_levitate = false;
        for b in &branches2 {
            assert!((b.percentage - 50.0).abs() < 1e-3);
            state2.apply_instructions(&b.instruction_list);
            match state2.side_one.get_active_immutable().ability {
                Abilities::TRACE => saw_trace = true,
                Abilities::LEVITATE => saw_levitate = true,
                other => panic!("unexpected traced ability {:?}", other),
            }
            state2.reverse_instructions(&b.instruction_list);
            assert_eq!(state2.serialize(), before2);
        }
        assert!(saw_trace && saw_levitate);
    }
}

// Showdown 7aa073f data/abilities.ts:1017-1035 & data/mods/gen4/abilities.ts:85-102 (Download).
#[test]
fn test_download_sums_both_foes() {
    let mut blissey = make_pkmn(PokemonName::BLISSEY, Abilities::NONE, 200);
    blissey.defense = 30;
    blissey.special_defense = 200;
    let mut cloyster = make_pkmn(PokemonName::CLOYSTER, Abilities::NONE, 200);
    cloyster.defense = 250;
    cloyster.special_defense = 50;
    // Sum Def = 280 >= Sum SpD = 250 -> +1 SpA (even though focused foe Blissey alone has Def < SpD)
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

    // Gen4: foe behind Substitute is excluded from Download sum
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

// Showdown 7aa073f data/abilities.ts:1546-1558 (Frisk is informational only -> no-op in full-info engine).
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

// Showdown 7aa073f data/abilities.ts:249-296, 5270-5287 (Unnerve / As One across both foe slots).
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

    // Neutralizing Gas suppresses Unnerve, but NOT As One (cantsuppress)
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    assert!(!foe_has_unnerve(&state, &SideReference::SideOne));
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ASONESPECTRIER;
    assert!(foe_has_unnerve(&state, &SideReference::SideOne));

    // Fainted holder no longer suppresses berries
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    assert!(!foe_has_unnerve(&state, &SideReference::SideOne));
}

// Showdown 7aa073f data/abilities.ts:2906-2970 & sim/pokemon.ts:879-898 (Neutralizing Gas).
#[test]
fn test_neutralizing_gas_global_suppression_and_end_restart() {
    // Weezing (NGas) in slot 1 of SideOne suppresses Regigigas (Slow Start) and foe Intimidate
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

    // Entering NGas clears Slow Start on ally and suppresses Intimidate
    let b_enter = state.serialize();
    let mut ins_enter = StateInstructions::default();
    state.side_one.swap_slots(); // focus Weezing
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins_enter);
    state.side_one.swap_slots();
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART));
    assert_eq!(state.side_one.volatile_status_durations.slowstart, 0);

    // Intimidate from foe is suppressed while NGas is in slot 1
    let mut ins_suppressed = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideTwo, &mut ins_suppressed);
    assert!(ins_suppressed.instruction_list.is_empty());

    // When Weezing faints, other actives restart in speed order: Incineroar (Intimidate) -> Regigigas (Slow Start) -> Torkoal (Drought)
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

// Showdown 7aa073f data/abilities.ts:90-109, 543-562 & sim/field.ts:106-116 (Air Lock / Cloud Nine).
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

    // Cloud Nine in slot 1 suppresses weather globally regardless of focus
    assert_eq!(state.get_weather(), Weather::NONE);
    assert!(!state.weather_is_active(&Weather::SUN));

    // If Cloud Nine holder faints, weather immediately becomes active again
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    assert_eq!(state.get_weather(), Weather::SUN);
    assert!(state.weather_is_active(&Weather::SUN));

    // Revive Cloud Nine, then suppress it with Neutralizing Gas -> weather is NOT suppressed
    state.side_one.pokemon[PokemonIndex::P1].hp = 200;
    assert!(!state.weather_is_active(&Weather::SUN));
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::NEUTRALIZINGGAS;
    assert!(state.weather_is_active(&Weather::SUN));
}

// Showdown 7aa073f data/abilities.ts:2116-2131 & sim/pokemon.ts:1291-1375 (Imposter).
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

    // Ditto in slot 0 faces foe slot 1 (Incineroar) per Showdown `foe.active.length - 1 - pos`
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
    assert_eq!(ditto.hp, 150); // HP stays Ditto's HP
    assert_eq!(ditto.ability, Abilities::INTIMIDATE);
    assert_eq!(state.side_one.attack_boost, 2);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORMED));
    // Copied Intimidate fired against both foes!
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, 1);

    // Switching out reverts Ditto cleanly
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

// Showdown 7aa073f data/abilities.ts:1818-1833 (30% gen5-9) & data/mods/champions/abilities.ts:58-68 (50% Champions).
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

// Showdown 7aa073f data/abilities.ts:698-724 (Costar), 1875-1886 (Hospitality), 772-783 (Curious Medicine).
#[test]
fn test_costar_hospitality_curious_medicine() {
    // Costar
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

    // Hospitality heals 1/4 maxhp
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

    // Curious Medicine resets ally boosts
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

// Showdown 7aa073f data/abilities.ts:234 (Aroma Veil), 1420 (Flower Veil),
// 3190 (Pastel Veil), 4798 (Sweet Veil).
#[test]
fn test_ally_veils_status_boosts_and_volatiles() {
    // Pastel Veil cures ally poison on switch-in and blocks poison in immune_to_status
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

    st_pv.side_one.swap_slots(); // focus Garchomp, Pastel Veil is partner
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

    // Sweet Veil + Aroma Veil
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

    // Flower Veil protects Grass ally from opponent status and stat drops (gen6+)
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
        // Self-inflicted Rest (User) is NOT blocked by Flower Veil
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

// Showdown 7aa073f data/abilities.ts:604-644, data/conditions.ts:813-848,
// data/mods/champions/moves.ts:708-725 (Commander & Champions Order Up).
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
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);

    assert!(is_commanded(&state, &pos(SideReference::SideOne, 0)));
    assert!(is_commanding(&state, &pos(SideReference::SideOne, 1)));
    assert_eq!(state.side_one.attack_boost, 2);
    assert_eq!(state.side_one.defense_boost, 2);
    assert_eq!(state.side_one.special_attack_boost, 2);
    assert_eq!(state.side_one.special_defense_boost, 2);
    assert_eq!(state.side_one.speed_boost, 2);
    // Foe Espathra with Opportunist copied all +2 boosts!
    assert_eq!(state.side_two.attack_boost, 2);
    assert_eq!(state.side_two.speed_boost, 2);
    // Droopy Tatsugiri -> Defense boost for Order Up
    assert_eq!(
        order_up_boost_stat(&state, &SideReference::SideOne),
        Some(PokemonBoostableStat::Defense)
    );
    assert_round_trip(&mut state, &before, &ins);

    // Champions Order Up requires active Tatsugiri
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    #[cfg(feature = "champions")]
    assert_eq!(order_up_boost_stat(&state, &SideReference::SideOne), None);
    #[cfg(not(feature = "champions"))]
    assert_eq!(
        order_up_boost_stat(&state, &SideReference::SideOne),
        Some(PokemonBoostableStat::Defense)
    );
    state.side_one.pokemon[PokemonIndex::P1].hp = 180;

    // When Dondozo faints, Tatsugiri stops commanding
    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    let b_faint = state.serialize();
    let mut i_faint = StateInstructions::default();
    ability_on_faint(&mut state, &pos(SideReference::SideOne, 0), &mut i_faint);
    assert!(!is_commanding(&state, &pos(SideReference::SideOne, 1)));
    assert_round_trip(&mut state, &b_faint, &i_faint);
}

// Showdown 7aa073f data/abilities.ts:5522-5565 (Wind Rider & Wind Power with Tailwind and wind hits).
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

    // Switch-in with Tailwind active: Wind Rider boosts Atk, Wind Power does NOT gain Charge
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

    // Wind Power gains Charge on damaging wind move hit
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

// Showdown 7aa073f data/abilities.ts:3042-3088 (Opportunist copies positive foe boosts, never loops).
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
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_opportunist_on_boosts(
        &mut state,
        &SideReference::SideOne,
        &[
            (PokemonBoostableStat::Attack, 2),
            (PokemonBoostableStat::Defense, -1),
        ],
        &mut ins,
    );
    let espathra = state.side_two.slot_b.as_ref().unwrap();
    assert_eq!(espathra.attack_boost, 2);
    assert_eq!(espathra.defense_boost, 0);
    assert_round_trip(&mut state, &before, &ins);
}

// Showdown 7aa073f sim/battle-actions.ts:376-402 (Dancer ordering & targeting hook).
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
    // Lowest raw speed first: foe slow_dancer targets original actor; ally fast_dancer targets original foe target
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
    // Non-dance move yields empty list
    assert!(collect_dancer_activations(
        &state,
        &pos(SideReference::SideOne, 0),
        &pos(SideReference::SideTwo, 1),
        &MOVES[&Choices::TACKLE],
    )
    .is_empty());
}

// Showdown 7aa073f data/abilities.ts:3401, 3788 (Receiver / Power of Alchemy on ally faint).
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

    // Wonder Guard has noreceiver: cannot be copied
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

// Showdown 7aa073f data/abilities.ts:4849-4868 (Symbiosis passes item after ally consumes item).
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

// Showdown 7aa073f data/abilities.ts:3228-3239 (Perish Body ignores Soundproof).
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

// Showdown 7aa073f data/abilities.ts:5315 (Victory Star), 3438 (Pressure),
// 2344/4647 & gen4/abilities.ts:269/488 (Lightning Rod / Storm Drain), 811 (Damp),
// 930/954/3465 (Strong weathers on switch-out), 725 (Cotton Down).
#[test]
fn test_victory_star_pressure_lightning_rod_damp_strong_weather_and_cotton_down() {
    // Victory Star on partner boosts accuracy in ability_before_move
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
    let mut rock_slide = MOVES[&Choices::ROCKSLIDE].clone();
    rock_slide.accuracy = 90.0;
    let mut ins_vs = StateInstructions::default();
    ability_before_move(
        &mut st_vs,
        &mut rock_slide,
        &SideReference::SideOne,
        &mut ins_vs,
    );
    let expected_accuracy = 90.0 * 4506.0 / 4096.0;
    assert!((rock_slide.accuracy - expected_accuracy).abs() < 1e-3);
    use poke_engine::engine::abilities::ability_modify_attack_being_used;
    ability_modify_attack_being_used(
        &st_vs,
        &mut rock_slide,
        &MOVES[&Choices::SPLASH],
        &SideReference::SideOne,
    );
    assert!((rock_slide.accuracy - expected_accuracy).abs() < 1e-3);
    st_vs.side_one.get_active().ability = Abilities::VICTORYSTAR;
    st_vs.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NONE;
    let mut own_rock_slide = MOVES[&Choices::ROCKSLIDE].clone();
    ability_before_move(
        &mut st_vs,
        &mut own_rock_slide,
        &SideReference::SideOne,
        &mut ins_vs,
    );
    assert_eq!(own_rock_slide.accuracy, 90.0);
    ability_modify_attack_being_used(
        &st_vs,
        &mut own_rock_slide,
        &MOVES[&Choices::SPLASH],
        &SideReference::SideOne,
    );
    assert!((own_rock_slide.accuracy - expected_accuracy).abs() < 1e-3);

    // Pressure counts both foes on spread and mustpressure hazards; Gen4 also counts ally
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

    // Lightning Rod / Storm Drain immunity + SpA boost: Gen5+ true, Gen4 false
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

    // Damp in slot 1 blocks Aftermath.
    let mut st_damp = make_state(
        make_side(
            make_pkmn(PokemonName::ELECTRODE, Abilities::NONE, 200),
            make_pkmn(PokemonName::GOLDUCK, Abilities::DAMP, 200),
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
    assert_eq!(st_damp.side_one.pokemon[PokemonIndex::P0].hp, 200);

    // Strong weather stays if another Desolate Land holder remains active; ends when last leaves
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

    // Remove second carrier -> now switching out clears Harsh Sun
    st_sw.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NONE;
    let b_sw2 = st_sw.serialize();
    let mut i_sw2 = StateInstructions::default();
    ability_on_switch_out(&mut st_sw, &SideReference::SideOne, &mut i_sw2);
    assert_eq!(st_sw.weather.weather_type, Weather::NONE);
    assert_round_trip(&mut st_sw, &b_sw2, &i_sw2);

    // Cotton Down drops Speed of ALL other living actives (both foes + ally)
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

    // End of turn under global Neutralizing Gas in slot 1 suppresses Speed Boost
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

// Showdown 7aa073f data/abilities.ts:2934-2965 (Neutralizing Gas switch-out restarts actives
// only when no second NGas remains, and does not trigger Imposter).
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
    // Incineroar's Intimidate restarted and hit Kingambit -> Defiant activated (+1 net Atk)!
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 1);
    // Ditto's Imposter did NOT trigger on NGas exit (onSwitchIn only)
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P1].id,
        PokemonName::DITTO
    );
    assert_round_trip(&mut state, &before, &ins);

    // With a second NGas carrier on field, switching out first NGas does NOT restart abilities
    state.reverse_instructions(&ins.instruction_list);
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    let b2 = state.serialize();
    let mut i2 = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut i2);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
    assert_round_trip(&mut state, &b2, &i2);
}

// Showdown 7aa073f data/abilities.ts:2116-2131 & sim/pokemon.ts:1291-1301 (Imposter eligibility).
#[test]
fn test_imposter_fails_against_fainted_or_substitute_opposite_foe() {
    let mut state = make_state(
        make_side(
            make_pkmn(PokemonName::DITTO, Abilities::IMPOSTER, 150),
            make_pkmn(PokemonName::PIKACHU, Abilities::NONE, 200),
        ),
        make_side(
            make_pkmn(PokemonName::GARCHOMP, Abilities::NONE, 200),
            make_pkmn(PokemonName::SALAMENCE, Abilities::INTIMIDATE, 0), // opposite slot fainted
        ),
    );
    let before = state.serialize();
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &SideReference::SideOne, &mut ins);
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::DITTO);
    assert!(ins.instruction_list.is_empty());
    assert_eq!(state.serialize(), before);

    // Revive opposite foe behind Substitute: fails in gen5+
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

// Showdown 7aa073f data/abilities.ts:3205-3207 (Pastel Veil onAnySwitchIn cures entering poisoned ally).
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

// Showdown 7aa073f data/abilities.ts:96-103 (Air Lock / Cloud Nine syncs Protosynthesis on enter/exit).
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

    // Cloud Nine switches out -> Sun resumes and Protosynthesis reactivates
    let b_out = state.serialize();
    let mut i_out = StateInstructions::default();
    ability_on_switch_out(&mut state, &SideReference::SideOne, &mut i_out);
    assert!(state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA));
    assert_round_trip(&mut state, &b_out, &i_out);
}

// Showdown 7aa073f data/items.ts:1082 (Clear Amulet onTryBoostPriority: 1) >
// data/abilities.ts:2658 (Mirror Armor priority 0).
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

// Showdown 7aa073f data/abilities.ts:2315 (Leaf Guard) & 4265 (Shields Down):
// when inactive, standard status/type immunities still apply.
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

// Showdown 7aa073f sim/pokemon.ts:883 & data/abilities.ts:3576 (notransform suppresses
// Protosynthesis on a Transformed Ditto even under Sun).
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

// Showdown 7aa073f sim/pokemon.ts:889-893: Neutralizing Gas on any active suppresses the
// target's Clear Body against a move's stat drop (Snarl).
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

// Showdown 7aa073f sim/pokemon.ts:1291-1375: Imposter's Ditto gets its own stats back
// (nature included) when it switches out.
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
