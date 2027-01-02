#![cfg(feature = "doubles")]

use poke_engine::choices::{Choice, Choices, MoveCategory, MoveTarget, MOVES};
use poke_engine::decision::generate_instructions_from_side_actions;
use poke_engine::engine::abilities::{
    ability_modify_attack_against, ability_modify_attack_being_used, telepathy_blocks_ally_move,
    Abilities,
};
#[cfg(feature = "gen9")]
use poke_engine::engine::choice_effects::modify_choice;
use poke_engine::engine::damage_calc::{calculate_damage, calculate_damage_16_rolls, DamageRolls};
use poke_engine::engine::doubles::ally::generate_instructions_against_ally;
use poke_engine::engine::generate_instructions::{
    calculate_damage_rolls, generate_instructions_from_move,
};
use poke_engine::engine::items::{
    item_modify_attack_against, item_modify_attack_being_used, Items,
};
#[cfg(feature = "gen9")]
use poke_engine::engine::state::Terrain;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Weather,
};
use poke_engine::instruction::StateInstructions;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonStatus,
    PokemonType, Side, SideReference, State,
};

fn make_pokemon(
    id: PokemonName,
    level: i8,
    types: (PokemonType, PokemonType),
    stats: (i16, i16, i16, i16, i16, i16),
    ability: Abilities,
    item: Items,
) -> Pokemon {
    let mut p = Pokemon::default();
    p.id = id;
    p.level = level;
    p.types = types;
    p.base_types = types;
    p.hp = stats.0;
    p.maxhp = stats.0;
    p.attack = stats.1;
    p.defense = stats.2;
    p.special_attack = stats.3;
    p.special_defense = stats.4;
    p.speed = stats.5;
    p.ability = ability;
    p.base_ability = ability;
    p.item = item;
    p
}

fn make_doubles_state(a0: Pokemon, a1: Pokemon, b0: Pokemon, b1: Pokemon) -> State {
    let mut state = State::default();
    let mut s1 = Side::default();
    s1.pokemon[PokemonIndex::P0] = a0;
    s1.pokemon[PokemonIndex::P1] = a1;
    for idx in [
        PokemonIndex::P2,
        PokemonIndex::P3,
        PokemonIndex::P4,
        PokemonIndex::P5,
    ] {
        s1.pokemon[idx].hp = 0;
    }
    s1.active_index = PokemonIndex::P0;
    let mut slot_b1 = ActiveSlot::default();
    slot_b1.active_index = PokemonIndex::P1;
    s1.slot_b = Some(slot_b1);

    let mut s2 = Side::default();
    s2.pokemon[PokemonIndex::P0] = b0;
    s2.pokemon[PokemonIndex::P1] = b1;
    for idx in [
        PokemonIndex::P2,
        PokemonIndex::P3,
        PokemonIndex::P4,
        PokemonIndex::P5,
    ] {
        s2.pokemon[idx].hp = 0;
    }
    s2.active_index = PokemonIndex::P0;
    let mut slot_b2 = ActiveSlot::default();
    slot_b2.active_index = PokemonIndex::P1;
    s2.slot_b = Some(slot_b2);

    state.side_one = s1;
    state.side_two = s2;
    state.validate().expect("valid doubles state");
    state
}

fn neutral_pkmn() -> Pokemon {
    make_pokemon(
        PokemonName::PIKACHU,
        50,
        (PokemonType::NORMAL, PokemonType::TYPELESS),
        (200, 100, 100, 100, 100, 100),
        Abilities::NONE,
        Items::NONE,
    )
}

fn move_choice(move_id: Choices, spread_hit: bool) -> Choice {
    let mut c = MOVES.get(&move_id).unwrap().clone();
    c.spread_hit = spread_hit;
    c
}

fn custom_choice(
    move_type: PokemonType,
    category: MoveCategory,
    base_power: f32,
    spread_hit: bool,
) -> Choice {
    Choice {
        move_id: Choices::NONE,
        move_type,
        category,
        base_power,
        spread_hit,
        ..Default::default()
    }
}

fn assert_round_trip(state: &State, branches: &[StateInstructions]) {
    let baseline = state.serialize();
    for branch in branches {
        let mut copy = state.clone();
        copy.apply_instructions(&branch.instruction_list);
        copy.reverse_instructions(&branch.instruction_list);
        assert_eq!(copy.serialize(), baseline);
    }
}

#[test]
fn test_spread_modifier_gen_order_and_singles_absence() {
    let state = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    let spread = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, true);
    let single = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);

    let (max_spread, crit_spread) =
        calculate_damage(&state, &SideReference::SideOne, &spread, DamageRolls::Max).unwrap();
    let (max_single, _) =
        calculate_damage(&state, &SideReference::SideOne, &single, DamageRolls::Max).unwrap();

    assert_eq!(max_single, 46);
    #[cfg(feature = "gen4")]
    {
        assert_eq!(max_spread, 35);
        assert_eq!(crit_spread, 70);
    }
    #[cfg(feature = "gen5")]
    {
        assert_eq!(max_spread, 34);
        assert_eq!(crit_spread, 68);
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    {
        assert_eq!(max_spread, 34);
        assert_eq!(crit_spread, 51);
    }

    let mut singles = State::default();
    singles.side_one.get_active().level = 50;
    let (s_max, _) =
        calculate_damage(&singles, &SideReference::SideOne, &single, DamageRolls::Max).unwrap();
    assert_eq!(s_max, 46);
}

#[test]
fn test_earthquake_turn_applies_spread_only_with_multiple_recipients() {
    let mut spread = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    spread.side_one.pokemon[PokemonIndex::P0].speed = 160;
    spread.side_one.pokemon[PokemonIndex::P1].speed = 140;
    spread.side_two.pokemon[PokemonIndex::P0].speed = 120;
    let attacker = spread.side_one.get_active();
    attacker.replace_move(PokemonMoveIndex::M0, Choices::EARTHQUAKE);
    let mut single = spread.clone();
    single.side_one.pokemon[PokemonIndex::P1].hp = 0;
    single.side_two.pokemon[PokemonIndex::P1].hp = 0;
    let pass = SlotChoice::NONE;
    let earthquake = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target: SlotTarget::None,
    };

    let spread_damage = if cfg!(feature = "gen4") { 32 } else { 31 };
    for (state, expected, other_damage) in [
        (&mut spread, spread_damage, spread_damage),
        (&mut single, 42, 0),
    ] {
        state.validate().unwrap();
        let before = format!("{state:?}");
        let branches = generate_instructions_from_side_actions(
            state,
            &[earthquake, pass],
            &[pass, pass],
            false,
        );
        assert_eq!(before, format!("{state:?}"));
        let [branch] = branches.as_slice() else {
            panic!("expected one Earthquake outcome, got {:?}", branches);
        };
        assert_eq!(branch.percentage, 100.0);
        let ally_hp = state.side_one.pokemon[PokemonIndex::P1].hp;
        let other_foe_hp = state.side_two.pokemon[PokemonIndex::P1].hp;
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(state.side_two.get_active_immutable().hp, 200 - expected);
        assert_eq!(
            state.side_one.pokemon[PokemonIndex::P1].hp,
            ally_hp - other_damage
        );
        assert_eq!(
            state.side_two.pokemon[PokemonIndex::P1].hp,
            other_foe_hp - other_damage
        );
        assert_eq!(state.side_one.active_index, PokemonIndex::P0);
        assert_eq!(state.side_two.active_index, PokemonIndex::P0);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn test_earthquake_on_ally_observes_foe_sword_of_ruin() {
    let mut foe = neutral_pkmn();
    foe.ability = Abilities::SWORDOFRUIN;
    let mut state = make_doubles_state(neutral_pkmn(), neutral_pkmn(), foe, neutral_pkmn());
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::EARTHQUAKE);
    state.validate().unwrap();
    let before = format!("{state:?}");
    let earthquake = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target: SlotTarget::None,
    };
    let branches = generate_instructions_from_side_actions(
        &mut state,
        &[earthquake, SlotChoice::NONE],
        &[SlotChoice::NONE; 2],
        false,
    );
    assert_eq!(before, format!("{state:?}"));
    let mass: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((mass - 100.0).abs() < 0.001);
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        let ally_hp = state.side_one.pokemon[PokemonIndex::P1].hp;
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
        assert_eq!(ally_hp, 159);
    }
}

fn ally_hp_losses(state: &mut State, move_id: Choices, target: SlotTarget) -> Vec<i16> {
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_id);
    state.validate().unwrap();
    let before = format!("{state:?}");
    let slot = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target,
    };
    let branches = generate_instructions_from_side_actions(
        state,
        &[slot, SlotChoice::NONE],
        &[SlotChoice::NONE; 2],
        false,
    );
    assert_eq!(before, format!("{state:?}"));
    let mass: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((mass - 100.0).abs() < 0.001);
    let ally_hp = state.side_one.pokemon[PokemonIndex::P1].hp;
    branches
        .iter()
        .map(|branch| {
            state.apply_instructions(&branch.instruction_list);
            let loss = ally_hp - state.side_one.pokemon[PokemonIndex::P1].hp;
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(before, format!("{state:?}"));
            loss
        })
        .collect()
}

