#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MOVES};
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
use poke_engine::decision::generate_instructions_from_side_actions;
use poke_engine::engine::abilities::{ability_on_switch_in, Abilities};
use poke_engine::engine::items::*;
use poke_engine::engine::state::PokemonVolatileStatus;
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
use poke_engine::engine::state::{MoveChoice, SlotChoice, SlotTarget};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, BattlePosition, LastUsedMove, PokemonIndex, PokemonMoveIndex,
    PokemonStatus, PokemonType, SideReference, State,
};

use PokemonIndex::{P0, P1, P2};
use SideReference::{SideOne as A, SideTwo as B};

const A0: BattlePosition = BattlePosition { side: A, slot: 0 };
const A1: BattlePosition = BattlePosition { side: A, slot: 1 };
const B0: BattlePosition = BattlePosition { side: B, slot: 0 };
const B1: BattlePosition = BattlePosition { side: B, slot: 1 };

fn battle() -> State {
    let mut state = State::default();
    for (side, speeds) in [
        (&mut state.side_one, [160, 140]),
        (&mut state.side_two, [120, 100]),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            let pokemon = &mut side.pokemon[index];
            pokemon.hp = 0;
        }
        for (index, speed) in [(P0, speeds[0]), (P1, speeds[1]), (P2, 80)] {
            let pokemon = &mut side.pokemon[index];
            pokemon.hp = 200;
            pokemon.maxhp = 200;
            pokemon.speed = speed;
            pokemon.ability = Abilities::NONE;
            pokemon.base_ability = Abilities::NONE;
            pokemon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            pokemon.base_types = pokemon.types;
        }
    }
    state
}

fn replay(state: &mut State, before: &str, ins: &StateInstructions) {
    let after = format!("{state:?}");
    state.reverse_instructions(&ins.instruction_list);
    assert_eq!(format!("{state:?}"), before);
    state.apply_instructions(&ins.instruction_list);
    assert_eq!(format!("{state:?}"), after);
}

fn place_move(state: &mut State, action: Choices, pos: BattlePosition) {
    let side = state.get_side(&pos.side);
    let index = side.active_index_of(pos.slot).unwrap();
    let pokemon = &mut side.pokemon[index];
    pokemon.replace_move(PokemonMoveIndex::M0, action);
    pokemon.moves[&PokemonMoveIndex::M0].pp = 10;
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
fn simulate(state: &mut State, target: SlotTarget) -> Vec<StateInstructions> {
    let action = [
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target,
        },
        SlotChoice::NONE,
    ];
    state.validate().unwrap();
    let before = format!("{state:?}");
    let branches =
        generate_instructions_from_side_actions(state, &action, &[SlotChoice::NONE; 2], false);
    assert_eq!(format!("{state:?}"), before);
    assert!((branches.iter().map(|ins| ins.percentage).sum::<f32>() - 100.0).abs() < 0.001);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        replay(state, &before, branch);
        state.reverse_instructions(&branch.instruction_list);
    }
    branches
}

