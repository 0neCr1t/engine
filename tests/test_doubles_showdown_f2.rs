#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Terrain, Weather,
};
use poke_engine::instruction::{
    BoostInstruction, DamageInstruction, DecrementPPInstruction, Instruction, StateInstructions,
};
use poke_engine::state::{
    ActiveSlot, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType,
    Side, SideReference, State,
};

fn slot(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

fn mv(index: PokemonMoveIndex, target: SlotTarget) -> SlotChoice {
    slot(MoveChoice::Move(index), target)
}

fn sw(index: PokemonIndex) -> SlotChoice {
    slot(MoveChoice::Switch(index), SlotTarget::None)
}

fn setup_side(side: &mut Side, speeds: [i16; 2], bench: bool) {
    side.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..ActiveSlot::default()
    });
    for (idx, speed) in [(PokemonIndex::P0, speeds[0]), (PokemonIndex::P1, speeds[1])] {
        let pkmn = &mut side.pokemon[idx];
        pkmn.hp = 200;
        pkmn.maxhp = 200;
        pkmn.attack = 100;
        pkmn.defense = 100;
        pkmn.special_attack = 100;
        pkmn.special_defense = 100;
        pkmn.speed = speed;
        pkmn.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
        pkmn.ability = Abilities::NONE;
        pkmn.item = Items::NONE;
        pkmn.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        pkmn.replace_move(PokemonMoveIndex::M1, Choices::SWORDSDANCE);
        pkmn.replace_move(PokemonMoveIndex::M2, Choices::IRONDEFENSE);
    }
    if bench {
        let reserve = &mut side.pokemon[PokemonIndex::P2];
        reserve.hp = 200;
        reserve.maxhp = 200;
        reserve.speed = 100;
        reserve.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
        reserve.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    }
    for idx in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
        side.pokemon[idx].hp = 0;
    }
    if !bench {
        side.pokemon[PokemonIndex::P2].hp = 0;
    }
}

fn doubles_state(s1_speeds: [i16; 2], s2_speeds: [i16; 2], bench: bool) -> State {
    let mut state = State::default();
    setup_side(&mut state.side_one, s1_speeds, bench);
    setup_side(&mut state.side_two, s2_speeds, bench);
    state
}

fn assert_round_trip(state: &mut State, branches: &[StateInstructions]) {
    let original = format!("{state:?}");
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total - 100.0).abs() < 1e-3, "total percentage = {}", total);
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), original);
    }
}

#[test]
fn test_electric_terrain_expiry_removes_quark_drive_on_slot1() {
    let mut state = doubles_state([100, 136], [160, 80], false);
    state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    state.terrain.turns_remaining = 1;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::QUARKDRIVE;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::QUARKDRIVESPE);

    let s1: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut state, &branches);

    let decrement_ticks = branches[0]
        .instruction_list
        .iter()
        .filter(|ins| matches!(ins, Instruction::DecrementTerrainTurnsRemaining))
        .count();
    assert_eq!(decrement_ticks, 1);
    assert!(branches[0].instruction_list.iter().any(|ins| matches!(
        ins,
        Instruction::RemoveVolatileStatus(r)
            if r.side_ref == poke_engine::state::SideReference::SideOne
                && r.volatile_status == PokemonVolatileStatus::QUARKDRIVESPE
    )));

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.terrain.terrain_type, Terrain::NONE);
    assert_eq!(after.terrain.turns_remaining, 0);
    assert_eq!(after.side_one.active_index, PokemonIndex::P0);
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPE));

    // Next turn: with 1.5x Speed boost gone (136 < 160), foe slot 0 outspeeds slot 1
    after.side_one.pokemon[PokemonIndex::P1].hp = 1;
    after.side_two.pokemon[PokemonIndex::P0].hp = 1;
    let s1_t2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
    ];
    let s2_t2: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(1)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let next_branches = generate_instructions_from_side_actions(&mut after, &s1_t2, &s2_t2, false);
    assert_round_trip(&mut after, &next_branches);
    let mut after_t2 = after.clone();
    after_t2.apply_instructions(&next_branches[0].instruction_list);
    assert_eq!(after_t2.side_one.pokemon[PokemonIndex::P1].hp, 0);
    assert_eq!(after_t2.side_two.pokemon[PokemonIndex::P0].hp, 1);
}