fn with_abilities(abilities: [Abilities; 4]) -> State {
    let [a0, a1, b0, b1] = abilities.map(|ability| {
        let mut pkmn = neutral_pkmn();
        pkmn.ability = ability;
        pkmn.base_ability = ability;
        pkmn
    });
    make_doubles_state(a0, a1, b0, b1)
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn test_earthquake_on_levitate_ally_observes_foe_neutralizing_gas() {
    use Abilities::{LEVITATE, NEUTRALIZINGGAS, NONE};
    let immune = ally_hp_losses(
        &mut with_abilities([NONE, LEVITATE, NONE, NONE]),
        Choices::EARTHQUAKE,
        SlotTarget::None,
    );
    assert!(immune.iter().all(|loss| *loss == 0));
    let gassed = ally_hp_losses(
        &mut with_abilities([NONE, LEVITATE, NEUTRALIZINGGAS, NONE]),
        Choices::EARTHQUAKE,
        SlotTarget::None,
    );
    let plain = ally_hp_losses(
        &mut with_abilities([NONE, NONE, NEUTRALIZINGGAS, NONE]),
        Choices::EARTHQUAKE,
        SlotTarget::None,
    );
    assert!(gassed[0] > 0);
    assert_eq!(gassed, plain);
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn test_dark_move_on_ally_observes_foe_dark_aura_and_aura_break() {
    use Abilities::{AURABREAK, DARKAURA, NONE};
    let at_ally = SlotTarget::Own(1);
    let losses =
        |abilities| ally_hp_losses(&mut with_abilities(abilities), Choices::DARKPULSE, at_ally);
    let plain = losses([NONE, NONE, NONE, NONE]);
    let foe_aura = losses([NONE, NONE, DARKAURA, NONE]);
    let broken = losses([NONE, NONE, DARKAURA, AURABREAK]);
    assert!(foe_aura[0] > plain[0] && broken[0] < plain[0]);
    assert_eq!(foe_aura, losses([DARKAURA, NONE, NONE, NONE]));
    assert_eq!(broken, losses([DARKAURA, AURABREAK, NONE, NONE]));
}

#[test]
fn test_surf_on_ally_observes_foe_air_lock() {
    use Abilities::{AIRLOCK, NONE};
    let rain = |abilities| {
        let mut state = with_abilities(abilities);
        state.weather.weather_type = Weather::RAIN;
        state.weather.turns_remaining = 5;
        ally_hp_losses(&mut state, Choices::SURF, SlotTarget::None)
    };
    let clear = ally_hp_losses(
        &mut with_abilities([NONE, NONE, NONE, NONE]),
        Choices::SURF,
        SlotTarget::None,
    );
    assert!(rain([NONE, NONE, NONE, NONE])[0] > clear[0]);
    assert_eq!(rain([NONE, NONE, AIRLOCK, NONE]), clear);
}

#[test]
fn test_doubles_screens_by_generation_no_stack_crit_infiltrator_and_singles() {
    let mut attacker = neutral_pkmn();
    attacker.attack = 200;
    attacker.special_attack = 200;
    let mut state = make_doubles_state(attacker, neutral_pkmn(), neutral_pkmn(), neutral_pkmn());
    state.side_two.side_conditions.reflect = 5;
    state.side_two.side_conditions.light_screen = 5;

    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);

    let (p_two, p_crit) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    let (s_two, _) =
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max).unwrap();

    #[cfg(feature = "gen4")]
    {
        assert_eq!(p_two, 61);
        assert_eq!(s_two, 61);
        assert_eq!(p_crit, 180);
    }
    #[cfg(feature = "gen5")]
    {
        assert_eq!(p_two, 59);
        assert_eq!(s_two, 59);
        assert_eq!(p_crit, 180);
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    {
        assert_eq!(p_two, 60);
        assert_eq!(s_two, 60);
        assert_eq!(p_crit, 135);
    }

    state.side_two.side_conditions.aurora_veil = 5;
    let (p_both, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    let (s_both, _) =
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max).unwrap();
    assert_eq!(p_both, p_two);
    assert_eq!(s_both, s_two);

    state.side_two.side_conditions.reflect = 0;
    state.side_two.side_conditions.light_screen = 0;
    let (p_veil, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    assert_eq!(p_veil, p_two);

    state.side_two.side_conditions.aurora_veil = 0;
    state.side_two.side_conditions.reflect = 5;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    let (p_one_alive, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    #[cfg(feature = "gen4")]
    assert_eq!(p_one_alive, 46);
    #[cfg(not(feature = "gen4"))]
    assert_eq!(p_one_alive, p_two);

    state.side_two.pokemon[PokemonIndex::P1].hp = 200;
    state.side_one.get_active().ability = Abilities::INFILTRATOR;
    let (p_infiltrator, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    assert_eq!(p_infiltrator, 90);

    let mut singles = State::default();
    singles.side_one.get_active().level = 50;
    singles.side_one.get_active().attack = 200;
    singles.side_two.side_conditions.reflect = 5;
    let (s_single, _) =
        calculate_damage(&singles, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    assert_eq!(s_single, 45);
}

#[test]
fn test_doubles_screens_apply_to_ally_hit_with_round_trip() {
    let mut attacker = neutral_pkmn();
    attacker.attack = 200;
    let mut state = make_doubles_state(attacker, neutral_pkmn(), neutral_pkmn(), neutral_pkmn());
    state.side_one.side_conditions.reflect = 5;
    let mut choice = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    choice.move_id = Choices::TACKLE;
    choice.accuracy = 100.0;

    let branches = generate_instructions_against_ally(
        &mut state,
        &BattlePosition {
            side: SideReference::SideOne,
            slot: 0,
        },
        &mut choice,
        false,
    );
    assert_eq!(branches.len(), 1);
    assert_round_trip(&state, &branches);

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    let dealt = 200 - after.side_one.pokemon[PokemonIndex::P1].hp;
    #[cfg(feature = "gen4")]
    assert_eq!(dealt, (61.0 * 0.925) as i16);
    #[cfg(feature = "gen5")]
    assert_eq!(dealt, (59.0 * 0.925) as i16);
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    assert_eq!(dealt, (60.0 * 0.925) as i16);
}

#[test]
fn test_helping_hand_boosts_bp_by_1_5x_in_doubles() {
    let mut state = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    let choice = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let (base, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    assert_eq!(base, 46);

    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);
    let (boosted, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    assert_eq!(boosted, 68);
}

#[test]
fn test_friend_guard_protects_partner_only_and_respects_mold_breaker_and_ngas() {
    let mut attacker = neutral_pkmn();
    attacker.attack = 200;
    let mut def_partner = neutral_pkmn();
    def_partner.ability = Abilities::FRIENDGUARD;

    let mut state = make_doubles_state(attacker, neutral_pkmn(), neutral_pkmn(), def_partner);
    let choice = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);

    let (dmg, crit) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    #[cfg(feature = "gen4")]
    {
        assert_eq!(dmg, 90);
        assert_eq!(crit, 180);
    }
    #[cfg(feature = "gen5")]
    {
        assert_eq!(dmg, 67);
        assert_eq!(crit, 135);
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    {
        assert_eq!(dmg, 67);
        assert_eq!(crit, 101);
    }

    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    let (mb_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    assert_eq!(mb_dmg, 90);

    state.side_one.get_active().ability = Abilities::NONE;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    let (ngas_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    assert_eq!(ngas_dmg, 90);

    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NONE;
    state.side_two.swap_slots();
    let (self_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    assert_eq!(self_dmg, 90);
}

#[test]
fn test_battery_boosts_partner_special_only_not_self() {
    let mut partner = neutral_pkmn();
    partner.ability = Abilities::BATTERY;
    let mut state = make_doubles_state(neutral_pkmn(), partner, neutral_pkmn(), neutral_pkmn());
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);
    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);

    let (ally_spec, _) =
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max).unwrap();
    let (ally_phys, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    assert_eq!(ally_phys, 46);
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    assert_eq!(ally_spec, 46);
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    assert_eq!(ally_spec, 59);

    state.side_one.swap_slots();
    let self_rolls =
        calculate_damage_rolls(state.clone(), &SideReference::SideOne, spec.clone(), &phys)
            .unwrap();
    assert_eq!(self_rolls[0], 46);
}

#[test]
fn test_power_spot_boosts_partner_physical_and_special_not_self() {
    let mut partner = neutral_pkmn();
    partner.ability = Abilities::POWERSPOT;
    let mut state = make_doubles_state(neutral_pkmn(), partner, neutral_pkmn(), neutral_pkmn());
    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);

    let (p_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    let (s_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max).unwrap();
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    {
        assert_eq!(p_dmg, 59);
        assert_eq!(s_dmg, 59);
    }
    #[cfg(not(any(feature = "gen8", feature = "gen9", feature = "champions")))]
    {
        assert_eq!(p_dmg, 46);
        assert_eq!(s_dmg, 46);
    }

    state.side_one.swap_slots();
    let (self_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    assert_eq!(self_dmg, 46);
}

#[test]
fn test_steely_spirit_self_partner_and_double_stacking() {
    let mut a0 = neutral_pkmn();
    a0.ability = Abilities::STEELYSPIRIT;
    let mut a1 = neutral_pkmn();
    let mut state = make_doubles_state(a0, a1.clone(), neutral_pkmn(), neutral_pkmn());
    let steel = custom_choice(PokemonType::STEEL, MoveCategory::Physical, 100.0, false);
    let normal = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);

    let (self_only, _) =
        calculate_damage(&state, &SideReference::SideOne, &steel, DamageRolls::Max).unwrap();
    let (non_steel, _) =
        calculate_damage(&state, &SideReference::SideOne, &normal, DamageRolls::Max).unwrap();
    assert_eq!(non_steel, 46);

    state.side_one.swap_slots();
    let (partner_only, _) =
        calculate_damage(&state, &SideReference::SideOne, &steel, DamageRolls::Max).unwrap();

    a1.ability = Abilities::STEELYSPIRIT;
    state.side_one.pokemon[PokemonIndex::P1] = a1;
    let (double_stack, _) =
        calculate_damage(&state, &SideReference::SideOne, &steel, DamageRolls::Max).unwrap();

    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    {
        assert_eq!(self_only, 68);
        assert_eq!(partner_only, 68);
        assert_eq!(double_stack, 101);
    }
    #[cfg(not(any(feature = "gen8", feature = "gen9", feature = "champions")))]
    {
        assert_eq!(self_only, 46);
        assert_eq!(partner_only, 46);
        assert_eq!(double_stack, 46);
    }
}

#[test]
fn test_plus_minus_gen4_opposite_only_vs_gen5_plus_any() {
    let mut a0 = neutral_pkmn();
    a0.ability = Abilities::PLUS;
    let mut a1 = neutral_pkmn();
    a1.ability = Abilities::MINUS;
    let mut state = make_doubles_state(a0, a1, neutral_pkmn(), neutral_pkmn());
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);
    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);

    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        68
    );
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );

    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::PLUS;
    let (same_pair, _) =
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max).unwrap();
    #[cfg(feature = "gen4")]
    assert_eq!(same_pair, 46);
    #[cfg(not(feature = "gen4"))]
    assert_eq!(same_pair, 68);
}

#[test]
fn test_flower_gift_in_sun_species_rule_cloud_nine_and_mold_breaker() {
    let mut cherrim = neutral_pkmn();
    cherrim.id = PokemonName::CHERRIM;
    cherrim.ability = Abilities::FLOWERGIFT;

    let mut state = make_doubles_state(
        neutral_pkmn(),
        cherrim.clone(),
        neutral_pkmn(),
        cherrim.clone(),
    );
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;

    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);

    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max)
            .unwrap()
            .0,
        68
    );
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        31
    );

    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );
    state.side_one.get_active().ability = Abilities::NONE;

    state.side_two.get_active().ability = Abilities::CLOUDNINE;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );
    state.side_two.get_active().ability = Abilities::NONE;

    state.side_one.pokemon[PokemonIndex::P1].id = PokemonName::PIKACHU;
    let (non_cherrim, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    #[cfg(feature = "gen4")]
    assert_eq!(non_cherrim, 68);
    #[cfg(not(feature = "gen4"))]
    assert_eq!(non_cherrim, 46);
}

#[test]
fn test_fairy_dark_aura_and_aura_break_field_wide_and_mold_breaker() {
    let mut ally = neutral_pkmn();
    ally.ability = Abilities::FAIRYAURA;
    let mut state = make_doubles_state(neutral_pkmn(), ally, neutral_pkmn(), neutral_pkmn());
    let fairy = custom_choice(PokemonType::FAIRY, MoveCategory::Special, 100.0, false);

    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &fairy, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::FAIRYAURA;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &fairy, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::AURABREAK;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &fairy, DamageRolls::Max)
            .unwrap()
            .0,
        35
    );

    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    let (mb_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &fairy, DamageRolls::Max).unwrap();
    #[cfg(any(feature = "gen6", feature = "gen7"))]
    assert_eq!(mb_dmg, 46);
    #[cfg(not(any(feature = "gen6", feature = "gen7")))]
    assert_eq!(mb_dmg, 60);

    state.side_one.get_active().ability = Abilities::NONE;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NONE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::DARKAURA;
    let dark = custom_choice(PokemonType::DARK, MoveCategory::Special, 100.0, false);
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &dark, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );
}