#[cfg(not(feature = "gen4"))]
#[test]
fn eject_button_precedes_red_card_and_preserves_a_champions_pivot() {
    let mut state = battle();
    state.side_one.slot_b.as_mut().unwrap().force_switch = true;
    state.side_two.pokemon[P0].item = Items::REDCARD;
    state.side_two.pokemon[P1].item = Items::EJECTBUTTON;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let branches = after_hit_switch_items(&mut state, A1, &[B0, B1], &[], true);
    assert_eq!(format!("{state:?}"), before);
    assert_eq!(branches.len(), 1);
    let branch = &branches[0];
    assert_eq!(branch.instructions.percentage, 100.0);
    assert_eq!(branch.drag, Some(A1));
    let item_order: Vec<_> = branch
        .instructions
        .instruction_list
        .iter()
        .filter_map(|ins| match ins {
            Instruction::ChangeItem(item) => Some(item.current_item),
            _ => None,
        })
        .collect();
    assert_eq!(item_order, [Items::EJECTBUTTON, Items::REDCARD]);
    state.apply_instructions(&branch.instructions.instruction_list);
    assert!(state.side_two.slot_b.as_ref().unwrap().force_switch);
    assert!(!state.side_two.force_switch);
    assert_eq!(
        state.side_one.slot_b.as_ref().unwrap().force_switch,
        cfg!(feature = "champions")
    );
    replay(&mut state, &before, &branch.instructions);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn two_eject_buttons_use_event_speed_and_branch_on_ties() {
    let mut state = battle();
    state.side_two.pokemon[P0].item = Items::EJECTBUTTON;
    state.side_two.pokemon[P1].item = Items::EJECTBUTTON;
    for (first_speed, trick_room, expected) in [
        (120, false, [1.0, 0.0]),
        (100, false, [0.5, 0.5]),
        (120, true, [0.0, 1.0]),
    ] {
        state.side_two.pokemon[P0].speed = first_speed;
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = if trick_room { 3 } else { 0 };
        state.validate().unwrap();
        let before = format!("{state:?}");
        let mut mass = [0.0; 2];
        for outcome in after_hit_switch_items(&mut state, A0, &[B1, B0], &[], false) {
            let ins = outcome.instructions;
            state.apply_instructions(&ins.instruction_list);
            let winner = usize::from(!state.side_two.force_switch);
            assert_ne!(
                state.side_two.force_switch,
                state.side_two.slot_b.as_ref().unwrap().force_switch
            );
            assert_eq!(
                state.active_at(&[B0, B1][winner]).unwrap().item,
                Items::NONE
            );
            assert_eq!(
                state.active_at(&[B0, B1][1 - winner]).unwrap().item,
                Items::EJECTBUTTON
            );
            mass[winner] += ins.percentage / 100.0;
            replay(&mut state, &before, &ins);
            state.reverse_instructions(&ins.instruction_list);
        }
        assert_eq!(mass, expected);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn red_card_consumes_against_suction_cups_but_not_without_a_bench() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::SUCTIONCUPS;
    state.side_two.pokemon[P1].item = Items::REDCARD;
    for reserve_hp in [200, 0] {
        state.side_one.pokemon[P2].hp = reserve_hp;
        state.validate().unwrap();
        let before = format!("{state:?}");
        let branch = after_hit_switch_items(&mut state, A0, &[B1], &[], false).remove(0);
        assert_eq!(branch.drag, None);
        state.apply_instructions(&branch.instructions.instruction_list);
        assert_eq!(
            state.active_at(&B1).unwrap().item,
            if reserve_hp == 0 {
                Items::REDCARD
            } else {
                Items::NONE
            }
        );
        replay(&mut state, &before, &branch.instructions);
        state.reverse_instructions(&branch.instructions.instruction_list);
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
#[test]
fn eject_pack_observes_both_intimidate_drops_and_respects_parting_shot() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[P0].item = Items::EJECTPACK;
    state.side_two.pokemon[P1].item = Items::EJECTPACK;
    state.side_two.pokemon[P1].speed = 130;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &A, &mut ins);
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    let blocked = after_boost_switch_items(
        &mut state,
        &ins.instruction_list,
        Some(Choices::PARTINGSHOT),
        None,
    );
    assert!(blocked[0].instruction_list.is_empty());
    let effects = after_boost_switch_items(&mut state, &ins.instruction_list, None, None).remove(0);
    state.apply_instructions(&effects.instruction_list);
    ins.instruction_list.extend(effects.instruction_list);
    assert!(state.side_two.slot_b.as_ref().unwrap().force_switch);
    assert_eq!(state.active_at(&B1).unwrap().item, Items::NONE);
    assert!(!state.side_two.force_switch);
    replay(&mut state, &before, &ins);
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
#[test]
fn eject_pack_ignores_drops_before_the_holder_acquired_it() {
    use poke_engine::instruction::ChangeItemInstruction;

    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &A, &mut ins);
    let transfer = Instruction::ChangeItem(ChangeItemInstruction {
        side_ref: B,
        current_item: Items::NONE,
        new_item: Items::EJECTPACK,
    });
    state.apply_one_instruction(&transfer);
    ins.instruction_list.push(transfer);
    let effects = after_boost_switch_items(&mut state, &ins.instruction_list, None, None);
    assert!(effects[0].instruction_list.is_empty());
    replay(&mut state, &before, &ins);
}

#[test]
fn white_herb_restores_its_slot_and_intimidate_uses_one_orb() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[P0].item = Items::WHITEHERB;
    state.side_two.pokemon[P1].item = Items::ADRENALINEORB;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &A, &mut ins);
    item_on_switch_in(&mut state, &A, &mut ins);
    assert_eq!(state.side_two.attack_boost, 0);
    assert_eq!(state.active_at(&B0).unwrap().item, Items::NONE);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    let orb_uses = ins.instruction_list.iter().filter(|ins| {
        matches!(ins, Instruction::ChangeItem(item) if item.current_item == Items::ADRENALINEORB)
    }).count();
    assert_eq!(
        orb_uses,
        usize::from(!cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6"
        )))
    );
    assert_eq!(
        state.active_at(&B1).unwrap().item == Items::NONE,
        orb_uses == 1
    );
    replay(&mut state, &before, &ins);
}

