#![cfg(feature = "doubles")]

use poke_engine::choices::{Choice, Choices, MOVES};
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::damage_calc::{calculate_damage, DamageRolls};
use poke_engine::engine::generate_instructions::calculate_damage_rolls;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Weather,
};
#[cfg(feature = "champions")]
use poke_engine::instruction::HealInstruction;
use poke_engine::instruction::{
    BoostInstruction, ChangeSideConditionInstruction, ChangeStatusInstruction, DamageInstruction,
    DecrementPPInstruction, DecrementRestTurnsInstruction, Instruction, StateInstructions,
};
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex,
    PokemonSideCondition, PokemonStatus, PokemonType, SideReference, State,
};

use PokemonIndex::{P0, P1, P2};
use PokemonMoveIndex::{M0, M1};
use SideReference::{SideOne as A, SideTwo as B};

const PASS: SlotChoice = SlotChoice::NONE;
const SPREAD: SlotChoice = action(SlotTarget::None);

const fn action(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(M0),
        target,
    }
}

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
            side.pokemon[index].hp = 0;
        }
        for (index, speed) in [(P0, speeds[0]), (P1, speeds[1])] {
            let mon = &mut side.pokemon[index];
            mon.level = 50;
            mon.maxhp = 300;
            mon.hp = 300;
            mon.speed = speed;
            mon.ability = Abilities::NONE;
            mon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            mon.base_types = mon.types;
        }
    }
    state
}

fn set_move(state: &mut State, side: SideReference, index: PokemonIndex, attack: Choices) {
    let pokemon = &mut state.get_side(&side).pokemon[index];
    pokemon.replace_move(M0, attack);
    pokemon.moves[&M0].pp = 12;
}

fn simulate(
    state: &mut State,
    a: SideAction,
    b: SideAction,
    damage_rolls: bool,
) -> Vec<StateInstructions> {
    state.validate().unwrap();
    let before = format!("{state:?}");
    let out = generate_instructions_from_side_actions(state, &a, &b, damage_rolls);
    assert_eq!(before, format!("{state:?}"));
    let mass = out.iter().map(|ins| ins.percentage as f64).sum::<f64>();
    assert!((mass - 100.0).abs() < 0.001, "probability mass {}", mass);
    for branch in &out {
        state.apply_instructions(&branch.instruction_list);
        for side in [A, B] {
            let swap_count = branch.instruction_list.iter().filter(|instruction| {
                matches!(instruction, Instruction::SwapSlots(reference) if *reference == side)
            }).count();
            assert_eq!(swap_count % 2, 0);
        }
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
    out
}

fn apply(state: &State, branch: &StateInstructions) -> State {
    let mut result = state.clone();
    result.apply_instructions(&branch.instruction_list);
    result
}

fn spend(branch: &StateInstructions, side: SideReference) -> Vec<i8> {
    branch
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref, amount, ..
            }) if *side_ref == side => Some(*amount),
            _ => None,
        })
        .collect()
}

fn damage_positions(branch: &StateInstructions) -> Vec<(SideReference, usize, i16)> {
    let mut focus = [0; 2];
    let mut hits = Vec::new();
    for instruction in &branch.instruction_list {
        match instruction {
            Instruction::SwapSlots(side) => focus[usize::from(*side == B)] ^= 1,
            Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount,
            }) => {
                hits.push((
                    *side_ref,
                    focus[usize::from(*side_ref == B)],
                    *damage_amount,
                ));
            }
            _ => {}
        }
    }
    hits
}

#[test]
fn accuracy_exceptions_follow_the_focused_recipient() {
    for (move_id, user, target, stage, expected) in [
        (Choices::TACKLE, Abilities::NONE, Abilities::NONE, 0, 75.0),
        (
            Choices::TACKLE,
            Abilities::UNAWARE,
            Abilities::NONE,
            0,
            100.0,
        ),
        (
            Choices::TACKLE,
            Abilities::NONE,
            Abilities::UNAWARE,
            -1,
            100.0,
        ),
        (Choices::TACKLE, Abilities::NONE, Abilities::NONE, -1, 75.0),
        (
            Choices::TACKLE,
            Abilities::NONE,
            Abilities::NOGUARD,
            0,
            100.0,
        ),
        (
            Choices::TACKLE,
            Abilities::KEENEYE,
            Abilities::NONE,
            0,
            if cfg!(any(feature = "gen4", feature = "gen5")) {
                75.0
            } else {
                100.0
            },
        ),
        (
            Choices::TACKLE,
            Abilities::ILLUMINATE,
            Abilities::NONE,
            0,
            if cfg!(any(
                feature = "gen4",
                feature = "gen5",
                feature = "gen6",
                feature = "gen7",
                feature = "gen8"
            )) {
                75.0
            } else {
                100.0
            },
        ),
        (
            Choices::SACREDSWORD,
            Abilities::NONE,
            Abilities::NONE,
            0,
            100.0,
        ),
        (
            Choices::CHIPAWAY,
            Abilities::NONE,
            Abilities::NONE,
            0,
            100.0,
        ),
        (
            Choices::DARKESTLARIAT,
            Abilities::NONE,
            Abilities::NONE,
            0,
            100.0,
        ),
    ] {
        let mut state = battle();
        let target_slot = if stage == 0 { 1 } else { 0 };
        let user_slot = 1 - target_slot;
        state.side_two.slot_b.as_mut().unwrap().evasion_boost = 1;
        state.side_one.slot_b.as_mut().unwrap().accuracy_boost = stage;
        state.side_one.pokemon[[P0, P1][user_slot]].ability = user;
        state.side_two.pokemon[[P0, P1][target_slot]].ability = target;
        set_move(&mut state, A, [P0, P1][user_slot], move_id);
        let mut actions = [PASS; 2];
        actions[user_slot] = action(SlotTarget::Foe(target_slot));

        let branches = simulate(&mut state, actions, [PASS; 2], false);
        let hit = branches
            .iter()
            .find(|branch| !damage_positions(branch).is_empty())
            .unwrap();
        assert_eq!(
            hit.percentage, expected,
            "{move_id:?}, {user:?}, {target:?}, {stage}"
        );
        assert!(matches!(&damage_positions(hit)[..], [(B, slot, 1..)] if *slot == target_slot));
    }
}

#[test]
fn evasion_exceptions_distinguish_ability_from_identification() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::HYDROPUMP);
    for (ability, volatile, evasion, expected) in [
        (Abilities::NONE, PokemonVolatileStatus::FORESIGHT, 1, 80.0),
        (Abilities::NONE, PokemonVolatileStatus::FORESIGHT, -1, 100.0),
        (Abilities::NONE, PokemonVolatileStatus::MIRACLEEYE, 1, 80.0),
        (
            Abilities::NONE,
            PokemonVolatileStatus::MIRACLEEYE,
            -1,
            100.0,
        ),
        #[cfg(not(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )))]
        (Abilities::MINDSEYE, PokemonVolatileStatus::NONE, 1, 80.0),
        #[cfg(not(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )))]
        (Abilities::MINDSEYE, PokemonVolatileStatus::NONE, -1, 80.0),
    ] {
        state.side_one.pokemon[P0].ability = ability;
        let target = state.side_two.slot_b.as_mut().unwrap();
        target.evasion_boost = evasion;
        target.volatile_statuses = Default::default();
        if volatile != PokemonVolatileStatus::NONE {
            target.volatile_statuses.insert(volatile);
        }

        let branches = simulate(
            &mut state,
            [action(SlotTarget::Foe(1)), PASS],
            [PASS; 2],
            false,
        );
        let hit = branches
            .iter()
            .find(|branch| !damage_positions(branch).is_empty())
            .unwrap();
        assert_eq!(
            hit.percentage, expected,
            "{ability:?}, {volatile:?}, {evasion}"
        );
        assert!(matches!(&damage_positions(hit)[..], [(B, 1, 1..)]));
    }
}