#[test]
fn test_ruin_abilities_field_wide_self_immunity_no_stack_and_psyshock() {
    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let spec = custom_choice(PokemonType::TYPELESS, MoveCategory::Special, 100.0, false);

    let mut ally = neutral_pkmn();
    ally.ability = Abilities::BEADSOFRUIN;
    let mut state = make_doubles_state(neutral_pkmn(), ally, neutral_pkmn(), neutral_pkmn());
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::BEADSOFRUIN;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );
    state.side_two.get_active().ability = Abilities::BEADSOFRUIN;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );
    state.side_two.get_active().ability = Abilities::NONE;
    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    assert_eq!(
        calculate_damage(&state, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );

    let mut s_tab = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    s_tab.side_two.pokemon[PokemonIndex::P1].ability = Abilities::TABLETSOFRUIN;
    assert_eq!(
        calculate_damage(&s_tab, &SideReference::SideOne, &phys, DamageRolls::Max)
            .unwrap()
            .0,
        35
    );
    s_tab.side_one.get_active().ability = Abilities::TABLETSOFRUIN;
    assert_eq!(
        calculate_damage(&s_tab, &SideReference::SideOne, &phys, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );

    s_tab.side_one.get_active().ability = Abilities::NONE;
    s_tab.side_two.pokemon[PokemonIndex::P1].ability = Abilities::VESSELOFRUIN;
    assert_eq!(
        calculate_damage(&s_tab, &SideReference::SideOne, &spec, DamageRolls::Max)
            .unwrap()
            .0,
        35
    );

    let mut psyshock = move_choice(Choices::PSYSHOCK, false);
    psyshock.move_type = PokemonType::TYPELESS;
    psyshock.base_power = 100.0;
    s_tab.side_two.pokemon[PokemonIndex::P1].ability = Abilities::BEADSOFRUIN;
    assert_eq!(
        calculate_damage(&s_tab, &SideReference::SideOne, &psyshock, DamageRolls::Max)
            .unwrap()
            .0,
        46
    );
    s_tab.side_two.pokemon[PokemonIndex::P1].ability = Abilities::SWORDOFRUIN;
    assert_eq!(
        calculate_damage(&s_tab, &SideReference::SideOne, &psyshock, DamageRolls::Max)
            .unwrap()
            .0,
        60
    );
}

#[test]
fn test_cloud_nine_and_air_lock_in_slot_1_suppress_weather_damage() {
    let mut state = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;
    let fire = custom_choice(PokemonType::FIRE, MoveCategory::Special, 100.0, false);

    let (in_sun, _) =
        calculate_damage(&state, &SideReference::SideOne, &fire, DamageRolls::Max).unwrap();
    assert!(in_sun >= 68);

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::CLOUDNINE;
    let (suppressed, _) =
        calculate_damage(&state, &SideReference::SideOne, &fire, DamageRolls::Max).unwrap();
    assert_eq!(suppressed, 46);

    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    let (restored, _) =
        calculate_damage(&state, &SideReference::SideOne, &fire, DamageRolls::Max).unwrap();
    assert_eq!(restored, in_sun);

    for volatile in [
        PokemonVolatileStatus::TRANSFORMED,
        PokemonVolatileStatus::GASTROACID,
    ] {
        let gas_slot = &mut state.side_one.slot_b.as_mut().unwrap().volatile_statuses;
        gas_slot.insert(volatile);
        assert_eq!(
            calculate_damage(&state, &SideReference::SideOne, &fire, DamageRolls::Max)
                .unwrap()
                .0,
            suppressed,
        );
        state
            .side_one
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .remove(&volatile);
    }
}

#[test]
fn test_telepathy_blocks_ally_damaging_moves_only() {
    let mut ally = neutral_pkmn();
    ally.ability = Abilities::TELEPATHY;
    let mut state = make_doubles_state(neutral_pkmn(), ally, neutral_pkmn(), neutral_pkmn());
    let eq = move_choice(Choices::EARTHQUAKE, true);
    let hh = move_choice(Choices::HELPINGHAND, false);

    let attacker = BattlePosition {
        side: SideReference::SideOne,
        slot: 0,
    };
    let partner = BattlePosition {
        slot: 1,
        ..attacker
    };
    #[cfg(feature = "gen4")]
    assert!(!telepathy_blocks_ally_move(
        &state, &attacker, &partner, &eq
    ));
    #[cfg(not(feature = "gen4"))]
    assert!(telepathy_blocks_ally_move(&state, &attacker, &partner, &eq));
    assert!(!telepathy_blocks_ally_move(
        &state, &attacker, &partner, &hh
    ));

    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    assert!(!telepathy_blocks_ally_move(
        &state, &attacker, &partner, &eq
    ));

    state.side_one.get_active().ability = Abilities::NONE;
    let ally_volatiles = &mut state.side_one.slot_b.as_mut().unwrap().volatile_statuses;
    ally_volatiles.insert(PokemonVolatileStatus::GASTROACID);
    assert!(!telepathy_blocks_ally_move(
        &state, &attacker, &partner, &eq
    ));
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .remove(&PokemonVolatileStatus::GASTROACID);

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    assert!(!telepathy_blocks_ally_move(
        &state, &attacker, &partner, &eq
    ));
}

#[test]
fn test_priority_blockers_protect_ally_and_exempt_foeside_and_weather() {
    for blocker in [
        Abilities::ARMORTAIL,
        Abilities::DAZZLING,
        Abilities::QUEENLYMAJESTY,
    ] {
        let mut foe_partner = neutral_pkmn();
        foe_partner.ability = blocker;
        let mut state =
            make_doubles_state(neutral_pkmn(), neutral_pkmn(), neutral_pkmn(), foe_partner);

        let mut qa = move_choice(Choices::QUICKATTACK, false);
        let def_splash = move_choice(Choices::SPLASH, false);
        let mut out = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut qa,
            &def_splash,
            SideReference::SideOne,
            StateInstructions::default(),
            &mut out,
            false,
        );
        assert_eq!(out.len(), 1);
        assert!(out[0].instruction_list.is_empty());
        assert_round_trip(&state, &out);

        let mut twave = move_choice(Choices::THUNDERWAVE, false);
        twave.priority = 1;
        ability_modify_attack_against(&state, &mut twave, &def_splash, &SideReference::SideOne);
        assert!(twave.status.is_none());

        let mut sr = move_choice(Choices::STEALTHROCK, false);
        sr.priority = 1;
        ability_modify_attack_against(&state, &mut sr, &def_splash, &SideReference::SideOne);
        assert!(sr.side_condition.is_some());

        let mut rain = move_choice(Choices::RAINDANCE, false);
        rain.priority = 1;
        ability_modify_attack_against(&state, &mut rain, &def_splash, &SideReference::SideOne);
        assert_eq!(rain.move_id, Choices::RAINDANCE);
        assert!(rain.flags.protect == MOVES.get(&Choices::RAINDANCE).unwrap().flags.protect);

        let mut perish = move_choice(Choices::PERISHSONG, false);
        perish.priority = 1;
        let mut out_perish = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut perish,
            &def_splash,
            SideReference::SideOne,
            StateInstructions::default(),
            &mut out_perish,
            false,
        );
        assert_eq!(out_perish.len(), 1);
        assert!(out_perish[0].instruction_list.is_empty());
        assert_eq!(perish.move_id, Choices::NONE);
        assert_round_trip(&state, &out_perish);

        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        let mut qa_mb = move_choice(Choices::QUICKATTACK, false);
        let mut out_mb = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut qa_mb,
            &def_splash,
            SideReference::SideOne,
            StateInstructions::default(),
            &mut out_mb,
            false,
        );
        assert!(!out_mb[0].instruction_list.is_empty());
        assert_round_trip(&state, &out_mb);
    }
}

#[test]
fn test_magic_bounce_in_slot_1_reflects_foe_side_hazards_only() {
    let mut foe_partner = neutral_pkmn();
    foe_partner.ability = Abilities::MAGICBOUNCE;
    let mut state = make_doubles_state(neutral_pkmn(), neutral_pkmn(), neutral_pkmn(), foe_partner);
    let def_splash = move_choice(Choices::SPLASH, false);

    let mut sr = move_choice(Choices::STEALTHROCK, false);
    let mut out = vec![];
    generate_instructions_from_move(
        &mut state,
        &mut sr,
        &def_splash,
        SideReference::SideOne,
        StateInstructions::default(),
        &mut out,
        false,
    );
    assert_eq!(out.len(), 1);
    assert_round_trip(&state, &out);
    let mut after = state.clone();
    after.apply_instructions(&out[0].instruction_list);
    assert_eq!(after.side_one.side_conditions.stealth_rock, 1);
    assert_eq!(after.side_two.side_conditions.stealth_rock, 0);

    let mut wow = move_choice(Choices::WILLOWISP, false);
    ability_modify_attack_against(&state, &mut wow, &def_splash, &SideReference::SideOne);
    assert_eq!(wow.target, MoveTarget::Opponent);
    assert_eq!(wow.status.as_ref().unwrap().target, MoveTarget::Opponent);

    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLY);
    let mut spikes = move_choice(Choices::SPIKES, false);
    ability_modify_attack_against(&state, &mut spikes, &def_splash, &SideReference::SideOne);
    assert_eq!(spikes.target, MoveTarget::User);

    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .remove(&PokemonVolatileStatus::FLY);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLY);
    let mut spikes_blocked = move_choice(Choices::SPIKES, false);
    ability_modify_attack_against(
        &state,
        &mut spikes_blocked,
        &def_splash,
        &SideReference::SideOne,
    );
    #[cfg(feature = "gen5")]
    assert_eq!(spikes_blocked.target, MoveTarget::User);
    #[cfg(not(feature = "gen5"))]
    assert_eq!(spikes_blocked.target, MoveTarget::Opponent);
}

#[test]
fn test_def_zero_and_extreme_attack_no_panic() {
    let mut state = make_doubles_state(
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
        neutral_pkmn(),
    );
    let attacker = state.side_one.get_active();
    attacker.level = 100;
    attacker.attack = 4000;
    attacker.special_attack = 4000;
    attacker.ability = Abilities::HUGEPOWER;
    attacker.item = Items::CHOICEBAND;
    state.side_one.attack_boost = 6;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);

    let defender = state.side_two.get_active();
    defender.types = (PokemonType::FIRE, PokemonType::FLYING);
    defender.defense = 0;
    defender.special_defense = 0;

    let mut huge_rock = custom_choice(PokemonType::ROCK, MoveCategory::Physical, 10_000.0, false);
    huge_rock.move_id = Choices::ROCKSLIDE;

    let (rolls, crit_rolls) =
        calculate_damage_16_rolls(&state, &SideReference::SideOne, &huge_rock).unwrap();
    assert!(rolls.iter().all(|&v| v > 0));
    assert!(crit_rolls.iter().all(|&v| v > 0));

    state.side_one.attack_boost = 0;
    state.side_one.get_active().attack = i16::MAX;
    let (rolls_max, crit_max) =
        calculate_damage_16_rolls(&state, &SideReference::SideOne, &huge_rock).unwrap();
    assert!(rolls_max.iter().all(|&v| v > 0));
    assert!(crit_max.iter().all(|&v| v > 0));
}

#[test]
fn test_gen4_life_orb_truncates_13_over_10() {
    let mut attacker = neutral_pkmn();
    attacker.item = Items::LIFEORB;
    let mut defender = neutral_pkmn();
    defender.defense = 200;
    let state = make_doubles_state(attacker, neutral_pkmn(), defender, neutral_pkmn());
    let choice = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 50.0, false);
    let (max_dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Max).unwrap();
    #[cfg(feature = "gen4")]
    assert_eq!(max_dmg, 16);
    #[cfg(not(feature = "gen4"))]
    assert_eq!(max_dmg, 17);
}