#[cfg(not(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8"
)))]
#[test]
fn clear_amulet_blocks_intimidate_for_its_slot_only() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[P1].item = Items::CLEARAMULET;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &A, &mut ins);
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, 0);
    assert_eq!(state.active_at(&B1).unwrap().item, Items::CLEARAMULET);
    replay(&mut state, &before, &ins);
}

#[test]
fn mental_herb_clears_supported_volatiles_and_durations() {
    let mut state = battle();
    place_move(&mut state, Choices::TACKLE, A1);
    state.side_one.pokemon[P1].item = Items::MENTALHERB;
    let slot = state.side_one.slot_b.as_mut().unwrap();
    slot.volatile_statuses.insert(PokemonVolatileStatus::TAUNT);
    slot.volatile_statuses.insert(PokemonVolatileStatus::ENCORE);
    slot.volatile_statuses
        .insert(PokemonVolatileStatus::ATTRACT);
    slot.volatile_status_durations.taunt = 1;
    slot.volatile_status_durations.encore = 1;
    slot.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    update_doubles_item(&mut state, &A1, &mut ins);
    let slot = state.side_one.slot_b.as_ref().unwrap();
    assert!(!slot
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ATTRACT));
    assert_eq!(
        slot.volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT),
        cfg!(feature = "gen4")
    );
    assert_eq!(
        slot.volatile_status_durations.taunt,
        i8::from(cfg!(feature = "gen4"))
    );
    assert_eq!(
        slot.volatile_status_durations.encore,
        i8::from(cfg!(feature = "gen4"))
    );
    assert_eq!(state.active_at(&A1).unwrap().item, Items::NONE);
    replay(&mut state, &before, &ins);
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn spread_weakness_policy_applies_to_the_ally_and_both_foes() {
    let mut state = battle();
    place_move(&mut state, Choices::SURF, A0);
    for pos in [A1, B0, B1] {
        let side = state.get_side(&pos.side);
        let index = side.active_index_of(pos.slot).unwrap();
        let target = &mut side.pokemon[index];
        target.item = Items::WEAKNESSPOLICY;
        target.types.0 = PokemonType::FIRE;
        target.base_types = target.types;
    }
    let branches = simulate(&mut state, SlotTarget::None);
    assert_eq!(branches.len(), 1);
    state.apply_instructions(&branches[0].instruction_list);
    for pos in [A1, B0, B1] {
        assert_eq!(state.active_at(&pos).unwrap().item, Items::NONE);
        let side = state.get_side_immutable(&pos.side);
        let boosts = if pos.slot == 0 {
            [side.attack_boost, side.special_attack_boost]
        } else {
            let slot = side.slot_b.as_ref().unwrap();
            [slot.attack_boost, slot.special_attack_boost]
        };
        assert_eq!(boosts, [2, 2]);
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn white_herb_checks_the_second_foe_after_a_spread_move() {
    let mut state = battle();
    place_move(&mut state, Choices::ICYWIND, A0);
    state.side_two.pokemon[P1].item = Items::WHITEHERB;
    let branches = simulate(&mut state, SlotTarget::None);
    let mut saw_hit = false;
    let mut saw_miss = false;
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        let target = state.active_at(&B1).unwrap();
        let hit = target.hp < 200;
        assert_eq!(
            target.item,
            if hit { Items::NONE } else { Items::WHITEHERB }
        );
        assert_eq!(state.side_two.slot_b.as_ref().unwrap().speed_boost, 0);
        saw_hit |= hit;
        saw_miss |= !hit;
        state.reverse_instructions(&branch.instruction_list);
    }
    assert!(saw_hit && saw_miss);
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
#[test]
fn room_service_on_active_trick_room_affects_both_sides() {
    let mut state = battle();
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 4;
    state.side_one.pokemon[P1].item = Items::ROOMSERVICE;
    state.side_two.pokemon[P0].item = Items::ROOMSERVICE;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    for pos in state.live_active_positions() {
        activate_room_service(&mut state, &pos, &mut ins);
    }
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().speed_boost, -1);
    assert_eq!(state.side_two.speed_boost, -1);
    assert_eq!(state.side_one.speed_boost, 0);
    assert_eq!(state.active_at(&A1).unwrap().item, Items::NONE);
    assert_eq!(state.active_at(&B0).unwrap().item, Items::NONE);
    replay(&mut state, &before, &ins);
}

#[cfg(any(feature = "gen9", feature = "champions"))]
mod foe_boosts {
    use super::*;
    use poke_engine::state::PokemonBoostableStat::{self, Attack, Defense, SpecialAttack, Speed};

    const IDLE: [SlotChoice; 2] = [SlotChoice::NONE; 2];

    fn check_turn(
        state: &mut State,
        actions: [SlotChoice; 2],
        expected_boosts: &[(BattlePosition, PokemonBoostableStat, i8)],
        expected_consumption: &[BattlePosition],
    ) {
        state.validate().unwrap();
        let before = format!("{state:?}");
        let branches = generate_instructions_from_side_actions(state, &actions, &IDLE, false);
        assert_eq!(format!("{state:?}"), before);
        assert!(!branches.is_empty());
        for branch in branches {
            let mut slots = [0; 2];
            let mut boosts = Vec::new();
            let mut consumed = Vec::new();
            let position = |side, slots: [usize; 2]| BattlePosition {
                side,
                slot: slots[usize::from(side == B)],
            };
            for instruction in &branch.instruction_list {
                match instruction {
                    Instruction::SwapSlots(side) => slots[usize::from(*side == B)] ^= 1,
                    Instruction::Boost(boost) => {
                        boosts.push((position(boost.side_ref, slots), boost.stat, boost.amount));
                    }
                    Instruction::ChangeItem(item) if item.current_item == Items::MIRRORHERB => {
                        assert_eq!(item.new_item, Items::NONE);
                        consumed.push(position(item.side_ref, slots));
                    }
                    _ => {}
                }
            }
            assert_eq!(slots, [0, 0]);
            assert_eq!(boosts, expected_boosts);
            assert_eq!(consumed, expected_consumption);
            state.apply_instructions(&branch.instruction_list);
            replay(state, &before, &branch);
            state.reverse_instructions(&branch.instruction_list);
        }
    }

    fn set_copiers(state: &mut State) {
        state.side_two.pokemon[P0].ability = Abilities::OPPORTUNIST;
        state.side_two.pokemon[P1].item = Items::MIRRORHERB;
    }

    fn use_move(target: SlotTarget) -> SlotChoice {
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target,
        }
    }

    #[test]
    fn swords_dance_copies_foe_boosts_without_a_chain() {
        let mut state = battle();
        set_copiers(&mut state);
        state.side_one.pokemon[P1].ability = Abilities::OPPORTUNIST;
        state.side_one.pokemon[P1].item = Items::MIRRORHERB;
        place_move(&mut state, Choices::SWORDSDANCE, A0);

        check_turn(
            &mut state,
            [use_move(SlotTarget::None), SlotChoice::NONE],
            &[(A0, Attack, 2), (B0, Attack, 2), (B1, Attack, 2)],
            &[B1],
        );
    }

    #[test]
    fn coaching_and_ally_hit_reactions_copy_to_the_opposing_side() {
        let mut state = battle();
        set_copiers(&mut state);
        place_move(&mut state, Choices::COACHING, A0);
        check_turn(
            &mut state,
            [use_move(SlotTarget::Own(1)), SlotChoice::NONE],
            &[
                (A1, Attack, 1),
                (A1, Defense, 1),
                (B0, Attack, 1),
                (B0, Defense, 1),
                (B1, Attack, 1),
                (B1, Defense, 1),
            ],
            &[B1],
        );

        state.side_one.pokemon[P1].ability = Abilities::STAMINA;
        state.side_one.pokemon[P1].item = Items::WEAKNESSPOLICY;
        place_move(&mut state, Choices::BRICKBREAK, A0);
        check_turn(
            &mut state,
            [use_move(SlotTarget::Own(1)), SlotChoice::NONE],
            &[
                (A1, Defense, 1),
                (A1, Attack, 2),
                (A1, SpecialAttack, 2),
                (B0, Attack, 2),
                (B0, Defense, 1),
                (B0, SpecialAttack, 2),
                (B1, Attack, 2),
                (B1, Defense, 1),
                (B1, SpecialAttack, 2),
            ],
            &[B1],
        );
    }

    #[test]
    fn moxie_and_sticky_web_defiant_copy_actual_boosts() {
        let mut state = battle();
        set_copiers(&mut state);
        place_move(&mut state, Choices::TACKLE, A0);
        state.side_one.pokemon[P0].ability = Abilities::MOXIE;
        state.side_two.pokemon[P1].hp = 1;
        state.side_two.pokemon[P0].item = Items::MIRRORHERB;
        state.side_two.pokemon[P1].item = Items::NONE;
        check_turn(
            &mut state,
            [use_move(SlotTarget::Foe(1)), SlotChoice::NONE],
            &[(A0, Attack, 1), (B0, Attack, 1), (B0, Attack, 1)],
            &[B0],
        );

        let mut state = battle();
        set_copiers(&mut state);
        state.side_one.side_conditions.sticky_web = 1;
        state.side_one.pokemon[P2].ability = Abilities::DEFIANT;
        check_turn(
            &mut state,
            [
                SlotChoice::NONE,
                SlotChoice {
                    choice: MoveChoice::Switch(P2),
                    target: SlotTarget::None,
                },
            ],
            &[
                (A1, Speed, -1),
                (A1, Attack, 2),
                (B0, Attack, 2),
                (B1, Attack, 2),
            ],
            &[B1],
        );
    }

    #[test]
    fn residual_speed_boosts_are_accumulated_before_copying() {
        let mut state = battle();
        set_copiers(&mut state);
        state.side_one.pokemon[P0].ability = Abilities::SPEEDBOOST;
        state.side_one.pokemon[P1].ability = Abilities::SPEEDBOOST;
        check_turn(
            &mut state,
            IDLE,
            &[
                (A0, Speed, 1),
                (A1, Speed, 1),
                (B0, Speed, 2),
                (B1, Speed, 2),
            ],
            &[B1],
        );

        state.side_one.speed_boost = 6;
        check_turn(
            &mut state,
            IDLE,
            &[(A1, Speed, 1), (B0, Speed, 1), (B1, Speed, 1)],
            &[B1],
        );
    }

    #[test]
    fn foe_boost_copiers_respect_suppression_and_ignore_stat_resets() {
        let mut state = battle();
        set_copiers(&mut state);
        state.side_one.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
        state
            .side_two
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::EMBARGO);
        place_move(&mut state, Choices::SWORDSDANCE, A0);
        check_turn(
            &mut state,
            [use_move(SlotTarget::None), SlotChoice::NONE],
            &[(A0, Attack, 2)],
            &[],
        );

        state.side_one.pokemon[P1].ability = Abilities::NONE;
        state
            .side_two
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .remove(&PokemonVolatileStatus::EMBARGO);
        state.side_one.attack_boost = -2;
        place_move(&mut state, Choices::HAZE, A0);
        check_turn(
            &mut state,
            [use_move(SlotTarget::None), SlotChoice::NONE],
            &[(A0, Attack, 2)],
            &[],
        );
    }
}