#[test]
fn defog_clears_hazards_without_bypassing_the_recipient_substitute() {
    for (side, target) in [(A, SlotTarget::Own(1)), (B, SlotTarget::Foe(1))] {
        for (ability, suppressed) in [
            (Abilities::NONE, false),
            (Abilities::INFILTRATOR, false),
            (Abilities::INFILTRATOR, true),
            #[cfg(feature = "champions")]
            (Abilities::STALWART, false),
        ] {
            let mut state = battle();
            set_move(&mut state, A, P0, Choices::DEFOG);
            state.side_one.pokemon[P0].ability = ability;
            if suppressed {
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::GASTROACID);
            }
            let target_side = state.get_side(&side);
            target_side.side_conditions.stealth_rock = 1;
            target_side.side_conditions.reflect = 3;
            let slot = target_side.slot_b.as_mut().unwrap();
            slot.volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            slot.substitute_health = 20;

            let branches = simulate(&mut state, [action(target), PASS], [PASS; 2], false);
            assert_eq!(branches.len(), 1);
            let branch = &branches[0];
            let drops = ability == Abilities::INFILTRATOR
                && !suppressed
                && !cfg!(any(feature = "gen4", feature = "gen5"));
            let mut expected = Vec::new();
            if drops {
                expected.push(Instruction::Boost(BoostInstruction {
                    side_ref: side,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -1,
                }));
            }
            expected.push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: side,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                },
            ));
            expected.push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: side,
                    side_condition: PokemonSideCondition::Reflect,
                    amount: -3,
                },
            ));
            assert_eq!(
                branch
                    .instruction_list
                    .iter()
                    .filter(|instruction| {
                        matches!(
                            instruction,
                            Instruction::Boost(_) | Instruction::ChangeSideCondition(_)
                        )
                    })
                    .cloned()
                    .collect::<Vec<_>>(),
                expected,
                "{target:?}, {ability:?}, suppressed: {suppressed}",
            );
            let mut result = apply(&state, branch);
            let target_side = result.get_side(&side);
            assert_eq!(target_side.side_conditions.stealth_rock, 0);
            assert_eq!(target_side.side_conditions.reflect, 0);
            assert_eq!(target_side.evasion_boost, 0);
            let slot = target_side.slot_b.as_ref().unwrap();
            assert_eq!(slot.evasion_boost, -i8::from(drops));
            assert!(slot
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE));
            assert_eq!(slot.substitute_health, 20);
        }
    }
}

#[test]
fn sweet_scent_respects_semi_invulnerability_in_the_other_slot() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::SWEETSCENT);
    let drop = if cfg!(any(feature = "gen4", feature = "gen5")) {
        -1
    } else {
        -2
    };
    for (move_id, volatile) in [
        (Choices::FLY, PokemonVolatileStatus::FLY),
        #[cfg(any(feature = "gen5", feature = "gen6", feature = "gen7"))]
        (Choices::SKYDROP, PokemonVolatileStatus::SKYDROP),
    ] {
        set_move(&mut state, B, P1, move_id);
        let slot = state.side_two.slot_b.as_mut().unwrap();
        slot.volatile_statuses = Default::default();
        slot.volatile_statuses.insert(volatile);
        for (ability, expected) in [(Abilities::NONE, 0), (Abilities::NOGUARD, drop)] {
            state.side_one.pokemon[P1].ability = ability;
            let branches = simulate(&mut state, [PASS, SPREAD], [PASS; 2], false);
            assert_eq!(branches.len(), 1);
            let result = apply(&state, &branches[0]);
            assert_eq!(result.side_two.evasion_boost, drop);
            assert_eq!(
                result.side_two.slot_b.as_ref().unwrap().evasion_boost,
                expected,
                "{volatile:?}, {ability:?}",
            );
            assert_eq!(branches[0].instruction_list.iter().filter(|instruction| matches!(
                instruction, Instruction::Boost(BoostInstruction { side_ref: B, stat: PokemonBoostableStat::Evasion, amount }) if *amount == drop
            )).count(), if expected == 0 { 1 } else { 2 });
        }
    }
}

#[test]
fn wide_lens_and_accuracy_protection_respect_suppression() {
    let mut state = battle();
    let actions = [PASS, action(SlotTarget::Foe(1))];
    set_move(&mut state, A, P1, Choices::HYDROPUMP);
    state.side_one.pokemon[P1].item = Items::WIDELENS;
    for (ability, embargo, probability) in [
        (Abilities::NONE, false, 88.0),
        (Abilities::KLUTZ, false, 80.0),
        (Abilities::NONE, true, 80.0),
    ] {
        state.side_one.pokemon[P1].ability = ability;
        let slot = state.side_one.slot_b.as_mut().unwrap();
        if embargo {
            slot.volatile_statuses
                .insert(PokemonVolatileStatus::EMBARGO);
        }
        let branches = simulate(&mut state, actions, [PASS; 2], false);
        let hit = branches
            .iter()
            .find(|branch| !damage_positions(branch).is_empty())
            .unwrap();
        assert_eq!(hit.percentage, probability);
        assert!(matches!(&damage_positions(hit)[..], [(B, 1, 1..)]));
    }

    set_move(&mut state, A, P1, Choices::SANDATTACK);
    for (ability, suppress, drops) in [
        (Abilities::KEENEYE, false, false),
        (Abilities::KEENEYE, true, true),
        (
            Abilities::ILLUMINATE,
            false,
            cfg!(any(
                feature = "gen4",
                feature = "gen5",
                feature = "gen6",
                feature = "gen7",
                feature = "gen8"
            )),
        ),
        #[cfg(not(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )))]
        (Abilities::MINDSEYE, false, false),
    ] {
        state.side_two.pokemon[P1].ability = ability;
        if suppress {
            state
                .side_two
                .slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::GASTROACID);
        } else {
            state
                .side_two
                .slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .remove(&PokemonVolatileStatus::GASTROACID);
        }
        state.side_two.slot_b.as_mut().unwrap().evasion_boost = 0;
        let branches = simulate(&mut state, actions, [PASS; 2], false);
        assert_eq!(branches.len(), 1);
        assert_eq!(
            branches[0]
                .instruction_list
                .contains(&Instruction::Boost(BoostInstruction {
                    side_ref: B,
                    stat: PokemonBoostableStat::Accuracy,
                    amount: -1,
                })),
            drops,
        );
        let result = apply(&state, &branches[0]);
        assert_eq!(result.side_two.accuracy_boost, 0);
        assert_eq!(
            result.side_two.slot_b.as_ref().unwrap().accuracy_boost,
            -i8::from(drops)
        );
    }
}