#[test]
fn test_sun_expiry_removes_protosynthesis_and_consumes_booster_energy_on_slot1() {
    let mut state = doubles_state([100, 140], [90, 120], false);
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 1;

    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTOSYNTHESISSPE);

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    state.side_two.pokemon[PokemonIndex::P1].item = Items::BOOSTERENERGY;
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTOSYNTHESISATK);

    let s1: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut state, &branches);

    let decrement_ticks = branches[0]
        .instruction_list
        .iter()
        .filter(|ins| matches!(ins, Instruction::DecrementWeatherTurnsRemaining))
        .count();
    assert_eq!(decrement_ticks, 1);

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.weather.weather_type, Weather::NONE);
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE));
    assert_eq!(after.side_two.pokemon[PokemonIndex::P1].item, Items::NONE);
    assert!(after
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISATK));
}

#[test]
fn test_mid_turn_field_changes_update_paradox_on_slot1() {
    // 1) Overwriting Electric Terrain with Grassy Surge clears slot 1 Quark Drive
    let mut state = doubles_state([100, 136], [90, 80], true);
    state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    state.terrain.turns_remaining = 4;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::QUARKDRIVE;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::QUARKDRIVESPE);
    state.side_two.pokemon[PokemonIndex::P2].ability = Abilities::GRASSYSURGE;

    let s1: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        sw(PokemonIndex::P2),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut state, &branches);

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.terrain.terrain_type, Terrain::GRASSYTERRAIN);
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPE));

    // 2) Ice Spinner clearing Electric Terrain clears slot 1 Quark Drive
    let mut spinner_state = doubles_state([100, 136], [120, 80], false);
    spinner_state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    spinner_state.terrain.turns_remaining = 4;
    spinner_state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::QUARKDRIVE;
    spinner_state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::QUARKDRIVESPE);
    spinner_state.side_two.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::ICESPINNER);

    let s2_spin: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let branches =
        generate_instructions_from_side_actions(&mut spinner_state, &s1, &s2_spin, false);
    assert_round_trip(&mut spinner_state, &branches);
    for branch in &branches {
        let mut after = spinner_state.clone();
        after.apply_instructions(&branch.instruction_list);
        assert_eq!(after.terrain.terrain_type, Terrain::NONE);
        assert!(!after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&PokemonVolatileStatus::QUARKDRIVESPE));
    }

    // 3) Drought switch-in activates Protosynthesis on an already-active slot 1 ally
    let mut sun_state = doubles_state([100, 150], [90, 80], true);
    sun_state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    sun_state.side_one.pokemon[PokemonIndex::P2].ability = Abilities::DROUGHT;
    let s1_sun: SideAction = [
        sw(PokemonIndex::P2),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2_idle: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let branches =
        generate_instructions_from_side_actions(&mut sun_state, &s1_sun, &s2_idle, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut sun_state, &branches);
    let mut after = sun_state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.weather.weather_type, Weather::SUN);
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE));

    // 4) Rain Dance move overwriting Sun clears slot 1 Protosynthesis
    let mut rain_state = doubles_state([100, 150], [120, 80], false);
    rain_state.weather.weather_type = Weather::SUN;
    rain_state.weather.turns_remaining = 4;
    rain_state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    rain_state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTOSYNTHESISSPE);
    rain_state.side_two.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::RAINDANCE);
    let s2_rain: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let branches = generate_instructions_from_side_actions(&mut rain_state, &s1, &s2_rain, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut rain_state, &branches);
    let mut after = rain_state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.weather.weather_type, Weather::RAIN);
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE));

    // 5) Electric Terrain move activates Quark Drive on an already-active slot 1 ally
    let mut et_state = doubles_state([160, 150], [90, 80], false);
    et_state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::ELECTRICTERRAIN);
    et_state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::QUARKDRIVE;
    let s1_et: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let branches = generate_instructions_from_side_actions(&mut et_state, &s1_et, &s2_idle, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut et_state, &branches);
    let mut after = et_state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.terrain.terrain_type, Terrain::ELECTRICTERRAIN);
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPE));
}