#[cfg(not(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8"
)))]
#[test]
fn booster_energy_waits_for_weather_and_activates_quark_drive_without_terrain() {
    use poke_engine::engine::state::Weather;

    let mut state = battle();
    state.side_one.pokemon[P1].ability = Abilities::PROTOSYNTHESIS;
    state.side_two.pokemon[P1].ability = Abilities::QUARKDRIVE;
    state.side_two.pokemon[P1].speed = 500;
    state.side_one.pokemon[P1].item = Items::BOOSTERENERGY;
    state.side_two.pokemon[P1].item = Items::BOOSTERENERGY;
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let mut ins = StateInstructions::default();
    assert!(!activate_booster_energy(&mut state, &A1, &mut ins));
    assert_eq!(state.active_at(&A1).unwrap().item, Items::BOOSTERENERGY);
    assert!(activate_booster_energy(&mut state, &B1, &mut ins));
    assert_eq!(state.active_at(&B1).unwrap().item, Items::NONE);
    assert!(state
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPE));
    replay(&mut state, &before, &ins);
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn goggles_protect_the_holder_and_cloak_filters_only_target_secondaries() {
    use poke_engine::choices::{Effect, MoveTarget, Secondary};

    let mut state = battle();
    state.side_two.pokemon[P1].item = Items::SAFETYGOGGLES;
    state.side_two.pokemon[P0].item = Items::COVERTCLOAK;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let spore = &MOVES[&Choices::SPORE];
    assert!(safety_goggles_applies(&state, &B1));
    assert!(item_blocks_move(&state, &A0, &B1, spore));
    assert!(!item_blocks_move(&state, &B1, &B1, spore));
    assert!(!item_blocks_move(&state, &A0, &B0, spore));
    let mut secondary = Secondary {
        chance: 100.0,
        effect: Effect::RemoveItem,
        target: MoveTarget::Opponent,
    };
    assert_eq!(
        covert_cloak_filters(&state, &B0, &secondary),
        !cfg!(any(feature = "gen6", feature = "gen7", feature = "gen8"))
    );
    secondary.target = MoveTarget::User;
    assert!(!covert_cloak_filters(&state, &B0, &secondary));
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::EMBARGO);
    assert!(!safety_goggles_applies(&state, &B1));
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .remove(&PokemonVolatileStatus::EMBARGO);
    replay(&mut state, &before, &StateInstructions::default());
}