#[cfg(feature = "champions")]
#[test]
fn kowtow_cleave_ignores_evasion_in_either_foe_slot() {
    for (actor, target) in [(0, 1), (1, 0)] {
        let mut state = battle();
        set_move(&mut state, A, [P0, P1][actor], Choices::KOWTOWCLEAVE);
        let mut actions = [PASS; 2];
        actions[actor] = action(SlotTarget::Foe(target));
        let expected = simulate(&mut state, actions, [PASS; 2], false);
        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0].percentage, 100.0);
        assert!(matches!(
            &damage_positions(&expected[0])[..],
            [(B, slot, 1..)] if *slot == target
        ));

        for stage in [1, 6] {
            if target == 0 {
                state.side_two.evasion_boost = stage;
            } else {
                state.side_two.slot_b.as_mut().unwrap().evasion_boost = stage;
            }
            assert_eq!(simulate(&mut state, actions, [PASS; 2], false), expected);
        }
    }
}

#[test]
fn support_moves_ignore_accuracy_drops_in_the_second_slot() {
    for attack in [
        Choices::SWORDSDANCE,
        Choices::FOLLOWME,
        Choices::SAFEGUARD,
        Choices::REFLECT,
        Choices::LIGHTSCREEN,
        Choices::STEALTHROCK,
        Choices::TAILWIND,
        Choices::WISH,
        Choices::RAINDANCE,
        Choices::SUNNYDAY,
        Choices::SANDSTORM,
        Choices::HAIL,
        Choices::SNOWSCAPE,
    ] {
        let mut state = battle();
        set_move(&mut state, A, P1, attack);
        let actions = [PASS, SPREAD];
        let expected = simulate(&mut state, actions, [PASS; 2], false);
        assert_eq!(expected.len(), 1, "{attack:?}");
        assert_eq!(expected[0].percentage, 100.0, "{attack:?}");
        assert!(
            expected[0].instruction_list.iter().any(|instruction| {
                !matches!(
                    instruction,
                    Instruction::SwapSlots(_)
                        | Instruction::DecrementPP(_)
                        | Instruction::SetLastUsedMove(_)
                )
            }),
            "{:?}",
            attack
        );

        state.side_one.slot_b.as_mut().unwrap().accuracy_boost = -1;
        assert_eq!(
            simulate(&mut state, actions, [PASS; 2], false),
            expected,
            "{attack:?}"
        );
    }
}

#[cfg(feature = "champions")]
#[test]
fn allied_absorption_bypasses_accuracy_while_ability_shield_is_active() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::WATERGUN);
    state.side_one.pokemon[P0].ability = Abilities::WATERABSORB;
    state.side_one.pokemon[P0].hp = 150;
    state.side_one.pokemon[P0].item = Items::ABILITYSHIELD;
    state.side_one.slot_b.as_mut().unwrap().accuracy_boost = -1;
    state.side_two.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
    let choices = [PASS, action(SlotTarget::Own(0))];
    let active = simulate(&mut state, choices, [PASS; 2], false);
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].percentage, 100.0);
    assert!(active[0]
        .instruction_list
        .contains(&Instruction::Heal(HealInstruction {
            side_ref: A,
            heal_amount: 75,
        })));
    assert!(damage_positions(&active[0]).is_empty());

    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::EMBARGO);
    let suppressed = simulate(&mut state, choices, [PASS; 2], false);
    assert_eq!(suppressed.len(), 2);
    for branch in &suppressed {
        assert!(!branch
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::Heal(_))));
        let damage = damage_positions(branch);
        match damage.as_slice() {
            [] => assert_eq!(branch.percentage, 25.0),
            [(A, 0, 1..)] => assert_eq!(branch.percentage, 75.0),
            _ => panic!("unexpected damage positions: {:?}", damage),
        }
    }
}

#[test]
fn surf_visits_ally_then_foes_spends_pp_once_and_keeps_protected_targets_in_spread() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SURF);
    set_move(&mut state, B, P0, Choices::PROTECT);
    state.side_one.pokemon[P1].ability = Abilities::PRESSURE;
    for index in [P0, P1] {
        state.side_two.pokemon[index].ability = Abilities::PRESSURE;
    }
    let out = simulate(&mut state, [SPREAD, PASS], [SPREAD, PASS], false);
    assert_eq!(out.len(), 1);
    let branch = &out[0];
    assert_eq!(
        spend(branch, A),
        vec![if cfg!(feature = "gen4") { 4 } else { 3 }]
    );
    let hits = damage_positions(branch);
    let positions = hits
        .iter()
        .map(|(side, slot, _)| (*side, *slot))
        .collect::<Vec<_>>();
    assert_eq!(positions, vec![(A, 1), (B, 1)]);
    let mut target_state = state.clone();
    target_state.side_two.swap_slots();
    let mut surf = MOVES[&Choices::SURF].clone();
    surf.spread_hit = true;
    let (max, _) = calculate_damage(&target_state, &A, &surf, DamageRolls::Max).unwrap();
    assert_eq!(hits[1].2, (max as f32 * 0.925) as i16);

    state.side_one.pokemon[P0].moves[&M0].pp = 2;
    let out = simulate(&mut state, [SPREAD, PASS], [SPREAD, PASS], false);
    assert_eq!(spend(&out[0], A), vec![2]);
    assert_eq!(apply(&state, &out[0]).side_one.pokemon[P0].moves[&M0].pp, 0);
}

#[test]
fn earthquake_hits_the_ally_and_both_foes_in_order() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::EARTHQUAKE);
    let branch = &simulate(&mut state, [PASS, SPREAD], [PASS, PASS], false)[0];
    let hits = damage_positions(branch);
    assert_eq!(
        hits.iter().map(|(s, p, _)| (*s, *p)).collect::<Vec<_>>(),
        vec![(A, 0), (B, 0), (B, 1)]
    );
    assert!(hits.iter().all(|(_, _, amount)| *amount == hits[0].2));
    assert_eq!(spend(branch, A), vec![1]);
}

#[test]
fn rock_slide_rolls_accuracy_and_flinch_independently_per_foe() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::ROCKSLIDE);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let mut hit_mass = [0.0; 3];
    let mut both_hit_and_flinch = 0.0;
    for branch in &out {
        let hits = damage_positions(branch).len();
        hit_mass[hits] += branch.percentage;
        let flinches = branch.instruction_list.iter().filter(|i| matches!(
            i, Instruction::ApplyVolatileStatus(v) if v.volatile_status == PokemonVolatileStatus::FLINCH
        )).count();
        if hits == 2 && flinches == 2 {
            both_hit_and_flinch += branch.percentage;
        }
    }
    let p: f32 = if cfg!(feature = "champions") {
        0.95
    } else {
        0.9
    };
    assert!((hit_mass[0] - 100.0 * (1.0 - p).powi(2)).abs() < 0.001);
    assert!((hit_mass[1] - 200.0 * p * (1.0 - p)).abs() < 0.001);
    assert!((hit_mass[2] - 100.0 * p.powi(2)).abs() < 0.001);
    let flinch: f32 = if cfg!(feature = "champions") {
        0.2
    } else {
        0.3
    };
    assert!((both_hit_and_flinch - 100.0 * p.powi(2) * flinch.powi(2)).abs() < 0.001);
}