#[test]
fn test_ate_and_sheer_force_in_4096_chain_and_no_double_application() {
    let splash = move_choice(Choices::SPLASH, false);

    let mut sylveon = make_pokemon(
        PokemonName::SYLVEON,
        50,
        (PokemonType::FAIRY, PokemonType::TYPELESS),
        (170, 76, 85, 178, 150, 80),
        Abilities::PIXILATE,
        Items::NONE,
    );
    let incin = make_pokemon(
        PokemonName::INCINEROAR,
        50,
        (PokemonType::FIRE, PokemonType::DARK),
        (202, 135, 110, 90, 143, 80),
        Abilities::NONE,
        Items::NONE,
    );
    let mut state = make_doubles_state(
        sylveon.clone(),
        neutral_pkmn(),
        incin.clone(),
        neutral_pkmn(),
    );
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);
    let mut hv = move_choice(Choices::HYPERVOICE, true);
    ability_modify_attack_being_used(&state, &mut hv, &splash, &SideReference::SideOne);
    assert_eq!(hv.move_type, PokemonType::FAIRY);
    assert_eq!(hv.base_power, 90.0);
    let (hv_rolls, _) = calculate_damage_16_rolls(&state, &SideReference::SideOne, &hv).unwrap();
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    assert_eq!(
        hv_rolls,
        [84, 85, 87, 87, 88, 90, 90, 91, 93, 93, 94, 96, 96, 97, 99, 100]
    );
    #[cfg(any(feature = "gen5", feature = "gen6"))]
    assert_eq!(hv_rolls[15], 109);
    #[cfg(feature = "gen4")]
    assert_eq!(hv_rolls[15], 111);

    let mut mb = move_choice(Choices::MOONBLAST, false);
    ability_modify_attack_being_used(&state, &mut mb, &splash, &SideReference::SideOne);
    sylveon.ability = Abilities::NONE;
    let mut state_no_pix =
        make_doubles_state(sylveon, neutral_pkmn(), incin.clone(), neutral_pkmn());
    state_no_pix
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);
    assert_eq!(
        calculate_damage_16_rolls(&state, &SideReference::SideOne, &mb),
        calculate_damage_16_rolls(&state_no_pix, &SideReference::SideOne, &mb)
    );

    let landorus = make_pokemon(
        PokemonName::LANDORUS,
        50,
        (PokemonType::GROUND, PokemonType::FLYING),
        (164, 130, 110, 183, 100, 121),
        Abilities::SHEERFORCE,
        Items::LIFEORB,
    );
    let mut sf_state = make_doubles_state(
        landorus.clone(),
        neutral_pkmn(),
        incin.clone(),
        neutral_pkmn(),
    );
    sf_state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);
    let ep_direct = move_choice(Choices::EARTHPOWER, false);
    let mut ep_pipe = ep_direct.clone();
    ability_modify_attack_being_used(&sf_state, &mut ep_pipe, &splash, &SideReference::SideOne);
    item_modify_attack_being_used(&sf_state, &mut ep_pipe, &SideReference::SideOne);
    assert_eq!(ep_pipe.base_power, 90.0);
    assert_eq!(
        calculate_damage_16_rolls(&sf_state, &SideReference::SideOne, &ep_direct),
        calculate_damage_16_rolls(&sf_state, &SideReference::SideOne, &ep_pipe)
    );

    let mut eq_pipe = move_choice(Choices::EARTHQUAKE, true);
    ability_modify_attack_being_used(&sf_state, &mut eq_pipe, &splash, &SideReference::SideOne);
    item_modify_attack_being_used(&sf_state, &mut eq_pipe, &SideReference::SideOne);
    let mut no_sf_lando = landorus;
    no_sf_lando.ability = Abilities::NONE;
    let mut no_sf_state = make_doubles_state(no_sf_lando, neutral_pkmn(), incin, neutral_pkmn());
    no_sf_state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HELPINGHAND);
    assert_eq!(
        calculate_damage_16_rolls(&sf_state, &SideReference::SideOne, &eq_pipe),
        calculate_damage_16_rolls(&no_sf_state, &SideReference::SideOne, &eq_pipe)
    );
}

#[test]
fn test_before_move_and_calculate_damage_no_double_application() {
    let mut a0 = make_pokemon(
        PokemonName::GARCHOMP,
        50,
        (PokemonType::DRAGON, PokemonType::GROUND),
        (183, 182, 115, 90, 105, 169),
        Abilities::TOUGHCLAWS,
        Items::LIFEORB,
    );
    let mut a1 = neutral_pkmn();
    a1.ability = Abilities::SWORDOFRUIN;
    let mut b0 = make_pokemon(
        PokemonName::INCINEROAR,
        50,
        (PokemonType::FIRE, PokemonType::DARK),
        (202, 135, 122, 90, 143, 80),
        Abilities::FILTER,
        Items::EVIOLITE,
    );
    let mut b1 = neutral_pkmn();
    b1.ability = Abilities::FRIENDGUARD;
    a0.status = PokemonStatus::NONE;
    b0.status = PokemonStatus::NONE;

    let state = make_doubles_state(a0, a1, b0, b1);
    let direct_choice = move_choice(Choices::DRAGONCLAW, false);
    let mut pipeline_choice = direct_choice.clone();
    let def_choice = move_choice(Choices::SPLASH, false);

    ability_modify_attack_being_used(
        &state,
        &mut pipeline_choice,
        &def_choice,
        &SideReference::SideOne,
    );
    ability_modify_attack_against(
        &state,
        &mut pipeline_choice,
        &def_choice,
        &SideReference::SideOne,
    );
    item_modify_attack_being_used(&state, &mut pipeline_choice, &SideReference::SideOne);
    item_modify_attack_against(&state, &mut pipeline_choice, &SideReference::SideOne);

    let direct = calculate_damage_16_rolls(&state, &SideReference::SideOne, &direct_choice);
    let via_pipeline = calculate_damage_16_rolls(&state, &SideReference::SideOne, &pipeline_choice);
    assert_eq!(direct, via_pipeline);

    let mut state = state;
    state.side_one.get_active().hp = 0;
    assert_eq!(
        calculate_damage_16_rolls(&state, &SideReference::SideOne, &direct_choice),
        direct,
    );
}

#[cfg(feature = "champions")]
#[test]
fn test_champions_unseen_fist_and_piercing_drill_bypass_protect_only() {
    for ability in [Abilities::UNSEENFIST, Abilities::PIERCINGDRILL] {
        let machamp = make_pokemon(
            PokemonName::MACHAMP,
            50,
            (PokemonType::FIGHTING, PokemonType::TYPELESS),
            (165, 200, 100, 76, 105, 75),
            ability,
            Items::NONE,
        );
        let snorlax = make_pokemon(
            PokemonName::SNORLAX,
            50,
            (PokemonType::NORMAL, PokemonType::TYPELESS),
            (267, 130, 111, 76, 130, 50),
            Abilities::NONE,
            Items::NONE,
        );
        let mut state = make_doubles_state(machamp, neutral_pkmn(), snorlax, neutral_pkmn());
        let cc = move_choice(Choices::CLOSECOMBAT, false);
        let splash = move_choice(Choices::SPLASH, false);

        let unprot =
            calculate_damage_rolls(state.clone(), &SideReference::SideOne, cc.clone(), &splash)
                .unwrap();
        assert_eq!(unprot[0], 290);
        assert_eq!(unprot[1], 434);

        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);
        let prot =
            calculate_damage_rolls(state.clone(), &SideReference::SideOne, cc.clone(), &splash)
                .unwrap();
        assert_eq!(prot[0], 72);
        assert_eq!(prot[1], 108);

        let mut cc_exec = cc.clone();
        let mut out = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut cc_exec,
            &splash,
            SideReference::SideOne,
            StateInstructions::default(),
            &mut out,
            false,
        );
        assert_eq!(out.len(), 1);
        assert_round_trip(&state, &out);
        let mut after = state.clone();
        after.apply_instructions(&out[0].instruction_list);
        assert_eq!(
            267 - after.side_two.get_active_immutable().hp,
            (72.0 * 0.925) as i16
        );

        state
            .side_two
            .volatile_statuses
            .remove(&PokemonVolatileStatus::PROTECT);
        state.side_two.side_conditions.quick_guard = 1;
        let mp = move_choice(Choices::MACHPUNCH, false);
        let (qg_max, _) =
            calculate_damage(&state, &SideReference::SideOne, &mp, DamageRolls::Max).unwrap();
        state.side_two.side_conditions.quick_guard = 0;
        let (no_qg_max, _) =
            calculate_damage(&state, &SideReference::SideOne, &mp, DamageRolls::Max).unwrap();
        assert_eq!(qg_max, ((no_qg_max as i32 * 1024 + 2047) / 4096) as i16);
    }
}

#[test]
fn test_toxic_boost_champions_2x_vs_standard_1_5x() {
    let mut attacker = neutral_pkmn();
    attacker.ability = Abilities::TOXICBOOST;
    attacker.status = PokemonStatus::POISON;
    let state = make_doubles_state(attacker, neutral_pkmn(), neutral_pkmn(), neutral_pkmn());
    let phys = custom_choice(PokemonType::TYPELESS, MoveCategory::Physical, 100.0, false);
    let (dmg, _) =
        calculate_damage(&state, &SideReference::SideOne, &phys, DamageRolls::Max).unwrap();
    #[cfg(feature = "champions")]
    assert_eq!(dmg, 90);
    #[cfg(not(feature = "champions"))]
    assert_eq!(dmg, 68);
}