#[cfg(not(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8"
)))]
#[test]
fn ability_shield_bypasses_gas_and_blocks_skill_swap_gastro_acid_and_trace() {
    use poke_engine::engine::abilities::{ability_on_switch_in_at_branches, effective_ability_at};

    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::NEUTRALIZINGGAS;
    state.side_one.pokemon[P1].ability = Abilities::LEVITATE;
    state.side_two.pokemon[P1].ability = Abilities::TRACE;
    state.side_two.pokemon[P1].item = Items::ABILITYSHIELD;
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SLOWSTART);
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_status_durations
        .slowstart = 5;
    state.validate().unwrap();
    let before = format!("{state:?}");
    assert_eq!(effective_ability_at(&state, &B1), Abilities::TRACE);
    let mut ins = StateInstructions::default();
    ability_on_switch_in(&mut state, &A, &mut ins);
    assert!(state
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART));
    let trace_outcomes =
        ability_on_switch_in_at_branches(&mut state, &B1, &StateInstructions::default());
    assert_eq!(trace_outcomes.len(), 1);
    assert!(trace_outcomes[0].instruction_list.is_empty());
    let mut unshielded = state.clone();
    unshielded.side_one.pokemon[P0].hp = 0;
    unshielded.side_two.pokemon[P1].item = Items::NONE;
    let trace_outcomes =
        ability_on_switch_in_at_branches(&mut unshielded, &B1, &StateInstructions::default());
    assert_eq!(trace_outcomes.len(), 1);
    unshielded.apply_instructions(&trace_outcomes[0].instruction_list);
    assert_eq!(
        unshielded.active_at(&B1).unwrap().ability,
        Abilities::LEVITATE
    );
    assert!(item_blocks_move(
        &state,
        &A1,
        &B1,
        &MOVES[&Choices::SKILLSWAP]
    ));
    assert!(item_blocks_move(
        &state,
        &B1,
        &B0,
        &MOVES[&Choices::SKILLSWAP]
    ));
    assert!(item_blocks_move(
        &state,
        &A1,
        &B1,
        &MOVES[&Choices::GASTROACID]
    ));
    replay(&mut state, &before, &ins);
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn pads_and_glove_prevent_contact_recoil_for_eligible_attacks() {
    for (item, action) in [
        (Items::PROTECTIVEPADS, Choices::TACKLE),
        (Items::PUNCHINGGLOVE, Choices::MACHPUNCH),
    ] {
        if item == Items::PUNCHINGGLOVE && cfg!(any(feature = "gen7", feature = "gen8")) {
            continue;
        }
        let mut state = battle();
        state.side_one.pokemon[P0].item = item;
        state.side_two.pokemon[P1].item = Items::ROCKYHELMET;
        place_move(&mut state, action, A0);
        let branches = simulate(&mut state, SlotTarget::Foe(1));
        assert_eq!(branches.len(), 1);
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.active_at(&A0).unwrap().hp, 200);
        assert!(state.active_at(&B1).unwrap().hp < 200);
    }
}