#[test]
fn spread_branches_combine_each_foes_average_and_critical_damage() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SWIFT);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], true);
    let mut swift = MOVES[&Choices::SWIFT].clone();
    swift.spread_hit = true;
    let (normal, critical) = calculate_damage(&state, &A, &swift, DamageRolls::Max).unwrap();
    assert!(f32::from(normal) < f32::from(critical) * 0.85);
    let mut crit_mass = [0.0; 3];
    let normal_average = (f32::from(normal) * 0.925) as i16;
    let critical_average = (f32::from(critical) * 0.925) as i16;
    assert_eq!(out.len(), 4);
    for branch in &out {
        let hits = damage_positions(branch);
        let crits = hits
            .iter()
            .filter(|(_, _, damage)| *damage > normal)
            .count();
        crit_mass[crits] += branch.percentage;
        assert_eq!(hits.len(), 2);
        for (_, _, damage) in hits {
            assert!(damage == normal_average || damage == critical_average);
        }
    }
    let crit = poke_engine::engine::generate_instructions::BASE_CRIT_CHANCE;
    assert!((crit_mass[2] - 100.0 * crit.powi(2)).abs() < 0.001);
    assert!((crit_mass[1] - 200.0 * crit * (1.0 - crit)).abs() < 0.001);
}

#[test]
fn earthquake_and_rock_slide_bound_damage_branches() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::EARTHQUAKE);
    set_move(&mut state, B, P0, Choices::ROCKSLIDE);
    let start = std::time::Instant::now();
    let out = simulate(&mut state, [SPREAD, PASS], [SPREAD, PASS], true);
    let elapsed = start.elapsed();

    assert!(
        out.len() <= 2usize.pow(3) * 5usize.pow(2),
        "{} branches",
        out.len()
    );
    assert!(out.len() > 8);
    assert!(elapsed < std::time::Duration::from_secs(2), "{:?}", elapsed);
    eprintln!(
        "{} branches in {elapsed:?}, including replay checks",
        out.len()
    );
}

#[cfg(not(feature = "gen4"))]
#[test]
fn contact_events_follow_recipient_damage_and_life_orb_is_paid_once() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::BRUTALSWING);
    state.side_one.pokemon[P0].item = Items::LIFEORB;
    state.side_one.pokemon[P1].ability = Abilities::ROUGHSKIN;
    state.side_two.pokemon[P0].item = Items::ROCKYHELMET;
    state.side_two.pokemon[P1].ability = Abilities::IRONBARBS;
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(out.len(), 1);
    let hits = damage_positions(&out[0]);
    assert_eq!(hits.len(), 7);
    assert_eq!((hits[0].0, hits[0].1), (A, 1));
    assert_eq!((hits[1].0, hits[1].1), (B, 0));
    assert_eq!((hits[2].0, hits[2].1), (B, 1));
    assert_eq!(
        &hits[3..],
        &[(A, 0, 37), (A, 0, 50), (A, 0, 37), (A, 0, 30)]
    );

    set_move(&mut state, A, P0, Choices::DISCHARGE);
    state.side_one.pokemon[P0].ability = Abilities::SHEERFORCE;
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(out.len(), 1);
    assert_eq!(damage_positions(&out[0]).len(), 3);
    assert!(!out[0].instruction_list.iter().any(|i| matches!(
        i, Instruction::ChangeStatus(status) if status.new_status == PokemonStatus::PARALYZE
    )));
}

#[test]
fn discharge_can_paralyze_any_subset_of_three_recipients() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::DISCHARGE);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let mut sets = [0.0; 8];
    let status = PokemonStatus::PARALYZE;
    for branch in &out {
        let result = apply(&state, branch);
        let mask = usize::from(result.side_one.pokemon[P1].status == status)
            | usize::from(result.side_two.pokemon[P0].status == status) << 1
            | usize::from(result.side_two.pokemon[P1].status == status) << 2;
        sets[mask] += branch.percentage;
    }
    assert!(sets.iter().all(|weight| *weight > 0.0));
    let p = MOVES[&Choices::DISCHARGE].secondaries.as_ref().unwrap()[0].chance / 100.0;
    assert!((sets[7] - 100.0 * p.powi(3)).abs() < 0.001);
}

#[test]
fn explosion_without_recipients_checks_the_generation_and_damp() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::EXPLOSION);
    state.side_one.pokemon[P0].hp = 0;
    state.side_two.pokemon[P0].ability = Abilities::DAMP;
    let branches = simulate(&mut state, [PASS, SPREAD], [PASS, PASS], false);
    assert_eq!(apply(&state, &branches[0]).side_one.pokemon[P1].hp, 300);
    assert_eq!(spend(&branches[0], A), vec![1]);

    let mut state = battle();
    set_move(&mut state, B, P0, Choices::EXPLOSION);
    set_move(&mut state, A, P1, Choices::EXPLOSION);
    state.side_two.pokemon[P0].speed = 260;
    state.side_two.pokemon[P1].hp = 1;
    state.side_two.pokemon[P2].hp = 100;
    state.side_one.pokemon[P0].hp = 1;
    state.side_one.pokemon[P1].types = (PokemonType::GHOST, PokemonType::TYPELESS);
    state.side_one.pokemon[P1].base_types = state.side_one.pokemon[P1].types;
    let out = simulate(&mut state, [PASS, SPREAD], [SPREAD, PASS], false);
    let branch = apply(&state, &out[0]);
    assert_eq!(branch.side_two.pokemon[P0].hp, 0);
    assert_eq!(branch.side_two.pokemon[P1].hp, 0);
    assert_eq!(branch.side_one.pokemon[P0].hp, 0);
    assert_eq!(
        branch.side_one.pokemon[P1].hp,
        if cfg!(feature = "gen4") { 300 } else { 0 }
    );
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn explosion_checks_effective_damp_once_before_the_hits() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::EXPLOSION);
    state.side_one.pokemon[P0].id = poke_engine::pokemon::PokemonName::WEEZING;
    state.side_two.pokemon[P0].id = poke_engine::pokemon::PokemonName::GOLDUCK;
    state.side_two.pokemon[P0].ability = Abilities::DAMP;
    for (weezing_ability, suppress_damp, hits) in [
        (Abilities::LEVITATE, false, false),
        (Abilities::NEUTRALIZINGGAS, false, true),
        (Abilities::LEVITATE, true, true),
    ] {
        state.side_one.pokemon[P0].ability = weezing_ability;
        if suppress_damp {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::GASTROACID);
        }
        let out = simulate(&mut state, [PASS, SPREAD], [PASS, PASS], false);
        let [branch] = out.as_slice() else {
            panic!("expected one Explosion outcome, got {:?}", out);
        };
        assert_eq!(spend(branch, A), vec![1]);
        let damage = damage_positions(branch);
        if hits {
            assert_eq!(damage.first(), Some(&(A, 1, 300)));
            assert!(damage
                .iter()
                .any(|&(side, slot, amount)| side == B && slot == 0 && amount > 0));
        } else {
            assert!(damage.is_empty());
        }
    }
}

#[test]
fn fainted_foe_retargets_and_acupressure_has_generation_specific_fallback() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::TACKLE);
    set_move(&mut state, A, P1, Choices::TACKLE);
    state.side_two.pokemon[P0].hp = 1;
    let aim = action(SlotTarget::Foe(0));
    let out = simulate(&mut state, [aim, aim], [PASS, PASS], false);
    let hits = damage_positions(&out[0]);
    assert_eq!(hits[0], (B, 0, 1));
    assert_eq!((hits[1].0, hits[1].1), (B, 1));

    let mut state = battle();
    set_move(&mut state, A, P0, Choices::ACUPRESSURE);
    set_move(&mut state, A, P1, Choices::MEMENTO);
    state.side_one.pokemon[P1].speed = 240;
    state.side_one.attack_boost = 6;
    state.side_one.defense_boost = 6;
    state.side_one.special_attack_boost = 6;
    state.side_one.special_defense_boost = 6;
    state.side_one.accuracy_boost = 6;
    state.side_one.evasion_boost = 6;
    let out = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), aim],
        [PASS, PASS],
        false,
    );
    assert_eq!(out.len(), 1);
    let result = apply(&state, &out[0]);
    assert_eq!(result.side_one.pokemon[P1].hp, 0);
    assert_eq!(
        result.side_one.speed_boost,
        if cfg!(feature = "gen5") { 0 } else { 2 }
    );
}