#[cfg(feature = "champions")]
#[test]
fn test_smogon_calc_comparison_24_champions_scenarios() {
    let garchomp = |status: PokemonStatus, item: Items| {
        let mut p = make_pokemon(
            PokemonName::GARCHOMP,
            50,
            (PokemonType::DRAGON, PokemonType::GROUND),
            (183, 182, 115, 90, 105, 169),
            Abilities::NONE,
            item,
        );
        p.status = status;
        p
    };
    let incin = |def: i16, spd: i16| {
        make_pokemon(
            PokemonName::INCINEROAR,
            50,
            (PokemonType::FIRE, PokemonType::DARK),
            (202, 135, def, 90, spd, 80),
            Abilities::NONE,
            Items::NONE,
        )
    };
    let gardevoir = |hp: i16, spa: i16, spd: i16| {
        make_pokemon(
            PokemonName::GARDEVOIR,
            50,
            (PokemonType::PSYCHIC, PokemonType::FAIRY),
            (hp, 76, 85, spa, spd, 120),
            Abilities::NONE,
            Items::NONE,
        )
    };
    let charizard = |hp: i16, spa: i16, ab: Abilities| {
        make_pokemon(
            PokemonName::CHARIZARD,
            50,
            (PokemonType::FIRE, PokemonType::FLYING),
            (hp, 93, 98, spa, 105, 130),
            ab,
            Items::NONE,
        )
    };

    let mut count = 0usize;
    let mut check = |id: &'static str,
                     _label: &'static str,
                     state: State,
                     choice: Choice,
                     calc_rolls: [i16; 16],
                     calc_crit: [i16; 16],
                     exact_match: bool,
                     _note: &'static str| {
        let (eng_rolls, eng_crit) =
            calculate_damage_16_rolls(&state, &SideReference::SideOne, &choice).unwrap();
        if exact_match {
            assert_eq!(eng_rolls, calc_rolls, "{id} normal rolls mismatch");
            assert_eq!(eng_crit, calc_crit, "{id} crit rolls mismatch");
        }
        count += 1;
    };

    check(
        "C01",
        "Spread Earthquake (2 foes)",
        make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 143),
            neutral_pkmn(),
        ),
        move_choice(Choices::EARTHQUAKE, true),
        [
            126, 128, 128, 132, 132, 134, 134, 138, 138, 140, 140, 144, 144, 146, 146, 150,
        ],
        [
            188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
        ],
        true,
        "exact",
    );
    check(
        "C02",
        "Non-spread Earthquake (1 foe / commanding excluded)",
        make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 143),
            neutral_pkmn(),
        ),
        move_choice(Choices::EARTHQUAKE, false),
        [
            168, 170, 174, 174, 176, 180, 180, 182, 186, 186, 188, 192, 192, 194, 198, 200,
        ],
        [
            254, 258, 260, 264, 266, 270, 272, 276, 278, 282, 284, 288, 290, 294, 296, 300,
        ],
        true,
        "exact",
    );
    {
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            neutral_pkmn(),
        );
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        check(
            "C03",
            "Spread Earthquake + Helping Hand",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            [
                284, 288, 290, 294, 296, 300, 302, 308, 312, 314, 318, 320, 324, 326, 330, 336,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            neutral_pkmn(),
        );
        s.side_two.side_conditions.reflect = 5;
        check(
            "C04",
            "Spread Earthquake + Reflect (2732/4096)",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                84, 85, 85, 88, 88, 89, 89, 92, 92, 93, 93, 96, 96, 97, 97, 100,
            ],
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            neutral_pkmn(),
        );
        s.side_two.side_conditions.aurora_veil = 5;
        check(
            "C05",
            "Spread Earthquake + Aurora Veil (2732/4096)",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                84, 85, 85, 88, 88, 89, 89, 92, 92, 93, 93, 96, 96, 97, 97, 100,
            ],
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            neutral_pkmn(),
        );
        s.side_two.side_conditions.reflect = 5;
        s.side_two.side_conditions.aurora_veil = 5;
        check(
            "C06",
            "Spread Earthquake + Reflect + Aurora Veil (no stack)",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                84, 85, 85, 88, 88, 89, 89, 92, 92, 93, 93, 96, 96, 97, 97, 100,
            ],
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            true,
            "exact",
        );
    }
    {
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            fg,
        );
        check(
            "C07",
            "Spread Earthquake + Friend Guard (3072/4096)",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                94, 96, 96, 99, 99, 100, 100, 103, 103, 105, 105, 108, 108, 109, 109, 112,
            ],
            [
                141, 144, 145, 148, 148, 150, 153, 154, 154, 157, 159, 162, 162, 163, 166, 168,
            ],
            true,
            "exact",
        );
    }
    {
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            fg,
        );
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        s.side_two.side_conditions.reflect = 5;
        check(
            "C08",
            "Spread EQ + Helping Hand + Reflect + Friend Guard",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                94, 96, 97, 99, 99, 100, 102, 103, 103, 105, 106, 108, 108, 109, 111, 112,
            ],
            [
                213, 216, 217, 220, 222, 225, 226, 231, 234, 235, 238, 240, 243, 244, 247, 252,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            neutral_pkmn(),
        );
        s.side_two.side_conditions.reflect = 5;
        check(
            "C09",
            "Spread EQ + Reflect + Crit (ignores Reflect)",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                84, 85, 85, 88, 88, 89, 89, 92, 92, 93, 93, 96, 96, 97, 97, 100,
            ],
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            true,
            "exact (crit verified)",
        );
    }
    {
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::NONE),
            neutral_pkmn(),
            incin(122, 121),
            fg,
        );
        s.side_two.side_conditions.reflect = 5;
        check(
            "C10",
            "Spread EQ + Reflect + Friend Guard + Crit",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                63, 64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75,
            ],
            [
                141, 144, 145, 148, 148, 150, 153, 154, 154, 157, 159, 162, 162, 163, 166, 168,
            ],
            true,
            "exact (crit verified)",
        );
    }
    {
        let dragapult = make_pokemon(
            PokemonName::DRAGAPULT,
            50,
            (PokemonType::DRAGON, PokemonType::GHOST),
            (163, 172, 95, 108, 95, 200),
            Abilities::INFILTRATOR,
            Items::NONE,
        );
        let mut s = make_doubles_state(dragapult, neutral_pkmn(), incin(122, 121), neutral_pkmn());
        s.side_two.side_conditions.reflect = 5;
        check(
            "C11",
            "Infiltrator ignores Reflect (Dragapult Dragon Claw)",
            s,
            move_choice(Choices::DRAGONCLAW, false),
            [
                64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75, 76,
            ],
            [
                96, 97, 99, 99, 100, 102, 103, 103, 105, 106, 108, 108, 109, 111, 112, 114,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            gardevoir(143, 177, 135),
            neutral_pkmn(),
            incin(110, 143),
            neutral_pkmn(),
        );
        s.side_two.side_conditions.light_screen = 5;
        check(
            "C12",
            "Spread Dazzling Gleam + Light Screen",
            s,
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                28, 29, 29, 29, 30, 30, 30, 31, 31, 31, 32, 32, 32, 33, 33, 34,
            ],
            [
                64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75, 76,
            ],
            true,
            "exact",
        );
    }
    {
        let venusaur = make_pokemon(
            PokemonName::VENUSAUR,
            50,
            (PokemonType::GRASS, PokemonType::POISON),
            (187, 91, 103, 120, 154, 100),
            Abilities::NONE,
            Items::NONE,
        );
        let mut s = make_doubles_state(
            charizard(153, 161, Abilities::NONE),
            neutral_pkmn(),
            venusaur,
            neutral_pkmn(),
        );
        s.weather.weather_type = Weather::SUN;
        s.weather.turns_remaining = 5;
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        check(
            "C13",
            "Spread Heat Wave + Sun + Helping Hand",
            s,
            move_choice(Choices::HEATWAVE, true),
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            [
                284, 288, 290, 294, 296, 300, 302, 308, 312, 314, 318, 320, 324, 326, 330, 336,
            ],
            true,
            "exact",
        );
    }
    {
        let mut s = make_doubles_state(
            charizard(153, 161, Abilities::MEGASOL),
            neutral_pkmn(),
            incin(110, 143),
            neutral_pkmn(),
        );
        s.weather.weather_type = Weather::RAIN;
        s.weather.turns_remaining = 5;
        check(
            "C14",
            "Spread Heat Wave + Mega Sol under Rain",
            s,
            move_choice(Choices::HEATWAVE, true),
            [
                34, 35, 35, 36, 36, 36, 37, 37, 38, 38, 39, 39, 39, 39, 40, 41,
            ],
            [
                51, 52, 53, 54, 54, 54, 55, 56, 57, 57, 57, 58, 59, 60, 60, 61,
            ],
            true,
            "exact",
        );
    }
    {
        let mut fa = neutral_pkmn();
        fa.ability = Abilities::FAIRYAURA;
        let s = make_doubles_state(
            gardevoir(143, 177, 135),
            fa,
            incin(110, 143),
            neutral_pkmn(),
        );
        check(
            "C15",
            "Fairy Aura (field) + Moonblast",
            s,
            move_choice(Choices::MOONBLAST, false),
            [
                88, 90, 90, 91, 93, 94, 94, 96, 97, 97, 99, 100, 100, 102, 103, 105,
            ],
            [
                133, 135, 136, 138, 139, 141, 142, 144, 145, 147, 148, 150, 151, 153, 154, 157,
            ],
            true,
            "exact",
        );
    }
    {
        let hydreigon = make_pokemon(
            PokemonName::HYDREIGON,
            50,
            (PokemonType::DARK, PokemonType::DRAGON),
            (167, 112, 110, 177, 110, 150),
            Abilities::NONE,
            Items::NONE,
        );
        let mut da = neutral_pkmn();
        da.ability = Abilities::DARKAURA;
        let s = make_doubles_state(hydreigon, neutral_pkmn(), gardevoir(175, 145, 170), da);
        check(
            "C16",
            "Dark Aura (field) + Dark Pulse",
            s,
            move_choice(Choices::DARKPULSE, false),
            [
                63, 64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75,
            ],
            [
                94, 96, 97, 99, 99, 100, 102, 103, 103, 105, 106, 108, 108, 109, 111, 112,
            ],
            true,
            "exact",
        );
    }
    {
        let pelipper = make_pokemon(
            PokemonName::PELIPPER,
            50,
            (PokemonType::WATER, PokemonType::FLYING),
            (135, 63, 120, 161, 90, 85),
            Abilities::NONE,
            Items::NONE,
        );
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(pelipper, neutral_pkmn(), incin(110, 143), fg);
        s.weather.weather_type = Weather::RAIN;
        s.weather.turns_remaining = 5;
        s.side_two.side_conditions.light_screen = 5;
        check(
            "C17",
            "Spread Surf + Rain + Light Screen + Friend Guard",
            s,
            move_choice(Choices::SURF, true),
            [
                64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75, 76,
            ],
            [
                144, 145, 148, 148, 150, 153, 154, 154, 157, 159, 162, 162, 163, 166, 168, 171,
            ],
            true,
            "exact",
        );
    }
    check(
        "C18",
        "Spread Rock Slide + Burn (4x SE)",
        make_doubles_state(
            garchomp(PokemonStatus::BURN, Items::NONE),
            neutral_pkmn(),
            charizard(185, 129, Abilities::NONE),
            neutral_pkmn(),
        ),
        move_choice(Choices::ROCKSLIDE, true),
        [
            78, 80, 80, 82, 82, 84, 84, 86, 86, 88, 88, 90, 90, 92, 92, 94,
        ],
        [
            118, 120, 120, 122, 124, 126, 126, 128, 130, 130, 132, 134, 134, 136, 138, 140,
        ],
        true,
        "exact",
    );
    {
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(
            garchomp(PokemonStatus::NONE, Items::LIFEORB),
            neutral_pkmn(),
            incin(122, 121),
            fg,
        );
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        check(
            "C19",
            "Spread EQ + Life Orb + Helping Hand + Friend Guard",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                183, 187, 189, 193, 193, 195, 199, 201, 201, 205, 207, 211, 211, 213, 216, 218,
            ],
            [
                277, 281, 283, 287, 289, 292, 294, 300, 304, 306, 310, 312, 316, 318, 322, 328,
            ],
            true,
            "exact",
        );
    }
    {
        let aboma = make_pokemon(
            PokemonName::ABOMASNOW,
            50,
            (PokemonType::GRASS, PokemonType::ICE),
            (165, 100, 95, 158, 105, 80),
            Abilities::NONE,
            Items::NONE,
        );
        let chomp_def = make_pokemon(
            PokemonName::GARCHOMP,
            50,
            (PokemonType::DRAGON, PokemonType::GROUND),
            (215, 150, 115, 90, 105, 169),
            Abilities::NONE,
            Items::NONE,
        );
        let mut s = make_doubles_state(aboma, neutral_pkmn(), chomp_def, neutral_pkmn());
        s.weather.weather_type = Weather::SNOW;
        s.weather.turns_remaining = 5;
        s.side_two.side_conditions.light_screen = 5;
        s.side_two.side_conditions.aurora_veil = 5;
        check(
            "C20",
            "Spread Blizzard + Snow + Light Screen + Aurora Veil",
            s,
            move_choice(Choices::BLIZZARD, true),
            [
                184, 187, 187, 192, 192, 195, 200, 200, 203, 203, 208, 208, 211, 211, 216, 219,
            ],
            [
                412, 420, 424, 432, 432, 436, 444, 448, 456, 460, 460, 468, 472, 480, 484, 492,
            ],
            true,
            "exact",
        );
    }
    let machamp = make_pokemon(
        PokemonName::MACHAMP,
        50,
        (PokemonType::FIGHTING, PokemonType::TYPELESS),
        (165, 200, 100, 76, 105, 75),
        Abilities::UNSEENFIST,
        Items::NONE,
    );
    let snorlax = make_pokemon(
        PokemonName::SNORLAX,
        50,
        (PokemonType::NORMAL, PokemonType::TYPELESS),
        (267, 130, 111, 76, 130, 50),
        Abilities::NONE,
        Items::NONE,
    );
    {
        let mut s = make_doubles_state(
            machamp.clone(),
            neutral_pkmn(),
            snorlax.clone(),
            neutral_pkmn(),
        );
        s.side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);
        check(
            "C21",
            "Champions Unseen Fist bypassing Protect (0.25x)",
            s,
            move_choice(Choices::CLOSECOMBAT, false),
            [
                61, 62, 63, 63, 64, 65, 66, 66, 67, 68, 69, 69, 70, 71, 72, 72,
            ],
            [
                92, 93, 94, 95, 96, 97, 98, 99, 100, 102, 102, 104, 105, 106, 107, 108,
            ],
            true,
            "exact",
        );
    }
    check(
        "C22",
        "Champions Unseen Fist without Protect (1.0x)",
        make_doubles_state(
            machamp.clone(),
            neutral_pkmn(),
            snorlax.clone(),
            neutral_pkmn(),
        ),
        move_choice(Choices::CLOSECOMBAT, false),
        [
            246, 248, 252, 254, 258, 260, 264, 266, 270, 272, 276, 278, 282, 284, 288, 290,
        ],
        [
            368, 372, 378, 380, 386, 390, 392, 398, 402, 408, 410, 416, 420, 426, 428, 434,
        ],
        true,
        "exact",
    );
    {
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(machamp, neutral_pkmn(), snorlax, fg);
        s.side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);
        s.side_two.side_conditions.reflect = 5;
        let (eng_r, eng_c) = calculate_damage_16_rolls(
            &s,
            &SideReference::SideOne,
            &move_choice(Choices::CLOSECOMBAT, false),
        )
        .unwrap();
        let calc_r = [
            31, 31, 32, 32, 32, 33, 33, 33, 34, 34, 35, 35, 35, 36, 36, 36,
        ];
        let calc_c = [
            69, 70, 70, 71, 72, 73, 73, 74, 75, 76, 76, 78, 79, 79, 80, 81,
        ];
        assert_eq!(
            eng_r,
            [31, 31, 31, 32, 32, 32, 33, 33, 34, 34, 34, 35, 35, 35, 36, 36]
        );
        assert_eq!(
            eng_c,
            [69, 70, 71, 71, 72, 73, 73, 74, 75, 76, 77, 78, 79, 80, 80, 81]
        );
        for i in 0..16 {
            assert!((eng_r[i] - calc_r[i]).abs() <= 1);
            assert!((eng_c[i] - calc_c[i]).abs() <= 1);
        }
        check(
            "C23",
            "Champions Unseen Fist + Protect + Reflect + Friend Guard",
            s,
            move_choice(Choices::CLOSECOMBAT, false),
            calc_r,
            calc_c,
            false,
            "Showdown scripts.ts:469-478 applies bypassProtect AFTER ModifyDamage; calc util.ts:556 applies before (<=1 HP rounding diff)",
        );
    }
    {
        let aboma = make_pokemon(
            PokemonName::ABOMASNOW,
            50,
            (PokemonType::GRASS, PokemonType::ICE),
            (165, 100, 95, 158, 105, 80),
            Abilities::NONE,
            Items::NONE,
        );
        let dnite = make_pokemon(
            PokemonName::DRAGONITE,
            50,
            (PokemonType::DRAGON, PokemonType::FLYING),
            (198, 154, 115, 108, 154, 100),
            Abilities::MULTISCALE,
            Items::NONE,
        );
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(aboma, neutral_pkmn(), dnite, fg);
        s.side_two.side_conditions.light_screen = 5;
        check(
            "C24",
            "Spread Blizzard vs Multiscale Dragonite + Light Screen + Friend Guard",
            s,
            move_choice(Choices::BLIZZARD, true),
            [
                48, 48, 49, 49, 49, 51, 51, 51, 52, 52, 54, 54, 54, 55, 55, 57,
            ],
            [
                108, 109, 109, 112, 112, 114, 114, 117, 118, 118, 121, 121, 123, 123, 126, 127,
            ],
            true,
            "exact",
        );
    }

    assert_eq!(count, 24);
}