#[test]
fn test_vgc_preview_drought_and_protosynthesis_no_duplicate_volatile() {
    let mut state = doubles_state([150, 100], [90, 80], true);
    state.team_preview = true;
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::DROUGHT;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    for idx in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
        state.side_one.pokemon[idx].hp = 200;
        state.side_one.pokemon[idx].maxhp = 200;
        state.side_two.pokemon[idx].hp = 200;
        state.side_two.pokemon[idx].maxhp = 200;
    }
    assert!(state.validate().is_ok());

    let preview = [
        PokemonIndex::P0,
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
    ];
    let s1: SideAction = [
        slot(MoveChoice::TeamPreviewDoubles(preview), SlotTarget::None),
        SlotChoice::NONE,
    ];
    let s2: SideAction = [
        slot(MoveChoice::TeamPreviewDoubles(preview), SlotTarget::None),
        SlotChoice::NONE,
    ];
    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_eq!(branches.len(), 1);
    assert_round_trip(&mut state, &branches);

    let proto_applies = branches[0]
        .instruction_list
        .iter()
        .filter(|ins| {
            matches!(
                ins,
                Instruction::ApplyVolatileStatus(a)
                    if a.volatile_status == PokemonVolatileStatus::PROTOSYNTHESISATK
                        || a.volatile_status == PokemonVolatileStatus::PROTOSYNTHESISDEF
                        || a.volatile_status == PokemonVolatileStatus::PROTOSYNTHESISSPA
                        || a.volatile_status == PokemonVolatileStatus::PROTOSYNTHESISSPD
                        || a.volatile_status == PokemonVolatileStatus::PROTOSYNTHESISSPE
            )
        })
        .count();
    assert_eq!(proto_applies, 1);

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    assert_eq!(after.weather.weather_type, Weather::SUN);
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISATK));
}

#[test]
fn test_bad_dreams_damages_sleeping_foes_in_both_slots() {
    // Darkrai in slot 0 damages sleeping foe in slot 1 (and slot 0)
    let mut state = doubles_state([120, 100], [90, 80], false);
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::BADDREAMS;
    state.side_two.pokemon[PokemonIndex::P0].status = PokemonStatus::SLEEP;
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::SLEEP;
    state.side_two.pokemon[PokemonIndex::P0].sleep_turns = 0;
    state.side_two.pokemon[PokemonIndex::P1].sleep_turns = 0;

    let s1: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);
    // In branches where both stay asleep (rest/sleep_turns == 0), both take 200 / 8 = 25 damage
    assert!(branches.iter().any(|b| {
        let mut after = state.clone();
        after.apply_instructions(&b.instruction_list);
        after.side_two.pokemon[PokemonIndex::P0].hp == 175
            && after.side_two.pokemon[PokemonIndex::P1].hp == 175
    }));

    // Darkrai in slot 1 damages sleeping foe in slot 0 even when foe slot 1 is awake
    let mut state2 = doubles_state([100, 120], [90, 80], false);
    state2.side_one.pokemon[PokemonIndex::P1].ability = Abilities::BADDREAMS;
    state2.side_two.pokemon[PokemonIndex::P0].status = PokemonStatus::SLEEP;
    state2.side_two.pokemon[PokemonIndex::P0].sleep_turns = 0;

    let branches2 = generate_instructions_from_side_actions(&mut state2, &s1, &s2, false);
    assert_round_trip(&mut state2, &branches2);
    assert!(branches2.iter().any(|b| {
        let mut after = state2.clone();
        after.apply_instructions(&b.instruction_list);
        after.side_two.pokemon[PokemonIndex::P0].hp == 175
            && after.side_two.pokemon[PokemonIndex::P1].hp == 200
    }));
}

#[test]
fn test_uturn_faint_from_rough_skin_does_not_force_switch() {
    let mut state = doubles_state([150, 90], [100, 80], true);
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::ROUGHSKIN;

    let s1: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);

    for branch in &branches {
        let mut after = state.clone();
        after.apply_instructions(&branch.instruction_list);
        assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 0);
        assert!(!after.side_one.force_switch);
        assert!(!after.side_one.slot_b.as_ref().unwrap().force_switch);
        // Queued actions continued instead of suspending for pivot
        assert_eq!(after.side_two.attack_boost, 2);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 2);
        assert_eq!(after.side_two.slot_b.as_ref().unwrap().defense_boost, 2);
    }
}