#[test]
fn struggle_samples_both_live_foes_and_recoils_once() {
    let mut state = battle();
    let struggle = SlotChoice {
        choice: MoveChoice::Struggle,
        target: SlotTarget::None,
    };
    let out = simulate(&mut state, [PASS, struggle], [PASS, PASS], false);
    assert_eq!(out.len(), 2);
    let mut targets = Vec::new();
    for branch in &out {
        assert_eq!(branch.percentage, 50.0);
        assert!(spend(branch, A).is_empty());
        let hits = damage_positions(branch);
        targets.push((hits[0].0, hits[0].1));
        assert_eq!(hits[1], (A, 1, 75));
        assert_eq!(hits.len(), 2);
    }
    assert_eq!(targets, vec![(B, 0), (B, 1)]);
}

#[test]
fn counter_uses_last_physical_foe_that_hit_the_actor() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::COUNTER);
    set_move(&mut state, B, P0, Choices::TACKLE);
    set_move(&mut state, B, P1, Choices::TACKLE);
    state.side_two.pokemon[P0].attack = 65;
    let out = simulate(
        &mut state,
        [PASS, SPREAD],
        [action(SlotTarget::Foe(1)); 2],
        false,
    );
    let hits = damage_positions(
        out.iter()
            .find(|branch| damage_positions(branch).len() == 3)
            .unwrap(),
    );
    assert_eq!((hits[0].0, hits[0].1), (A, 1));
    assert_eq!((hits[1].0, hits[1].1), (A, 1));
    assert_eq!(hits[2], (B, 1, 2 * hits[1].2));
}

#[test]
fn metal_burst_ignores_a_more_recent_allied_hit() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::TACKLE);
    set_move(&mut state, A, P1, Choices::METALBURST);
    set_move(&mut state, B, P1, Choices::WATERGUN);
    state.side_two.pokemon[P1].speed = 240;
    state.side_one.pokemon[P1].speed = 20;
    let out = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), SPREAD],
        [PASS, action(SlotTarget::Foe(1))],
        false,
    );
    let hits = damage_positions(
        out.iter()
            .find(|branch| damage_positions(branch).len() == 3)
            .unwrap(),
    );
    assert_eq!(hits[2], (B, 1, 3 * hits[0].2 / 2));
}

#[test]
fn retaliation_distinguishes_moves_when_the_source_faints_before_replying() {
    for (reply, attack, retargets) in [
        (Choices::COUNTER, Choices::AERIALACE, false),
        (Choices::MIRRORCOAT, Choices::WATERGUN, false),
        (Choices::METALBURST, Choices::WATERGUN, true),
        #[cfg(any(feature = "gen9", feature = "champions"))]
        (Choices::COMEUPPANCE, Choices::WATERGUN, true),
    ] {
        let mut state = battle();
        set_move(&mut state, A, P1, reply);
        set_move(&mut state, B, P0, attack);
        let source = &mut state.side_two.pokemon[P0];
        source.item = Items::LIFEORB;
        source.hp = 1;
        source.speed = 200;

        let out = simulate(
            &mut state,
            [PASS, SPREAD],
            [action(SlotTarget::Foe(1)), PASS],
            false,
        );
        assert_eq!(out.len(), 1, "{reply:?}");
        assert_eq!(out[0].percentage, 100.0);
        let hits = damage_positions(&out[0]);
        assert_eq!((hits[0].0, hits[0].1), (A, 1));
        assert_eq!(hits[1], (B, 0, 1));
        if retargets {
            assert_eq!(hits[2..], [(B, 1, hits[0].2 * 3 / 2)], "{reply:?}");
        } else {
            assert_eq!(hits.len(), 2, "{reply:?}");
        }
    }
}

#[test]
fn sleep_talk_only_executes_replies_that_do_not_require_a_before_turn_callback() {
    for (reply, attack, replies) in [
        (Choices::COUNTER, Choices::AERIALACE, false),
        (Choices::MIRRORCOAT, Choices::WATERGUN, false),
        (Choices::METALBURST, Choices::WATERGUN, true),
        #[cfg(any(feature = "gen9", feature = "champions"))]
        (Choices::COMEUPPANCE, Choices::WATERGUN, true),
    ] {
        let mut state = battle();
        set_move(&mut state, A, P1, Choices::SLEEPTALK);
        set_move(&mut state, B, P0, attack);
        state.side_two.pokemon[P0].speed = 200;
        let user = &mut state.side_one.pokemon[P1];
        user.replace_move(M1, reply);
        user.status = PokemonStatus::SLEEP;
        user.rest_turns = 2;

        let out = simulate(
            &mut state,
            [PASS, SPREAD],
            [action(SlotTarget::Foe(1)), PASS],
            false,
        );
        assert_eq!(out.len(), 1, "{reply:?}");
        let hits = damage_positions(&out[0]);
        assert_eq!((hits[0].0, hits[0].1), (A, 1));
        if replies {
            assert_eq!(hits[1..], [(B, 0, hits[0].2 * 3 / 2)], "{reply:?}");
        } else {
            assert_eq!(hits.len(), 1, "{reply:?}");
        }
        assert_eq!(spend(&out[0], A), vec![1]);
        assert_eq!(
            apply(&state, &out[0]).side_one.pokemon[P1].moves[&M1].pp,
            state.side_one.pokemon[P1].moves[&M1].pp
        );
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn ally_substitute_and_weakness_policy_share_the_damage_path() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::WATERGUN);
    state.side_one.pokemon[P1].types = (PokemonType::FIRE, PokemonType::TYPELESS);
    state.side_one.pokemon[P1].base_types = state.side_one.pokemon[P1].types;
    state.side_one.pokemon[P1].item = Items::WEAKNESSPOLICY;
    state.use_damage_dealt = true;
    let aim = action(SlotTarget::Own(1));
    let branch = &simulate(&mut state, [aim, PASS], [PASS, PASS], false)[0];
    let result = apply(&state, branch);
    assert_eq!(result.side_one.slot_b.as_ref().unwrap().attack_boost, 2);
    assert!(result.side_one.damage_dealt.damage > 0);
    assert_eq!(result.side_one.pokemon[P1].item, Items::NONE);

    let ally = state.side_one.slot_b.as_mut().unwrap();
    ally.substitute_health = 15;
    ally.volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let branch = &simulate(&mut state, [aim, PASS], [PASS, PASS], false)[0];
    let result = apply(&state, branch);
    assert_eq!(result.side_one.pokemon[P1].hp, 300);
    assert_eq!(result.side_one.pokemon[P1].item, Items::WEAKNESSPOLICY);
    assert_eq!(result.side_one.damage_dealt.damage, 15);
    assert!(result.side_one.damage_dealt.hit_substitute);
}