#[test]
fn partner_unnerve_blocks_both_berries_and_symbiosis_transfers_after_lum() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::LUMBERRY;
    state.side_one.pokemon[P0].status = PokemonStatus::BURN;
    state.side_one.pokemon[P0].hp = 100;
    state.side_one.pokemon[P1].item = Items::SITRUSBERRY;
    state.side_one.pokemon[P1].ability = Abilities::SYMBIOSIS;
    state.side_one.pokemon[P1].hp = 100;
    state.side_two.pokemon[P1].ability = Abilities::UNNERVE;
    state.validate().unwrap();
    let mut ins = StateInstructions::default();
    for pos in [A0, A1] {
        update_doubles_item(&mut state, &pos, &mut ins);
    }
    assert!(ins.instruction_list.is_empty());
    state.side_two.pokemon[P1].hp = 0;
    let before = format!("{state:?}");
    update_doubles_item(&mut state, &A0, &mut ins);
    assert_eq!(state.active_at(&A0).unwrap().item, Items::SITRUSBERRY);
    assert_eq!(state.active_at(&A0).unwrap().hp, 100);
    update_doubles_item(&mut state, &A0, &mut ins);
    let pokemon = state.active_at(&A0).unwrap();
    assert_eq!(pokemon.status, PokemonStatus::NONE);
    assert_eq!(pokemon.hp, 150);
    assert_eq!(pokemon.item, Items::NONE);
    assert_eq!(state.active_at(&A1).unwrap().item, Items::NONE);
    replay(&mut state, &before, &ins);
}