#[cfg(feature = "gen9")]
#[test]
fn test_smogon_calc_comparison_26_gen9_scenarios() {
    let flutter = |spa: i16| {
        make_pokemon(
            PokemonName::FLUTTERMANE,
            50,
            (PokemonType::GHOST, PokemonType::FAIRY),
            (130, 67, 75, spa, 155, 205),
            Abilities::PROTOSYNTHESIS,
            Items::NONE,
        )
    };
    let garchomp = make_pokemon(
        PokemonName::GARCHOMP,
        50,
        (PokemonType::DRAGON, PokemonType::GROUND),
        (183, 182, 115, 90, 105, 169),
        Abilities::NONE,
        Items::NONE,
    );
    let incin = |def: i16, spd: i16| {
        make_pokemon(
            PokemonName::INCINEROAR,
            50,
            (PokemonType::FIRE, PokemonType::DARK),
            (202, 135, def, 90, spd, 80),
            Abilities::NONE,
            Items::NONE,
        )
    };

    let mut count = 0usize;
    let mut check = |id: &'static str,
                     _label: &'static str,
                     state: State,
                     choice: Choice,
                     calc_rolls: [i16; 16],
                     calc_crit: [i16; 16],
                     exact_match: bool,
                     _note: &'static str| {
        let (eng_rolls, eng_crit) =
            calculate_damage_16_rolls(&state, &SideReference::SideOne, &choice).unwrap();
        if exact_match {
            assert_eq!(eng_rolls, calc_rolls, "{id} normal rolls mismatch");
            assert_eq!(eng_crit, calc_crit, "{id} crit rolls mismatch");
        }
        count += 1;
    };

    {
        let mut bat = neutral_pkmn();
        bat.ability = Abilities::BATTERY;
        check(
            "G9_01",
            "Battery (ally) + Special move (Thunderbolt)",
            make_doubles_state(flutter(187), bat, incin(110, 156), neutral_pkmn()),
            move_choice(Choices::THUNDERBOLT, false),
            [
                53, 54, 54, 55, 56, 56, 57, 57, 58, 59, 59, 60, 61, 61, 62, 63,
            ],
            [
                79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94,
            ],
            true,
            "exact",
        );
    }
    {
        let mut bat = neutral_pkmn();
        bat.ability = Abilities::BATTERY;
        check(
            "G9_02",
            "Battery (ally) does NOT boost Physical move",
            make_doubles_state(garchomp.clone(), bat, incin(123, 121), neutral_pkmn()),
            move_choice(Choices::EARTHQUAKE, true),
            [
                126, 128, 128, 132, 132, 134, 134, 138, 138, 140, 140, 144, 144, 146, 146, 150,
            ],
            [
                188, 192, 194, 198, 198, 200, 204, 206, 206, 210, 212, 216, 216, 218, 222, 224,
            ],
            true,
            "exact",
        );
    }
    {
        let mut ps = neutral_pkmn();
        ps.ability = Abilities::POWERSPOT;
        check(
            "G9_03",
            "Power Spot (ally) + Physical spread EQ",
            make_doubles_state(garchomp.clone(), ps, incin(123, 121), neutral_pkmn()),
            move_choice(Choices::EARTHQUAKE, true),
            [
                162, 164, 164, 168, 168, 170, 174, 174, 176, 180, 180, 182, 186, 186, 188, 192,
            ],
            [
                242, 246, 248, 252, 254, 258, 260, 264, 266, 270, 272, 276, 278, 282, 284, 288,
            ],
            true,
            "exact",
        );
    }
    {
        let mut ps = neutral_pkmn();
        ps.ability = Abilities::POWERSPOT;
        check(
            "G9_04",
            "Power Spot (ally) + Special spread Dazzling Gleam",
            make_doubles_state(flutter(187), ps, incin(110, 156), neutral_pkmn()),
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                52, 54, 54, 54, 55, 55, 57, 57, 58, 58, 58, 60, 60, 61, 61, 63,
            ],
            [
                79, 81, 81, 82, 84, 84, 85, 85, 87, 88, 88, 90, 91, 91, 93, 94,
            ],
            true,
            "exact",
        );
    }
    let perrserker = make_pokemon(
        PokemonName::PERRSERKER,
        50,
        (PokemonType::STEEL, PokemonType::TYPELESS),
        (145, 178, 120, 63, 80, 70),
        Abilities::STEELYSPIRIT,
        Items::NONE,
    );
    check(
        "G9_05",
        "Steely Spirit (self) + Iron Head",
        make_doubles_state(
            perrserker.clone(),
            neutral_pkmn(),
            incin(143, 110),
            neutral_pkmn(),
        ),
        move_choice(Choices::IRONHEAD, false),
        [
            42, 42, 43, 43, 44, 45, 45, 45, 46, 46, 47, 48, 48, 48, 49, 50,
        ],
        [
            63, 64, 65, 66, 66, 67, 68, 69, 69, 70, 71, 72, 72, 73, 74, 75,
        ],
        true,
        "exact",
    );
    {
        let kingambit = make_pokemon(
            PokemonName::KINGAMBIT,
            50,
            (PokemonType::DARK, PokemonType::STEEL),
            (175, 205, 140, 72, 105, 70),
            Abilities::DEFIANT,
            Items::NONE,
        );
        let s = make_doubles_state(
            kingambit,
            perrserker.clone(),
            incin(143, 110),
            neutral_pkmn(),
        );
        check(
            "G9_06",
            "Steely Spirit (ally) + Iron Head",
            s,
            move_choice(Choices::IRONHEAD, false),
            [
                48, 49, 49, 50, 51, 51, 52, 52, 53, 54, 54, 54, 55, 56, 57, 57,
            ],
            [
                72, 73, 75, 75, 76, 77, 78, 78, 79, 81, 81, 82, 83, 84, 84, 86,
            ],
            true,
            "exact",
        );
    }
    check(
        "G9_07",
        "Double Steely Spirit (self + ally, 2.25x)",
        make_doubles_state(
            perrserker.clone(),
            perrserker,
            incin(143, 110),
            neutral_pkmn(),
        ),
        move_choice(Choices::IRONHEAD, false),
        [
            63, 64, 65, 66, 66, 67, 68, 69, 69, 70, 71, 72, 72, 73, 74, 75,
        ],
        [
            95, 96, 97, 99, 99, 101, 102, 103, 104, 105, 106, 108, 108, 110, 111, 112,
        ],
        true,
        "exact",
    );
    {
        let mut bor = neutral_pkmn();
        bor.ability = Abilities::BEADSOFRUIN;
        check(
            "G9_08",
            "Beads of Ruin (field) + Dazzling Gleam spread",
            make_doubles_state(flutter(187), bor, incin(110, 156), neutral_pkmn()),
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                54, 54, 55, 55, 57, 57, 58, 58, 58, 60, 60, 61, 61, 63, 63, 64,
            ],
            [
                81, 82, 82, 84, 84, 85, 87, 87, 88, 90, 90, 91, 93, 93, 94, 96,
            ],
            true,
            "exact",
        );
    }
    {
        let mut bor = neutral_pkmn();
        bor.ability = Abilities::BEADSOFRUIN;
        let mut s = make_doubles_state(flutter(187), bor, incin(110, 156), neutral_pkmn());
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        s.side_two.side_conditions.light_screen = 5;
        check(
            "G9_09",
            "Beads of Ruin + Light Screen + Helping Hand",
            s,
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                54, 55, 55, 56, 56, 57, 58, 58, 59, 60, 60, 61, 62, 62, 63, 64,
            ],
            [
                121, 123, 124, 126, 127, 129, 130, 132, 133, 135, 136, 138, 139, 141, 142, 144,
            ],
            true,
            "exact",
        );
    }
    {
        let dnite = make_pokemon(
            PokemonName::DRAGONITE,
            50,
            (PokemonType::DRAGON, PokemonType::FLYING),
            (166, 204, 115, 108, 120, 100),
            Abilities::INNERFOCUS,
            Items::NONE,
        );
        let mut sor = neutral_pkmn();
        sor.ability = Abilities::SWORDOFRUIN;
        check(
            "G9_10",
            "Sword of Ruin (field) + Earthquake spread",
            make_doubles_state(dnite, sor, incin(143, 110), neutral_pkmn()),
            move_choice(Choices::EARTHQUAKE, true),
            [
                108, 110, 110, 112, 112, 114, 116, 116, 118, 120, 120, 122, 124, 124, 126, 128,
            ],
            [
                162, 164, 166, 168, 170, 172, 174, 176, 178, 180, 182, 184, 186, 188, 190, 192,
            ],
            true,
            "exact",
        );
    }
    {
        let urshifu = make_pokemon(
            PokemonName::URSHIFU,
            50,
            (PokemonType::FIGHTING, PokemonType::DARK),
            (175, 200, 120, 74, 80, 117),
            Abilities::UNSEENFIST,
            Items::NONE,
        );
        let mut tor = neutral_pkmn();
        tor.ability = Abilities::TABLETSOFRUIN;
        check(
            "G9_11",
            "Tablets of Ruin (field) + Close Combat",
            make_doubles_state(urshifu, neutral_pkmn(), incin(143, 110), tor),
            move_choice(Choices::CLOSECOMBAT, false),
            [
                144, 146, 146, 150, 150, 152, 152, 156, 158, 158, 162, 162, 164, 164, 168, 170,
            ],
            [
                216, 218, 218, 222, 224, 228, 230, 234, 236, 236, 240, 242, 246, 248, 252, 254,
            ],
            true,
            "exact",
        );
    }
    {
        let mut vor = neutral_pkmn();
        vor.ability = Abilities::VESSELOFRUIN;
        check(
            "G9_12",
            "Vessel of Ruin (field) + Dazzling Gleam spread",
            make_doubles_state(flutter(187), neutral_pkmn(), incin(110, 156), vor),
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                31, 31, 31, 33, 33, 33, 33, 34, 34, 34, 34, 36, 36, 36, 36, 37,
            ],
            [
                46, 46, 48, 48, 48, 49, 49, 51, 51, 51, 52, 52, 52, 54, 54, 55,
            ],
            true,
            "exact",
        );
    }
    {
        let mut fa = neutral_pkmn();
        fa.ability = Abilities::FAIRYAURA;
        let mut ab = neutral_pkmn();
        ab.ability = Abilities::AURABREAK;
        check(
            "G9_13",
            "Fairy Aura + Aura Break + Dazzling Gleam spread",
            make_doubles_state(flutter(187), fa, incin(110, 156), ab),
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                31, 31, 31, 33, 33, 33, 33, 34, 34, 34, 34, 36, 36, 36, 36, 37,
            ],
            [
                46, 46, 48, 48, 48, 49, 49, 51, 51, 51, 52, 52, 52, 54, 54, 55,
            ],
            true,
            "exact",
        );
    }
    {
        let chiyu = make_pokemon(
            PokemonName::CHIYU,
            50,
            (PokemonType::DARK, PokemonType::FIRE),
            (130, 90, 100, 187, 140, 167),
            Abilities::BLAZE,
            Items::NONE,
        );
        let cress = make_pokemon(
            PokemonName::CRESSELIA,
            50,
            (PokemonType::PSYCHIC, PokemonType::TYPELESS),
            (227, 81, 130, 95, 176, 105),
            Abilities::LEVITATE,
            Items::NONE,
        );
        let mut da = neutral_pkmn();
        da.ability = Abilities::DARKAURA;
        let mut ab = neutral_pkmn();
        ab.ability = Abilities::AURABREAK;
        check(
            "G9_14",
            "Dark Aura + Aura Break + Snarl spread",
            make_doubles_state(chiyu, da, cress, ab),
            move_choice(Choices::SNARL, true),
            [
                38, 38, 38, 42, 42, 42, 42, 42, 42, 44, 44, 44, 44, 44, 44, 48,
            ],
            [
                60, 60, 60, 62, 62, 62, 62, 66, 66, 66, 66, 68, 68, 68, 68, 72,
            ],
            true,
            "exact",
        );
    }
    {
        let plusle = make_pokemon(
            PokemonName::PLUSLE,
            50,
            (PokemonType::ELECTRIC, PokemonType::TYPELESS),
            (135, 63, 60, 137, 95, 161),
            Abilities::PLUS,
            Items::NONE,
        );
        let mut minun = neutral_pkmn();
        minun.ability = Abilities::MINUS;
        check(
            "G9_15",
            "Plus + Minus ally (1.5x SpA) + Thunderbolt",
            make_doubles_state(plusle, minun, incin(110, 156), neutral_pkmn()),
            move_choice(Choices::THUNDERBOLT, false),
            [
                67, 69, 69, 70, 72, 72, 73, 73, 75, 75, 76, 76, 78, 78, 79, 81,
            ],
            [
                102, 103, 105, 106, 108, 108, 109, 111, 112, 114, 114, 115, 117, 118, 120, 121,
            ],
            true,
            "exact",
        );
    }
    {
        let minun = make_pokemon(
            PokemonName::MINUN,
            50,
            (PokemonType::ELECTRIC, PokemonType::TYPELESS),
            (135, 54, 70, 127, 105, 161),
            Abilities::MINUS,
            Items::NONE,
        );
        let mut partner = neutral_pkmn();
        partner.ability = Abilities::MINUS;
        check(
            "G9_16",
            "Minus + Minus ally (Gen 5+ allows same) + Thunderbolt",
            make_doubles_state(minun, partner, incin(110, 156), neutral_pkmn()),
            move_choice(Choices::THUNDERBOLT, false),
            [
                63, 64, 64, 66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75,
            ],
            [
                94, 96, 97, 99, 99, 100, 102, 103, 103, 105, 106, 108, 108, 109, 111, 112,
            ],
            true,
            "exact",
        );
    }
    {
        let mut cherrim = neutral_pkmn();
        cherrim.id = PokemonName::CHERRIM;
        cherrim.ability = Abilities::FLOWERGIFT;
        let mut s = make_doubles_state(garchomp.clone(), cherrim, incin(143, 110), neutral_pkmn());
        s.weather.weather_type = Weather::SUN;
        s.weather.turns_remaining = 5;
        check(
            "G9_17",
            "Flower Gift (ally in Sun) + Physical spread EQ",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [
                162, 164, 164, 168, 168, 170, 174, 174, 176, 180, 180, 182, 186, 186, 188, 192,
            ],
            [
                242, 246, 248, 252, 254, 258, 260, 264, 266, 270, 272, 276, 278, 282, 284, 288,
            ],
            true,
            "exact",
        );
    }
    {
        let mut cherrim = neutral_pkmn();
        cherrim.id = PokemonName::CHERRIM;
        cherrim.ability = Abilities::FLOWERGIFT;
        let mut s = make_doubles_state(flutter(187), neutral_pkmn(), incin(110, 156), cherrim);
        s.weather.weather_type = Weather::SUN;
        s.weather.turns_remaining = 5;
        check(
            "G9_18",
            "Flower Gift (defender ally in Sun) + Moonblast",
            s,
            move_choice(Choices::MOONBLAST, false),
            [
                43, 45, 45, 45, 46, 46, 46, 48, 48, 48, 49, 49, 49, 51, 51, 52,
            ],
            [
                66, 66, 67, 67, 69, 69, 70, 70, 72, 72, 73, 73, 75, 75, 76, 78,
            ],
            true,
            "exact",
        );
    }
    {
        let mut fm = flutter(187);
        fm.ability = Abilities::BEADSOFRUIN;
        let mut ps = neutral_pkmn();
        ps.ability = Abilities::POWERSPOT;
        let mut inc = incin(110, 156);
        inc.ability = Abilities::FAIRYAURA;
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let mut s = make_doubles_state(fm, ps, inc, fg);
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        s.side_two.side_conditions.light_screen = 5;
        let (eng_r, eng_c) = calculate_damage_16_rolls(
            &s,
            &SideReference::SideOne,
            &move_choice(Choices::DAZZLINGGLEAM, true),
        )
        .unwrap();
        assert_eq!(
            eng_r,
            [71, 71, 72, 73, 74, 74, 76, 77, 77, 78, 79, 80, 80, 81, 82, 83]
        );
        assert_eq!(
            eng_c,
            [158, 160, 162, 164, 165, 167, 169, 171, 173, 175, 176, 178, 181, 182, 184, 187]
        );
        let calc_r = [
            70, 71, 71, 72, 73, 74, 75, 76, 77, 77, 78, 79, 80, 80, 81, 83,
        ];
        let calc_c = [
            157, 158, 160, 163, 164, 166, 169, 169, 172, 174, 175, 178, 180, 181, 183, 185,
        ];
        for i in 0..16 {
            assert!((eng_r[i] - calc_r[i]).abs() <= 1);
            assert!((eng_c[i] - calc_c[i]).abs() <= 2);
        }
        check(
            "G9_19",
            "Mega stack: Beads+FairyAura+PowerSpot+HH+LS+FG",
            s,
            move_choice(Choices::DAZZLINGGLEAM, true),
            calc_r,
            calc_c,
            false,
            "Showdown BasePower prio PowerSpot(22)->FairyAura(20)->HH(10) gives mod 10625 (BP 208); calc gen789.ts:1136,1193,1220 pushes HH->FairyAura->PowerSpot giving 10624 (BP 207, <=1/2 HP diff)",
        );
    }
    {
        let chiyu = make_pokemon(
            PokemonName::CHIYU,
            50,
            (PokemonType::DARK, PokemonType::FIRE),
            (131, 90, 100, 155, 140, 152),
            Abilities::BEADSOFRUIN,
            Items::NONE,
        );
        let mut bor = neutral_pkmn();
        bor.ability = Abilities::BEADSOFRUIN;
        check(
            "G9_20",
            "Beads of Ruin self-immunity (defender is Chi-Yu)",
            make_doubles_state(flutter(187), bor, chiyu, neutral_pkmn()),
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                46, 46, 48, 48, 48, 49, 49, 51, 51, 51, 52, 52, 52, 54, 54, 55,
            ],
            [
                69, 70, 70, 72, 72, 73, 75, 75, 76, 76, 78, 78, 79, 79, 81, 82,
            ],
            true,
            "exact",
        );
    }
    {
        let excadrill = make_pokemon(
            PokemonName::EXCADRILL,
            50,
            (PokemonType::GROUND, PokemonType::STEEL),
            (185, 187, 80, 63, 85, 154),
            Abilities::MOLDBREAKER,
            Items::NONE,
        );
        let mut fg = neutral_pkmn();
        fg.ability = Abilities::FRIENDGUARD;
        let s = make_doubles_state(excadrill, neutral_pkmn(), incin(143, 110), fg);
        let (eng_r, eng_c) = calculate_damage_16_rolls(
            &s,
            &SideReference::SideOne,
            &move_choice(Choices::EARTHQUAKE, true),
        )
        .unwrap();
        assert_eq!(
            eng_r,
            [110, 110, 114, 114, 116, 116, 120, 120, 120, 122, 122, 126, 126, 128, 128, 132]
        );
        assert_eq!(
            eng_c,
            [168, 168, 170, 174, 174, 176, 180, 180, 182, 186, 186, 188, 192, 192, 194, 198]
        );
        check(
            "G9_21",
            "Mold Breaker ignores Friend Guard",
            s,
            move_choice(Choices::EARTHQUAKE, true),
            [82, 82, 85, 85, 87, 87, 90, 90, 90, 91, 91, 94, 94, 96, 96, 99],
            [126, 126, 127, 130, 130, 132, 135, 135, 136, 139, 139, 141, 144, 144, 145, 148],
            false,
            "Showdown abilities.ts:1541 marks Friend Guard breakable: 1 (Mold Breaker ignores -> 110-132); calc gen789.ts:1777 omits Mold Breaker check on isFriendGuard (82-99)",
        );
    }
    {
        let excadrill = make_pokemon(
            PokemonName::EXCADRILL,
            50,
            (PokemonType::GROUND, PokemonType::STEEL),
            (185, 187, 80, 63, 85, 154),
            Abilities::MOLDBREAKER,
            Items::NONE,
        );
        let mut fa = neutral_pkmn();
        fa.ability = Abilities::FAIRYAURA;
        let mut ab = neutral_pkmn();
        ab.ability = Abilities::AURABREAK;
        let s = make_doubles_state(excadrill, fa, incin(143, 110), ab);
        let (eng_r, eng_c) = calculate_damage_16_rolls(
            &s,
            &SideReference::SideOne,
            &move_choice(Choices::PLAYROUGH, false),
        )
        .unwrap();
        assert_eq!(
            eng_r,
            [60, 61, 61, 62, 63, 63, 64, 65, 66, 66, 67, 68, 68, 69, 70, 71]
        );
        assert_eq!(
            eng_c,
            [90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 106]
        );
        check(
            "G9_22",
            "Mold Breaker keeps Fairy Aura (Gen 9) & ignores Aura Break",
            s,
            move_choice(Choices::PLAYROUGH, false),
            [34, 34, 34, 35, 35, 36, 36, 36, 37, 37, 38, 38, 38, 39, 39, 40],
            [51, 51, 52, 52, 53, 54, 54, 55, 55, 56, 57, 57, 58, 58, 59, 60],
            false,
            "Showdown abilities.ts:305 marks Aura Break breakable: 1 & Fairy Aura non-breakable in Gen 8+ (60-71); calc gen789.ts:1187 omits Mold Breaker check on isAuraBreak (34-40)",
        );
    }
    {
        let armarouge = make_pokemon(
            PokemonName::ARMAROUGE,
            50,
            (PokemonType::FIRE, PokemonType::PSYCHIC),
            (160, 72, 120, 194, 100, 95),
            Abilities::NONE,
            Items::CHOICESPECS,
        );
        let amoonguss = make_pokemon(
            PokemonName::AMOONGUSS,
            50,
            (PokemonType::GRASS, PokemonType::POISON),
            (221, 94, 90, 105, 132, 50),
            Abilities::NONE,
            Items::NONE,
        );
        let mut s = make_doubles_state(armarouge, neutral_pkmn(), amoonguss, neutral_pkmn());
        s.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
        s.terrain.turns_remaining = 5;
        let mut ef = move_choice(Choices::EXPANDINGFORCE, true);
        modify_choice(
            &s,
            &mut ef,
            &move_choice(Choices::SPLASH, false),
            &SideReference::SideOne,
        );
        check(
            "G9_23",
            "Choice Specs + Psychic Terrain + Expanding Force spread",
            s,
            ef,
            [
                290, 294, 300, 302, 306, 308, 312, 314, 318, 324, 326, 330, 332, 336, 338, 344,
            ],
            [
                438, 440, 446, 452, 458, 462, 468, 474, 476, 482, 488, 494, 498, 504, 510, 516,
            ],
            true,
            "exact",
        );
    }
    {
        let ttar = make_pokemon(
            PokemonName::TYRANITAR,
            50,
            (PokemonType::ROCK, PokemonType::DARK),
            (207, 154, 130, 103, 154, 81),
            Abilities::NONE,
            Items::ASSAULTVEST,
        );
        let mut bor = neutral_pkmn();
        bor.ability = Abilities::BEADSOFRUIN;
        let mut s = make_doubles_state(flutter(205), bor, ttar, neutral_pkmn());
        s.weather.weather_type = Weather::SAND;
        s.weather.turns_remaining = 5;
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTOSYNTHESISSPA);
        check(
            "G9_24",
            "Assault Vest + Sandstorm Rock SpD + Beads of Ruin + Protosynthesis SpA",
            s,
            move_choice(Choices::DAZZLINGGLEAM, true),
            [
                68, 72, 72, 72, 72, 74, 74, 74, 78, 78, 78, 78, 80, 80, 80, 84,
            ],
            [
                104, 108, 108, 108, 110, 110, 114, 114, 116, 116, 116, 120, 120, 122, 122, 126,
            ],
            true,
            "exact",
        );
    }

    {
        let sylveon = make_pokemon(
            PokemonName::SYLVEON,
            50,
            (PokemonType::FAIRY, PokemonType::TYPELESS),
            (170, 76, 85, 178, 150, 80),
            Abilities::PIXILATE,
            Items::NONE,
        );
        let mut s = make_doubles_state(sylveon, neutral_pkmn(), incin(110, 143), neutral_pkmn());
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        let mut hv = move_choice(Choices::HYPERVOICE, true);
        ability_modify_attack_being_used(
            &s,
            &mut hv,
            &move_choice(Choices::SPLASH, false),
            &SideReference::SideOne,
        );
        check(
            "G9_25",
            "Pixilate Hyper Voice (spread) + Helping Hand (4096-chain prio 23)",
            s,
            hv,
            [
                84, 85, 87, 87, 88, 90, 90, 91, 93, 93, 94, 96, 96, 97, 99, 100,
            ],
            [
                127, 129, 130, 132, 133, 135, 136, 138, 139, 141, 142, 144, 145, 147, 148, 150,
            ],
            true,
            "exact",
        );
    }
    {
        let landorus = make_pokemon(
            PokemonName::LANDORUS,
            50,
            (PokemonType::GROUND, PokemonType::FLYING),
            (164, 130, 110, 183, 100, 121),
            Abilities::SHEERFORCE,
            Items::LIFEORB,
        );
        let mut s = make_doubles_state(landorus, neutral_pkmn(), incin(110, 143), neutral_pkmn());
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::HELPINGHAND);
        let mut ep = move_choice(Choices::EARTHPOWER, false);
        ability_modify_attack_being_used(
            &s,
            &mut ep,
            &move_choice(Choices::SPLASH, false),
            &SideReference::SideOne,
        );
        item_modify_attack_being_used(&s, &mut ep, &SideReference::SideOne);
        check(
            "G9_26",
            "Sheer Force Earth Power + Helping Hand + Life Orb (4096-chain prio 21)",
            s,
            ep,
            [
                330, 335, 338, 343, 346, 351, 354, 359, 361, 367, 369, 374, 377, 382, 385, 393,
            ],
            [
                499, 502, 510, 515, 523, 525, 533, 538, 546, 549, 556, 562, 569, 572, 580, 588,
            ],
            true,
            "exact",
        );
    }

    assert_eq!(count, 26);
}