#[test]
fn sleep_talk_calls_a_spread_move_and_spends_only_the_callers_pp() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SLEEPTALK);
    let user = &mut state.side_one.pokemon[P0];
    user.replace_move(M1, Choices::SURF);
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 2;
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(out.len(), 1);
    let branch = &out[0];
    assert_eq!(damage_positions(branch).len(), 3);
    assert_eq!(spend(branch, A), vec![1]);
    let result = apply(&state, branch);
    assert_eq!(
        result.side_one.pokemon[P0].moves[&M1].pp,
        state.side_one.pokemon[P0].moves[&M1].pp
    );
}

#[test]
fn field_side_and_group_moves_apply_to_their_own_scope() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::LIFEDEW);
    set_move(&mut state, B, P0, Choices::SPIKES);
    state.side_one.pokemon[P0].hp = 100;
    state.side_one.pokemon[P1].hp = 100;
    let out = simulate(&mut state, [SPREAD, PASS], [SPREAD, PASS], false);
    let result = apply(&state, &out[0]);
    assert_eq!(result.side_one.pokemon[P0].hp, 175);
    assert_eq!(result.side_one.pokemon[P1].hp, 175);
    assert_eq!(result.side_one.side_conditions.spikes, 1);
    assert_eq!(result.side_two.pokemon[P0].hp, 300);

    for side in [&mut state.side_one, &mut state.side_two] {
        side.attack_boost = 2;
        side.slot_b.as_mut().unwrap().speed_boost = -2;
    }
    set_move(&mut state, A, P0, Choices::HAZE);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let result = apply(&state, &out[0]);
    for side in [&result.side_one, &result.side_two] {
        assert_eq!(side.attack_boost, 0);
        assert_eq!(side.slot_b.as_ref().unwrap().speed_boost, 0);
    }
}

#[test]
fn both_hits_on_an_ally_can_trigger_contact_reactions() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::DOUBLEKICK);
    state.side_one.pokemon[P1].ability = Abilities::ROUGHSKIN;
    let branches = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let hits = damage_positions(&branches[0]);
    assert_eq!(hits.len(), 4);
    assert_eq!((hits[0].0, hits[0].1), (A, 1));
    assert_eq!(hits[1], (A, 0, 37));
    assert_eq!((hits[2].0, hits[2].1), (A, 1));
    assert_eq!(hits[3], (A, 0, 37));

    state.side_one.pokemon[P0].hp = 20;
    let branches = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(damage_positions(&branches[0]).len(), 2);
    assert_eq!(apply(&state, &branches[0]).side_one.pokemon[P0].hp, 0);
}

#[test]
fn ally_hits_use_actual_hp_for_drain_and_recoil() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::GIGADRAIN);
    state.side_one.pokemon[P0].hp = 100;
    let a = [action(SlotTarget::Own(1)), PASS];
    let branches = simulate(&mut state, a, [PASS, PASS], false);
    let actual = apply(&state, &branches[0]);
    let damage = 300 - actual.side_one.pokemon[P1].hp;
    let heal = if cfg!(feature = "gen4") {
        damage / 2
    } else {
        (damage + 1) / 2
    };
    assert!(damage > 0);
    assert_eq!(actual.side_one.pokemon[P0].hp, 100 + heal);

    set_move(&mut state, A, P0, Choices::DOUBLEEDGE);
    let branches = simulate(&mut state, a, [PASS, PASS], false);
    let actual = apply(&state, &branches[0]);
    let damage = 300 - actual.side_one.pokemon[P1].hp;
    let recoil = if cfg!(feature = "gen4") {
        damage / 3
    } else {
        (damage + 1) / 3
    };
    assert!(damage > 0);
    assert_eq!(actual.side_one.pokemon[P0].hp, 100 - recoil);
}

#[test]
fn an_ally_targeted_charge_pays_once_and_checks_protect_on_release() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SOLARBEAM);
    set_move(&mut state, A, P1, Choices::PROTECT);
    let a = [action(SlotTarget::Own(1)), PASS];
    let branches = simulate(&mut state, a, [PASS, PASS], false);
    assert_eq!(spend(&branches[0], A), vec![1]);
    let mut state = apply(&state, &branches[0]);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SOLARBEAM));
    let branches = simulate(&mut state, [a[0], SPREAD], [PASS, PASS], false);
    assert_eq!(spend(&branches[0], A), vec![1]);
    assert!(damage_positions(&branches[0]).is_empty());
    let state = apply(&state, &branches[0]);
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SOLARBEAM));
    assert_eq!(state.side_one.pokemon[P0].moves[&M0].pp, 11);
    assert_eq!(state.side_one.pokemon[P1].moves[&M0].pp, 11);
}

#[test]
fn charge_moves_resolve_immediately_in_their_matching_weather() {
    for (attack, weather, ability, spa) in [
        (Choices::SOLARBEAM, Weather::SUN, Abilities::NONE, 0),
        (Choices::SOLARBEAM, Weather::HARSHSUN, Abilities::NONE, 0),
        (Choices::SOLARBLADE, Weather::SUN, Abilities::NONE, 0),
        #[cfg(feature = "champions")]
        (Choices::SOLARBEAM, Weather::NONE, Abilities::MEGASOL, 0),
        #[cfg(any(feature = "gen9", feature = "champions"))]
        (Choices::ELECTROSHOT, Weather::RAIN, Abilities::NONE, 1),
        #[cfg(any(feature = "gen9", feature = "champions"))]
        (Choices::ELECTROSHOT, Weather::HEAVYRAIN, Abilities::NONE, 1),
    ] {
        let mut state = battle();
        set_move(&mut state, A, P0, attack);
        state.side_one.pokemon[P0].ability = ability;
        if weather != Weather::NONE {
            state.weather.weather_type = weather;
            state.weather.turns_remaining = 3;
        }
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert_eq!(out.len(), 1, "{attack:?} in {weather:?}");
        let hits = damage_positions(&out[0]);
        assert_eq!(hits.len(), 1, "{attack:?} in {weather:?}");
        assert_eq!((hits[0].0, hits[0].1), (B, 0));
        assert_eq!(spend(&out[0], A), vec![1]);
        let result = apply(&state, &out[0]);
        assert!(result.side_one.volatile_statuses.is_empty());
        assert_eq!(result.side_one.special_attack_boost, spa);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn move_order_reads_the_new_occupant_and_upper_hand_requires_a_priority_attack() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::FISHIOUSREND);
    state.side_two.pokemon[P2] = state.side_two.pokemon[P0].clone();
    let switch = SlotChoice {
        choice: MoveChoice::Switch(P2),
        target: SlotTarget::None,
    };
    let a = [action(SlotTarget::Foe(0)), PASS];
    let branches = simulate(&mut state, a, [switch, PASS], false);
    let hits = damage_positions(&branches[0]);
    let mut choice = MOVES[&Choices::FISHIOUSREND].clone();
    choice.base_power *= 2.0;
    let (max, _) = calculate_damage(&state, &A, &choice, DamageRolls::Max).unwrap();
    assert_eq!(hits, vec![(B, 0, (max as f32 * 0.925) as i16)]);
    assert_eq!(apply(&state, &branches[0]).side_two.active_index, P2);

    set_move(&mut state, A, P0, Choices::UPPERHAND);
    set_move(&mut state, B, P0, Choices::QUICKGUARD);
    let branches = simulate(&mut state, a, [SPREAD, PASS], false);
    assert!(damage_positions(&branches[0]).is_empty());
    set_move(&mut state, B, P0, Choices::QUICKATTACK);
    let branches = simulate(&mut state, a, [action(SlotTarget::Foe(0)), PASS], false);
    let hits = damage_positions(&branches[0]);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].0, hits[0].1), (B, 0));
}