#[test]
fn test_uturn_faint_from_rocky_helmet_or_gen4_rough_skin_does_not_force_switch() {
    // Showdown 7aa073f data/items.ts:5321–5335 introduces Rocky Helmet in gen5.
    // Gen4 contact recoil comes from data/mods/gen4/abilities.ts:383–390.
    // sim/battle-actions.ts:1370 requires U-turn's user to survive before it can switch.
    let mut state = doubles_state([150, 90], [100, 80], true);
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    if cfg!(feature = "gen4") {
        state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::ROUGHSKIN;
    } else {
        state.side_two.pokemon[PokemonIndex::P0].item = Items::ROCKYHELMET;
    }

    let s1: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);

    assert_eq!(1, branches.len());
    let branch = &branches[0];
    assert_eq!(100.0, branch.percentage);
    let effects: Vec<_> = branch
        .instruction_list
        .iter()
        .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
        .cloned()
        .collect();
    let a = SideReference::SideOne;
    let b = SideReference::SideTwo;
    let mut expected = vec![
        Instruction::DecrementPP(DecrementPPInstruction {
            side_ref: a,
            move_index: PokemonMoveIndex::M0,
            amount: 1,
        }),
        Instruction::Damage(DamageInstruction {
            side_ref: b,
            damage_amount: 55,
        }),
        Instruction::Damage(DamageInstruction {
            side_ref: a,
            damage_amount: 1,
        }),
    ];
    for (side_ref, move_index, stat) in [
        (b, PokemonMoveIndex::M1, PokemonBoostableStat::Attack),
        (a, PokemonMoveIndex::M2, PokemonBoostableStat::Defense),
        (b, PokemonMoveIndex::M2, PokemonBoostableStat::Defense),
    ] {
        expected.extend([
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref,
                move_index,
                amount: 1,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref,
                stat,
                amount: 2,
            }),
        ]);
    }
    assert_eq!(expected, effects);

    state.apply_instructions(&branch.instruction_list);
    assert_eq!(state.side_one.pokemon[PokemonIndex::P0].hp, 0);
    assert_eq!(state.side_two.pokemon[PokemonIndex::P0].hp, 145);
    assert!(!state.side_one.force_switch);
    assert!(!state.side_one.slot_b.as_ref().unwrap().force_switch);
    assert_eq!(state.side_two.attack_boost, 2);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().defense_boost, 2);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().defense_boost, 2);
}

#[test]
fn test_voltswitch_faint_from_life_orb_does_not_force_switch() {
    let mut state = doubles_state([150, 90], [100, 80], true);
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].item = Items::LIFEORB;
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::VOLTSWITCH);

    let s1: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);

    for branch in &branches {
        let mut after = state.clone();
        after.apply_instructions(&branch.instruction_list);
        assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 0);
        assert!(!after.side_one.force_switch);
        assert_eq!(after.side_two.attack_boost, 2);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 2);
    }
}

#[test]
fn test_uturn_surviving_rough_skin_still_forces_pivot() {
    let mut state = doubles_state([150, 90], [100, 80], true);
    state.side_one.pokemon[PokemonIndex::P0].hp = 100;
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::ROUGHSKIN;

    let s1: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];
    let s2: SideAction = [
        mv(PokemonMoveIndex::M1, SlotTarget::None),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);

    for branch in &branches {
        let mut after = state.clone();
        after.apply_instructions(&branch.instruction_list);
        assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 75);
        assert!(after.side_one.force_switch);
        // Turn suspended before slower actors acted
        assert_eq!(after.side_two.attack_boost, 0);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 0);
    }
}

#[test]
fn test_uturn_faint_from_rough_skin_singles_unchanged() {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].maxhp = 200;
    state.side_one.pokemon[PokemonIndex::P0].speed = 150;
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    state.side_one.pokemon[PokemonIndex::P1].hp = 200;
    state.side_one.pokemon[PokemonIndex::P1].maxhp = 200;
    state.side_two.pokemon[PokemonIndex::P0].hp = 200;
    state.side_two.pokemon[PokemonIndex::P0].maxhp = 200;
    state.side_two.pokemon[PokemonIndex::P0].speed = 100;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::ROUGHSKIN;
    state.side_two.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);

    let branches = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    assert!(!branches.is_empty());
    assert!(branches.iter().all(|b| b
        .instruction_list
        .contains(&Instruction::ToggleSideOneForceSwitch)));
}