#[cfg(feature = "gen4")]
#[test]
fn test_smogon_calc_comparison_gen4_scenarios() {
    let metagross = make_pokemon(
        PokemonName::METAGROSS,
        50,
        (PokemonType::STEEL, PokemonType::PSYCHIC),
        (155, 205, 150, 103, 110, 90),
        Abilities::CLEARBODY,
        Items::LIFEORB,
    );
    let ttar = make_pokemon(
        PokemonName::TYRANITAR,
        50,
        (PokemonType::ROCK, PokemonType::DARK),
        (207, 154, 165, 103, 120, 81),
        Abilities::SANDSTREAM,
        Items::NONE,
    );
    let mut s1 = make_doubles_state(metagross, neutral_pkmn(), ttar, neutral_pkmn());
    s1.side_two.side_conditions.reflect = 5;
    let (r1, c1) = calculate_damage_16_rolls(
        &s1,
        &SideReference::SideOne,
        &move_choice(Choices::EARTHQUAKE, true),
    )
    .unwrap();
    assert_eq!(
        r1,
        [62, 62, 64, 64, 64, 66, 66, 68, 68, 68, 70, 70, 70, 72, 72, 74]
    );
    assert_eq!(
        c1,
        [184, 186, 188, 190, 194, 196, 198, 200, 202, 204, 206, 208, 210, 212, 214, 218]
    );

    let latios = make_pokemon(
        PokemonName::LATIOS,
        50,
        (PokemonType::DRAGON, PokemonType::PSYCHIC),
        (155, 99, 100, 182, 130, 143),
        Abilities::LEVITATE,
        Items::LIFEORB,
    );
    let bronzong = make_pokemon(
        PokemonName::BRONZONG,
        50,
        (PokemonType::STEEL, PokemonType::PSYCHIC),
        (174, 109, 136, 99, 184, 47),
        Abilities::LEVITATE,
        Items::NONE,
    );
    let mut s2 = make_doubles_state(latios, neutral_pkmn(), bronzong, neutral_pkmn());
    s2.side_two.side_conditions.light_screen = 5;
    let (r2, c2) = calculate_damage_16_rolls(
        &s2,
        &SideReference::SideOne,
        &move_choice(Choices::PSYCHIC, false),
    )
    .unwrap();
    assert_eq!(
        r2,
        [11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 12, 12, 12, 13, 13, 13]
    );
    assert_eq!(
        c2,
        [33, 34, 34, 34, 35, 35, 36, 36, 36, 37, 37, 37, 38, 38, 39, 39]
    );
}