#[test]
fn ally_team_moves_cure_active_slots_and_reserves_with_one_pp_cost() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::AROMATHERAPY);
    state.side_one.pokemon[P0].status = PokemonStatus::TOXIC;
    state.side_one.side_conditions.toxic_count = 3;
    state.side_one.pokemon[P1].status = PokemonStatus::TOXIC;
    state.side_one.slot_b.as_mut().unwrap().toxic_count = 2;
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P2].status = PokemonStatus::BURN;
    state.side_two.pokemon[P0].status = PokemonStatus::BURN;
    let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(spend(&branches[0], A), vec![1]);
    let next = apply(&state, &branches[0]);
    for index in [P0, P1, P2] {
        assert_eq!(next.side_one.pokemon[index].status, PokemonStatus::NONE);
    }
    assert_eq!(next.side_one.side_conditions.toxic_count, 0);
    assert_eq!(next.side_one.slot_b.as_ref().unwrap().toxic_count, 0);
    assert_eq!(next.side_two.pokemon[P0].status, PokemonStatus::BURN);
}

#[test]
fn metal_burst_returns_at_least_one_when_an_hp_hit_is_reduced_to_zero() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::METALBURST);
    set_move(&mut state, B, P1, Choices::TACKLE);
    state.side_one.pokemon[P0].speed = 70;
    state.side_one.pokemon[P0].hp = 1;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::ENDURE);
    let branches = simulate(
        &mut state,
        [SPREAD, PASS],
        [PASS, action(SlotTarget::Foe(0))],
        false,
    );
    let branch = branches
        .iter()
        .find(|branch| damage_positions(branch).len() == 2)
        .unwrap();
    assert_eq!(damage_positions(branch), vec![(A, 0, 0), (B, 1, 1)]);
}

#[test]
fn rampaging_moves_sample_a_new_foe_during_a_lock() {
    for move_id in [Choices::OUTRAGE, Choices::THRASH, Choices::PETALDANCE] {
        let mut state = battle();
        set_move(&mut state, A, P0, move_id);
        state.use_last_used_move = true;
        let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
        assert_eq!(branches.len(), 2);
        for (slot, branch) in branches.iter().enumerate() {
            assert_eq!(branch.percentage, 50.0);
            let hits = damage_positions(branch);
            assert_eq!((hits[0].0, hits[0].1), (B, slot));
        }
        let mut state = apply(&state, &branches[0]);
        assert!(state
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE));
        let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
        for slot in 0..2 {
            let mass: f32 = branches
                .iter()
                .filter(|branch| {
                    damage_positions(branch)
                        .iter()
                        .any(|(side, target, _)| *side == B && *target == slot)
                })
                .map(|branch| branch.percentage)
                .sum();
            assert!((mass - 50.0).abs() < 0.001);
        }
        assert!(branches.iter().all(|branch| spend(branch, A).is_empty()));
    }
}

#[test]
fn mirror_coat_uses_the_last_special_hit_even_after_a_physical_hit() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::MIRRORCOAT);
    set_move(&mut state, B, P0, Choices::WATERGUN);
    set_move(&mut state, B, P1, Choices::TACKLE);
    let branches = simulate(
        &mut state,
        [PASS, SPREAD],
        [action(SlotTarget::Foe(1)); 2],
        false,
    );
    let branch = branches
        .iter()
        .find(|branch| damage_positions(branch).len() == 3)
        .unwrap();
    let hits = damage_positions(branch);
    assert_eq!(hits[2], (B, 0, hits[0].2 * 2));
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn comeuppance_uses_the_last_received_damage_even_from_the_second_foe() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::COMEUPPANCE);
    set_move(&mut state, B, P0, Choices::WATERGUN);
    set_move(&mut state, B, P1, Choices::TACKLE);
    state.side_one.pokemon[P1].speed = 50;
    let branches = simulate(
        &mut state,
        [PASS, SPREAD],
        [action(SlotTarget::Foe(1)); 2],
        false,
    );
    let branch = branches
        .iter()
        .find(|branch| damage_positions(branch).len() == 3)
        .unwrap();
    let hits = damage_positions(branch);
    assert_eq!(hits[2], (B, 1, hits[1].2 * 3 / 2));
}

#[test]
fn truant_checks_the_user_once_even_when_a_spread_move_hits_three_targets() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SURF);
    state.side_one.pokemon[P0].ability = Abilities::TRUANT;
    let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let branch = &branches[0];
    assert_eq!(damage_positions(branch).len(), 3);
    assert_eq!(branch.instruction_list.iter().filter(|i| matches!(
        i, Instruction::ApplyVolatileStatus(status) if status.volatile_status == PokemonVolatileStatus::TRUANT
    )).count(), 1);
    let mut state = apply(&state, branch);
    let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert!(damage_positions(&branches[0]).is_empty());
    assert!(spend(&branches[0], A).is_empty());
    assert!(!apply(&state, &branches[0])
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRUANT));
}

#[test]
fn acupressure_boosts_the_selected_living_ally() {
    let mut state = battle();
    set_move(&mut state, A, P1, Choices::ACUPRESSURE);
    state.side_one.attack_boost = 6;
    state.side_one.defense_boost = 6;
    state.side_one.special_attack_boost = 6;
    state.side_one.special_defense_boost = 6;
    state.side_one.accuracy_boost = 6;
    state.side_one.evasion_boost = 6;
    let branches = simulate(
        &mut state,
        [PASS, action(SlotTarget::Own(0))],
        [PASS, PASS],
        false,
    );
    assert_eq!(branches.len(), 1);
    let next = apply(&state, &branches[0]);
    assert_eq!(next.side_one.speed_boost, 2);
    assert_eq!(next.side_one.slot_b.as_ref().unwrap().speed_boost, 0);
}

#[test]
fn acupressure_on_its_substituted_user_only_fails_in_gen4() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::ACUPRESSURE);
    state.side_one.substitute_health = 50;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let branches = simulate(
        &mut state,
        [action(SlotTarget::Own(0)), PASS],
        [PASS, PASS],
        false,
    );
    let raised: Vec<_> = branches
        .iter()
        .flat_map(|branch| &branch.instruction_list)
        .filter_map(|instruction| match instruction {
            Instruction::Boost(boost) => Some((boost.side_ref, boost.stat, boost.amount)),
            _ => None,
        })
        .collect();

    assert!(branches.iter().all(|branch| spend(branch, A) == [1]));
    if cfg!(feature = "gen4") {
        assert_eq!(branches.len(), 1);
        assert!(raised.is_empty());
    } else {
        assert_eq!(branches.len(), 7);
        assert_eq!(
            raised,
            [
                PokemonBoostableStat::Attack,
                PokemonBoostableStat::Defense,
                PokemonBoostableStat::SpecialAttack,
                PokemonBoostableStat::SpecialDefense,
                PokemonBoostableStat::Speed,
                PokemonBoostableStat::Accuracy,
                PokemonBoostableStat::Evasion,
            ]
            .map(|stat| (A, stat, 2))
        );
    }
}