fn grassy_glide_moves_first(configure_attacker: impl FnOnce(&mut State), slot_idx: usize) -> bool {
    let mut state = doubles_state([80, 80], [120, 70], false);
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 5;

    let atk_idx = if slot_idx == 0 {
        PokemonIndex::P0
    } else {
        PokemonIndex::P1
    };
    // Both attacker and faster foe are at 1 HP so whoever moves first gets the KO
    state.side_one.pokemon[atk_idx].hp = 1;
    state.side_one.pokemon[atk_idx].replace_move(PokemonMoveIndex::M0, Choices::GRASSYGLIDE);
    state.side_two.pokemon[PokemonIndex::P0].hp = 1;
    state.side_two.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    configure_attacker(&mut state);

    let s1: SideAction = if slot_idx == 0 {
        [
            mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
            mv(PokemonMoveIndex::M2, SlotTarget::None),
        ]
    } else {
        [
            mv(PokemonMoveIndex::M1, SlotTarget::None),
            mv(PokemonMoveIndex::M0, SlotTarget::Foe(0)),
        ]
    };
    let s2: SideAction = [
        mv(PokemonMoveIndex::M0, SlotTarget::Foe(slot_idx)),
        mv(PokemonMoveIndex::M2, SlotTarget::None),
    ];

    let branches = generate_instructions_from_side_actions(&mut state, &s1, &s2, false);
    assert_round_trip(&mut state, &branches);

    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    after.side_two.pokemon[PokemonIndex::P0].hp == 0 && after.side_one.pokemon[atk_idx].hp > 0
}

#[test]
fn test_grassy_glide_requires_grounded_in_doubles() {
    // Grounded user gets +1 priority and moves before faster Tackle
    assert!(grassy_glide_moves_first(|_| {}, 0));
    assert!(grassy_glide_moves_first(|_| {}, 1));

    // Air Balloon: ungrounded -> no priority -> slower than Tackle
    assert!(!grassy_glide_moves_first(
        |s| s.side_one.pokemon[PokemonIndex::P0].item = Items::AIRBALLOON,
        0,
    ));
    assert!(!grassy_glide_moves_first(
        |s| s.side_one.pokemon[PokemonIndex::P1].item = Items::AIRBALLOON,
        1,
    ));

    // Levitate: ungrounded -> no priority
    assert!(!grassy_glide_moves_first(
        |s| s.side_one.pokemon[PokemonIndex::P0].ability = Abilities::LEVITATE,
        0,
    ));

    // Flying type: ungrounded -> no priority
    assert!(!grassy_glide_moves_first(
        |s| s.side_one.pokemon[PokemonIndex::P0].types = (PokemonType::GRASS, PokemonType::FLYING),
        0,
    ));

    // Magnet Rise / Telekinesis: ungrounded -> no priority
    assert!(!grassy_glide_moves_first(
        |s| {
            s.side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::MAGNETRISE);
        },
        0,
    ));
    assert!(!grassy_glide_moves_first(
        |s| {
            s.side_one
                .slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::TELEKINESIS);
        },
        1,
    ));

    // Iron Ball / Ingrain / Smack Down / Roost ground the user -> regains +1 priority
    assert!(grassy_glide_moves_first(
        |s| {
            s.side_one.pokemon[PokemonIndex::P0].types = (PokemonType::GRASS, PokemonType::FLYING);
            s.side_one.pokemon[PokemonIndex::P0].item = Items::IRONBALL;
        },
        0,
    ));
    assert!(grassy_glide_moves_first(
        |s| {
            s.side_one.pokemon[PokemonIndex::P0].ability = Abilities::LEVITATE;
            s.side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::INGRAIN);
        },
        0,
    ));
    assert!(grassy_glide_moves_first(
        |s| {
            s.side_one.pokemon[PokemonIndex::P0].types = (PokemonType::GRASS, PokemonType::FLYING);
            s.side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::ROOST);
        },
        0,
    ));
}

#[test]
fn test_grassy_glide_air_balloon_singles_unchanged() {
    let mut state = State::default();
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 5;
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].maxhp = 200;
    state.side_one.pokemon[PokemonIndex::P0].speed = 80;
    state.side_one.pokemon[PokemonIndex::P0].item = Items::AIRBALLOON;
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::GRASSYGLIDE);

    state.side_two.pokemon[PokemonIndex::P0].hp = 1;
    state.side_two.pokemon[PokemonIndex::P0].maxhp = 200;
    state.side_two.pokemon[PokemonIndex::P0].speed = 120;
    state.side_two.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

    let branches = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    let mut after = state.clone();
    after.apply_instructions(&branches[0].instruction_list);
    // Legacy singles behavior preserved: Grassy Glide still gets +1 priority despite Air Balloon
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 0);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 1);
}