#[cfg(feature = "gen5")]
#[test]
fn test_smogon_calc_comparison_gen5_scenarios() {
    let politoed = make_pokemon(
        PokemonName::POLITOED,
        50,
        (PokemonType::WATER, PokemonType::TYPELESS),
        (165, 85, 95, 156, 120, 90),
        Abilities::WATERABSORB,
        Items::NONE,
    );
    let ttar = make_pokemon(
        PokemonName::TYRANITAR,
        50,
        (PokemonType::ROCK, PokemonType::DARK),
        (207, 154, 130, 103, 154, 81),
        Abilities::SANDSTREAM,
        Items::NONE,
    );
    let mut fg = neutral_pkmn();
    fg.ability = Abilities::FRIENDGUARD;
    let mut s = make_doubles_state(politoed, neutral_pkmn(), ttar, fg);
    s.weather.weather_type = Weather::RAIN;
    s.weather.turns_remaining = 5;
    s.side_two.side_conditions.light_screen = 5;
    let (r, c) = calculate_damage_16_rolls(
        &s,
        &SideReference::SideOne,
        &move_choice(Choices::SURF, true),
    )
    .unwrap();
    assert_eq!(
        r,
        [60, 62, 62, 63, 63, 65, 65, 66, 66, 68, 68, 69, 69, 71, 71, 72]
    );
    assert_eq!(
        c,
        [186, 189, 190, 193, 195, 198, 199, 202, 204, 207, 208, 211, 213, 216, 217, 220]
    );
}

#[cfg(feature = "gen7")]
#[test]
fn test_smogon_calc_comparison_gen7_scenarios() {
    let excadrill = make_pokemon(
        PokemonName::EXCADRILL,
        50,
        (PokemonType::GROUND, PokemonType::STEEL),
        (185, 187, 80, 63, 85, 118),
        Abilities::MOLDBREAKER,
        Items::NONE,
    );
    let incin = make_pokemon(
        PokemonName::INCINEROAR,
        50,
        (PokemonType::FIRE, PokemonType::DARK),
        (202, 135, 143, 90, 110, 80),
        Abilities::BLAZE,
        Items::NONE,
    );
    let mut fa = neutral_pkmn();
    fa.ability = Abilities::FAIRYAURA;
    let s = make_doubles_state(excadrill, fa, incin, neutral_pkmn());
    let (r, c) = calculate_damage_16_rolls(
        &s,
        &SideReference::SideOne,
        &move_choice(Choices::PLAYROUGH, false),
    )
    .unwrap();
    assert_eq!(
        r,
        [45, 45, 46, 46, 47, 47, 48, 48, 49, 49, 50, 50, 51, 51, 52, 53]
    );
    assert_eq!(
        c,
        [67, 67, 68, 69, 70, 71, 71, 72, 73, 74, 75, 75, 76, 77, 78, 79]
    );
}

#[test]
fn future_strike_damage_rolls_match_singles() {
    for strike in [Choices::FUTURESIGHT, Choices::DOOMDESIRE] {
        let [a0, a1, b0, b1] = [(); 4].map(|_| {
            make_pokemon(
                PokemonName::NONE,
                50,
                (PokemonType::ROCK, PokemonType::TYPELESS),
                (200, 100, 100, 100, 100, 100),
                Abilities::NONE,
                Items::NONE,
            )
        });
        let state = make_doubles_state(a0, a1, b0, b1);
        let mut singles = state.clone();
        singles.side_one.slot_b = None;
        singles.side_two.slot_b = None;
        let [doubles, singles] = [state, singles].map(|state| {
            calculate_damage_rolls(
                state,
                &SideReference::SideOne,
                MOVES[&strike].clone(),
                &MOVES[&Choices::SPLASH],
            )
            .unwrap()
        });
        assert!(doubles[0] > 0);
        for (doubles, singles) in doubles.iter().zip(&singles) {
            assert!(
                (doubles - singles).abs() <= 1,
                "{:?} {} {}",
                strike,
                doubles,
                singles
            );
        }
    }
}