#[cfg(feature = "champions")]
#[test]
fn aura_guard_halves_contact_damage_for_a_mega_lucario_in_either_slot() {
    use poke_engine::pokemon::PokemonName;

    for (slot, index) in [(0, P0), (1, P1)] {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::BRICKBREAK);
        set_move(&mut state, B, index, Choices::SPLASH);
        let lucario = &mut state.side_two.pokemon[index];
        lucario.id = PokemonName::LUCARIO;
        lucario.item = Items::LUCARIONITEZ;
        let before = state.serialize();
        let mut foes = [PASS; 2];
        foes[slot] = SlotChoice {
            choice: MoveChoice::MoveMega(M0),
            target: SlotTarget::None,
        };
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(slot)), PASS],
            foes,
            true,
        );
        assert_eq!(out.len(), 2);
        for (branch, damage) in out.iter().zip([31, 47]) {
            assert_eq!(damage_positions(branch), vec![(B, slot, damage)]);
            let mut result = apply(&state, branch);
            let mega = &result.side_two.pokemon[index];
            assert_eq!(
                (mega.id, mega.ability),
                (PokemonName::LUCARIOMEGAZ, Abilities::AURAGUARD)
            );
            result.reverse_instructions(&branch.instruction_list);
            assert_eq!(before, result.serialize());
        }
    }
}

#[cfg(feature = "champions")]
#[test]
fn aura_guard_follows_move_contact_and_suppression_in_doubles() {
    for (attack, item, ability, partner, halved) in [
        (
            Choices::TACKLE,
            Items::NONE,
            Abilities::NONE,
            Abilities::NONE,
            true,
        ),
        (
            Choices::TACKLE,
            Items::PROTECTIVEPADS,
            Abilities::NONE,
            Abilities::NONE,
            true,
        ),
        (
            Choices::TACKLE,
            Items::NONE,
            Abilities::LONGREACH,
            Abilities::NONE,
            false,
        ),
        (
            Choices::TACKLE,
            Items::NONE,
            Abilities::MOLDBREAKER,
            Abilities::NONE,
            false,
        ),
        (
            Choices::TACKLE,
            Items::NONE,
            Abilities::NONE,
            Abilities::NEUTRALIZINGGAS,
            false,
        ),
        (
            Choices::WATERGUN,
            Items::NONE,
            Abilities::NONE,
            Abilities::NONE,
            false,
        ),
        (
            Choices::MACHPUNCH,
            Items::NONE,
            Abilities::NONE,
            Abilities::NONE,
            true,
        ),
        (
            Choices::MACHPUNCH,
            Items::PUNCHINGGLOVE,
            Abilities::NONE,
            Abilities::NONE,
            false,
        ),
        (
            Choices::BRUTALSWING,
            Items::NONE,
            Abilities::NONE,
            Abilities::NONE,
            true,
        ),
        (
            Choices::BRUTALSWING,
            Items::PROTECTIVEPADS,
            Abilities::NONE,
            Abilities::NONE,
            true,
        ),
    ] {
        let target = if attack == Choices::BRUTALSWING {
            SPREAD
        } else {
            action(SlotTarget::Foe(1))
        };
        let damage = |defender_ability: Abilities| {
            let mut state = battle();
            set_move(&mut state, A, P0, attack);
            state.side_one.pokemon[P0].item = item;
            state.side_one.pokemon[P0].ability = ability;
            state.side_one.pokemon[P1].ability = partner;
            state.side_two.pokemon[P1].ability = defender_ability;
            let out = simulate(&mut state, [target, PASS], [PASS; 2], false);
            assert_eq!(out.len(), 1);
            300 - apply(&state, &out[0]).side_two.pokemon[P1].hp
        };
        let normal = damage(Abilities::NONE);
        let expected = if halved { normal / 2 } else { normal };
        assert_eq!(
            expected,
            damage(Abilities::AURAGUARD),
            "{attack:?} {item:?} {ability:?} {partner:?}"
        );
    }
}

fn count_down_rest(side_ref: SideReference) -> Instruction {
    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction { side_ref })
}

#[test]
fn rest_sleepers_only_count_down_until_they_wake() {
    for rest_turns in [2, 3] {
        let mut state = battle();
        set_move(&mut state, A, P1, Choices::POUND);
        set_move(&mut state, B, P0, Choices::PROTECT);
        for (side, index) in [(A, P1), (B, P0)] {
            let sleeper = &mut state.get_side(&side).pokemon[index];
            sleeper.status = PokemonStatus::SLEEP;
            sleeper.rest_turns = rest_turns;
        }
        state
            .side_one
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);

        let out = simulate(
            &mut state,
            [PASS, action(SlotTarget::Foe(0))],
            [SPREAD, PASS],
            false,
        );

        let [branch] = out.as_slice() else {
            panic!("expected one sleeping outcome, got {:?}", out);
        };
        assert_eq!(
            branch.instruction_list,
            [
                count_down_rest(B),
                Instruction::SwapSlots(A),
                count_down_rest(A),
                Instruction::SwapSlots(A),
            ]
        );
    }
}

#[test]
fn rest_sleeper_acts_on_the_waking_turn_and_with_snore() {
    let snore_damage = if cfg!(any(feature = "gen4", feature = "gen5")) {
        25
    } else {
        33
    };
    for (attack, rest_turns, damage) in [(Choices::POUND, 1, 25), (Choices::SNORE, 2, snore_damage)]
    {
        let mut state = battle();
        set_move(&mut state, A, P0, attack);
        let sleeper = &mut state.side_one.pokemon[P0];
        sleeper.status = PokemonStatus::SLEEP;
        sleeper.rest_turns = rest_turns;
        state.side_two.pokemon[P0].ability = Abilities::SHIELDDUST;

        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );

        let mut expected = vec![
            count_down_rest(A),
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: B,
                damage_amount: damage,
            }),
        ];
        if rest_turns == 1 {
            expected.insert(
                0,
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: A,
                    pokemon_index: P0,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
            );
        }
        let [branch] = out.as_slice() else {
            panic!("expected one attacking outcome, got {:?}", out);
        };
        assert_eq!(branch.instruction_list, expected, "{attack:?}");
    }
}

#[test]
fn explosion_and_self_destruct_halve_the_defense_only_once() {
    let gen4 = cfg!(feature = "gen4");
    for (attack, doubles_damage, singles_damage) in [
        (
            Choices::EXPLOSION,
            if gen4 { 231 } else { 116 },
            if gen4 { 333 } else { 168 },
        ),
        (
            Choices::SELFDESTRUCT,
            if gen4 { 185 } else { 92 },
            if gen4 { 267 } else { 135 },
        ),
    ] {
        let mut state = battle();
        set_move(&mut state, A, P0, attack);

        let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);

        let [branch] = out.as_slice() else {
            panic!("expected one spread outcome, got {:?}", out);
        };
        assert_eq!(
            damage_positions(branch),
            [
                (A, 0, 300),
                (A, 1, doubles_damage),
                (B, 0, doubles_damage),
                (B, 1, doubles_damage),
            ],
            "{attack:?}"
        );

        state.side_one.slot_b = None;
        state.side_two.slot_b = None;
        let rolls =
            calculate_damage_rolls(state, &A, MOVES[&attack].clone(), &Choice::default()).unwrap();
        assert_eq!(rolls[0], singles_damage, "{attack:?}");
    }
}