#[test]
fn quick_claw_and_custap_respect_fractional_priority_and_gen4_queue_rules() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::QUICKCLAW;
    state.side_one.pokemon[P1].item = Items::CUSTAPBERRY;
    state.side_one.pokemon[P1].ability = Abilities::GLUTTONY;
    state.side_one.pokemon[P1].hp = 100;
    state.validate().unwrap();
    let restored = State::try_deserialize(&state.serialize()).unwrap();
    assert_eq!(restored.active_at(&A0).unwrap().item, Items::QUICKCLAW);
    assert_eq!(restored.active_at(&A1).unwrap().item, Items::CUSTAPBERRY);
    let before = format!("{state:?}");
    let tackle = &MOVES[&Choices::TACKLE];
    let quick_attack = &MOVES[&Choices::QUICKATTACK];
    assert_eq!(quick_claw_probability(&state, &A0, tackle, true), 0.2);
    assert_eq!(
        quick_claw_probability(&state, &A0, tackle, false),
        if cfg!(feature = "gen4") { 0.0 } else { 0.2 }
    );
    assert_eq!(quick_claw_probability(&state, &A0, quick_attack, true), 0.2);
    assert!(custap_can_activate(&state, &A1, tackle, true));
    assert!(custap_can_activate(&state, &A1, quick_attack, true));
    let mut ins = StateInstructions::default();
    assert!(consume_custap(&mut state, &A1, &mut ins));
    assert_eq!(state.active_at(&A1).unwrap().item, Items::NONE);
    assert_eq!(state.active_at(&A0).unwrap().item, Items::QUICKCLAW);
    replay(&mut state, &before, &ins);
}
