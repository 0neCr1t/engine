#![cfg(feature = "gen1")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus as V};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangePartialTrapLockInstruction, DamageInstruction,
    DecrementPPInstruction, Instruction, RemoveVolatileStatusInstruction, StateInstructions,
    SwitchInstruction,
};
use poke_engine::mcts::perform_mcts;
use poke_engine::pokemon::PokemonName;
use poke_engine::search::expectiminimax_search;
use poke_engine::state::SideReference::{SideOne, SideTwo};
use poke_engine::state::{
    PartialTrapLock, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, SideReference,
    State, VolatileStatusDurations,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TRAP: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const TACKLE: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const AGILITY: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);
const SWITCH: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);
const NONE: MoveChoice = MoveChoice::None;
const DAMAGE: i16 = 14;

fn battle(trapping_move: Choices) -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            side.pokemon[index].hp = 400;
            side.pokemon[index].maxhp = 400;
        }
        for index in [
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            side.pokemon[index].hp = 0;
        }
    }
    let user = state.side_one.get_active();
    user.id = PokemonName::DRAGONITE;
    user.speed = 200;
    user.replace_move(PokemonMoveIndex::M0, trapping_move);
    user.replace_move(PokemonMoveIndex::M1, Choices::AGILITY);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state
}

fn trapped_battle(uses: i8) -> State {
    let mut state = battle(Choices::WRAP);
    state.side_one.volatile_status_durations.partial_trap_lock = lock(uses, DAMAGE);
    state.side_two.volatile_statuses.insert(V::PARTIALLYTRAPPED);
    state
}

fn lock(uses: i8, damage: i16) -> Option<PartialTrapLock> {
    Some(PartialTrapLock {
        move_index: PokemonMoveIndex::M0,
        uses,
        damage,
    })
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn change_lock(
    previous_lock: Option<PartialTrapLock>,
    new_lock: Option<PartialTrapLock>,
) -> Instruction {
    Instruction::ChangePartialTrapLock(ChangePartialTrapLockInstruction::between(
        SideOne,
        previous_lock,
        new_lock,
    ))
}

fn apply(side_ref: SideReference, volatile_status: V) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref,
        volatile_status,
    })
}

fn remove(side_ref: SideReference, volatile_status: V) -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref,
        volatile_status,
    })
}

fn switch(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

fn resolve(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let text = state.serialize();
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    assert_eq!(format!("{state:?}"), before);
    let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.001, "{}", total);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        let reloaded = State::deserialize(&state.serialize());
        assert_eq!(
            reloaded
                .side_one
                .volatile_status_durations
                .partial_trap_lock,
            state.side_one.volatile_status_durations.partial_trap_lock
        );
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
        assert_eq!(state.serialize(), text);
    }
    branches
}

fn assert_branches(branches: &[StateInstructions], expected: &[(f32, Vec<Instruction>)]) {
    assert_eq!(branches.len(), expected.len(), "{:?}", branches);
    for (branch, (percentage, instructions)) in branches.iter().zip(expected) {
        assert!(
            (branch.percentage - percentage).abs() < 0.001,
            "{:?}",
            branches
        );
        assert_eq!(&branch.instruction_list, instructions);
    }
}

fn apply_branch(
    state: &mut State,
    branches: &[StateInstructions],
    wanted: impl Fn(&State) -> bool,
) {
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        if wanted(state) {
            return;
        }
        state.reverse_instructions(&branch.instruction_list);
    }
    panic!("no branch reaches the wanted state: {:?}", branches);
}

fn is_locked(state: &State) -> bool {
    state.partial_trap_lock(&SideOne).is_some()
}

#[test]
fn a_hit_locks_the_user_and_cancels_the_action_of_a_slower_target() {
    for (trapping_move, accuracy) in [
        (Choices::WRAP, 85.0),
        (Choices::BIND, 75.0),
        (Choices::CLAMP, 75.0),
        (Choices::FIRESPIN, 70.0),
    ] {
        let mut state = battle(trapping_move);

        let branches = resolve(&mut state, TRAP, TACKLE);

        assert!((branches[0].percentage - (100.0 - accuracy)).abs() < 0.001);
        assert!(matches!(
            branches[0].instruction_list.as_slice(),
            [Instruction::Damage(hit)] if hit.side_ref == SideOne
        ));
        for branch in &branches[1..] {
            let [Instruction::Damage(hit), trap, start] = branch.instruction_list.as_slice() else {
                panic!("{:?}", branch);
            };
            assert_eq!(hit.side_ref, SideTwo);
            assert_eq!(trap, &apply(SideTwo, V::PARTIALLYTRAPPED));
            assert_eq!(start, &change_lock(None, lock(1, hit.damage_amount)));
        }
        assert_eq!(branches.len(), 3);
    }
}

#[test]
fn a_faster_target_still_acts_on_the_first_turn_only() {
    let mut state = battle(Choices::WRAP);
    state.side_two.get_active().speed = 300;

    let branches = resolve(&mut state, TRAP, TACKLE);
    assert!(branches.iter().all(|branch| matches!(
        branch.instruction_list[0],
        Instruction::Damage(DamageInstruction {
            side_ref: SideOne,
            ..
        })
    )));
    apply_branch(&mut state, &branches, is_locked);
    let hp = state.side_one.get_active_immutable().hp;

    let branches = resolve(&mut state, TRAP, TACKLE);
    assert_eq!(branches.len(), 2);
    apply_branch(&mut state, &branches, is_locked);
    assert_eq!(state.side_one.get_active_immutable().hp, hp);
}

#[test]
fn the_target_can_switch_and_the_user_can_only_repeat_the_move_or_switch() {
    let mut state = trapped_battle(1);

    assert_eq!(
        state.get_all_options(),
        (vec![TRAP, SWITCH], vec![NONE, SWITCH])
    );

    state.side_one.get_active().moves.m0.pp = 0;
    assert_eq!(state.root_get_all_options().0, vec![TRAP, SWITCH]);
}

#[test]
fn a_sleeping_target_keeps_its_moves_and_loses_a_sleep_turn() {
    let mut state = trapped_battle(4);
    state.side_two.get_active().status = PokemonStatus::SLEEP;

    let options = state.get_all_options().1;
    assert!(options.contains(&TACKLE) && options.contains(&SWITCH));

    let branches = resolve(&mut state, TRAP, TACKLE);
    apply_branch(&mut state, &branches, |after| {
        after.side_two.get_active_immutable().sleep_turns == 1
    });
}

#[test]
fn repeated_uses_never_miss_and_keep_the_damage_and_the_pp() {
    let mut state = trapped_battle(1);
    state.side_one.get_active().moves.m0.pp = 5;
    state.side_one.accuracy_boost = -6;
    state.side_two.defense_boost = 6;

    let branches = resolve(&mut state, TRAP, NONE);

    assert_branches(
        &branches,
        &[
            (
                37.5,
                vec![
                    damage(SideTwo, DAMAGE),
                    change_lock(lock(1, DAMAGE), None),
                    remove(SideTwo, V::PARTIALLYTRAPPED),
                ],
            ),
            (
                62.5,
                vec![
                    damage(SideTwo, DAMAGE),
                    change_lock(lock(1, DAMAGE), lock(2, DAMAGE)),
                ],
            ),
        ],
    );
}

#[test]
fn the_trap_lasts_two_to_five_uses_with_the_odds_of_showdown() {
    let mut state = trapped_battle(1);
    let mut still_locked = 1.0;
    let mut odds = vec![];

    for _ in 0..4 {
        let branches = resolve(&mut state, TRAP, TACKLE);
        let ends: f32 = branches
            .iter()
            .filter(|branch| {
                branch
                    .instruction_list
                    .contains(&remove(SideTwo, V::PARTIALLYTRAPPED))
            })
            .map(|branch| branch.percentage / 100.0)
            .sum();
        odds.push(still_locked * ends);
        still_locked *= 1.0 - ends;
        if still_locked > 0.0 {
            apply_branch(&mut state, &branches, is_locked);
        } else {
            apply_branch(&mut state, &branches, |after| !is_locked(after));
        }
    }

    for (actual, expected) in odds.iter().zip([0.375, 0.375, 0.125, 0.125]) {
        assert!((actual - expected).abs() < 0.0001, "{:?}", odds);
    }
    assert_eq!(still_locked, 0.0);
    let (user_options, target_options) = state.get_all_options();
    assert!(user_options.contains(&AGILITY));
    assert!(target_options.contains(&TACKLE));
}

#[test]
fn normal_trapping_moves_hold_a_ghost_without_damage() {
    for (trapping_move, accuracy) in [(Choices::WRAP, 85.0), (Choices::BIND, 75.0)] {
        let mut state = battle(trapping_move);
        state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::POISON);
        state
            .side_two
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

        let branches = resolve(&mut state, TRAP, TACKLE);
        assert_branches(
            &branches,
            &[
                (100.0 - accuracy, vec![]),
                (
                    accuracy,
                    vec![
                        apply(SideTwo, V::PARTIALLYTRAPPED),
                        change_lock(None, lock(1, 0)),
                    ],
                ),
            ],
        );

        apply_branch(&mut state, &branches, is_locked);
        let branches = resolve(&mut state, TRAP, NONE);
        assert_branches(
            &branches,
            &[
                (
                    37.5,
                    vec![
                        change_lock(lock(1, 0), None),
                        remove(SideTwo, V::PARTIALLYTRAPPED),
                    ],
                ),
                (62.5, vec![change_lock(lock(1, 0), lock(2, 0))]),
            ],
        );
    }
}

#[test]
fn a_target_out_of_reach_is_not_trapped() {
    let mut state = battle(Choices::WRAP);
    state.side_two.get_active().types.0 = PokemonType::GHOST;
    state.side_two.volatile_statuses.insert(V::DIG);

    let branches = resolve(&mut state, TRAP, NONE);

    assert_branches(&branches, &[(100.0, vec![])]);
}

#[test]
fn a_new_target_needs_another_hit_and_another_pp() {
    let mut state = trapped_battle(3);
    state.side_one.get_active().moves.m0.pp = 5;
    let pp = Instruction::DecrementPP(DecrementPPInstruction {
        side_ref: SideOne,
        move_index: PokemonMoveIndex::M0,
        amount: 1,
    });
    let entry = vec![
        remove(SideTwo, V::PARTIALLYTRAPPED),
        change_lock(lock(3, DAMAGE), None),
        switch(SideTwo),
        pp,
    ];

    let branches = resolve(&mut state, TRAP, SWITCH);

    assert_eq!(branches.len(), 3);
    assert!((branches[0].percentage - 15.0).abs() < 0.001);
    assert_eq!(branches[0].instruction_list, entry);
    for branch in &branches[1..] {
        assert_eq!(branch.instruction_list[..4], entry);
        let [Instruction::Damage(hit), trap, start] = &branch.instruction_list[4..] else {
            panic!("{:?}", branch);
        };
        assert_eq!(trap, &apply(SideTwo, V::PARTIALLYTRAPPED));
        assert_eq!(start, &change_lock(None, lock(1, hit.damage_amount)));
    }
}

#[test]
fn a_new_target_after_the_last_pp_wraps_the_pp_to_63() {
    let mut state = trapped_battle(3);
    state.side_one.get_active().moves.m0.pp = 0;

    let branches = resolve(&mut state, TRAP, SWITCH);

    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        let reloaded = State::deserialize(&state.serialize());
        assert_eq!(reloaded.side_one.get_active_immutable().moves.m0.pp, 63);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 0);
    }
}

#[test]
fn a_user_that_leaves_holds_the_target_until_the_end_of_the_turn() {
    let mut state = trapped_battle(1);

    let branches = resolve(&mut state, SWITCH, TACKLE);

    assert_branches(
        &branches,
        &[(
            100.0,
            vec![
                change_lock(lock(1, DAMAGE), None),
                switch(SideOne),
                remove(SideTwo, V::PARTIALLYTRAPPED),
            ],
        )],
    );
}

#[test]
fn full_paralysis_and_confusion_break_the_lock() {
    let mut paralyzed = trapped_battle(1);
    paralyzed.side_one.get_active().status = PokemonStatus::PARALYZE;
    paralyzed.side_one.get_active().speed = 800;
    let mut confused = trapped_battle(1);
    confused.side_one.volatile_statuses.insert(V::CONFUSION);

    let paralyzed = resolve(&mut paralyzed, TRAP, TACKLE);
    let confused = resolve(&mut confused, TRAP, TACKLE);

    let broken = [
        change_lock(lock(1, DAMAGE), None),
        remove(SideTwo, V::PARTIALLYTRAPPED),
    ];
    assert!((paralyzed[0].percentage - 25.0).abs() < 0.001);
    assert_eq!(paralyzed[0].instruction_list, broken);
    assert!((confused[0].percentage - 50.0).abs() < 0.001);
    assert!(confused[0].instruction_list.ends_with(&broken));
}

#[test]
fn knocking_the_target_out_ends_the_lock() {
    let mut state = trapped_battle(1);
    state.side_two.get_active().hp = DAMAGE;

    let branches = resolve(&mut state, TRAP, NONE);

    assert_branches(
        &branches,
        &[(
            100.0,
            vec![damage(SideTwo, DAMAGE), change_lock(lock(1, DAMAGE), None)],
        )],
    );
}

#[test]
fn a_faint_from_residuals_ends_the_trap() {
    let mut target_faints = trapped_battle(1);
    target_faints.side_two.get_active().status = PokemonStatus::POISON;
    target_faints.side_two.get_active().hp = DAMAGE + 5;
    let mut user_faints = trapped_battle(1);
    user_faints.side_one.get_active().status = PokemonStatus::POISON;
    user_faints.side_one.get_active().hp = 5;

    for branch in resolve(&mut target_faints, TRAP, NONE) {
        target_faints.apply_instructions(&branch.instruction_list);
        assert_eq!(target_faints.side_two.get_active_immutable().hp, 0);
        assert!(target_faints
            .side_one
            .volatile_status_durations
            .partial_trap_lock
            .is_none());
        target_faints.reverse_instructions(&branch.instruction_list);
    }
    for branch in resolve(&mut user_faints, TRAP, NONE) {
        user_faints.apply_instructions(&branch.instruction_list);
        assert_eq!(user_faints.side_one.get_active_immutable().hp, 0);
        assert!(user_faints.side_two.volatile_statuses.is_empty());
        assert!(user_faints
            .side_one
            .volatile_status_durations
            .partial_trap_lock
            .is_none());
        user_faints.reverse_instructions(&branch.instruction_list);
    }
}

#[test]
fn a_target_that_cannot_act_still_takes_its_residual_damage() {
    let mut state = trapped_battle(4);
    state.side_two.get_active().status = PokemonStatus::POISON;

    let branches = resolve(&mut state, TRAP, NONE);

    assert_branches(
        &branches,
        &[(
            100.0,
            vec![
                damage(SideTwo, DAMAGE),
                change_lock(lock(4, DAMAGE), None),
                damage(SideTwo, 25),
                remove(SideTwo, V::PARTIALLYTRAPPED),
            ],
        )],
    );
}

fn recharging_battle(hyper_beam_pp: i8) -> State {
    let mut state = battle(Choices::WRAP);
    let foe = state.side_two.get_active();
    foe.id = PokemonName::SNORLAX;
    foe.speed = 100;
    foe.replace_move(PokemonMoveIndex::M1, Choices::HYPERBEAM);
    foe.moves.m1.pp = hyper_beam_pp;
    state.side_two.volatile_statuses.insert(V::MUSTRECHARGE);
    state
}

#[test]
fn a_trapping_move_that_hits_replaces_the_recharge_turn() {
    let mut state = recharging_battle(7);
    assert_eq!(state.get_all_options().1, vec![NONE]);

    let branches = resolve(&mut state, TRAP, NONE);
    apply_branch(&mut state, &branches, is_locked);

    assert!(!state.side_two.volatile_statuses.contains(&V::MUSTRECHARGE));
    assert_eq!(state.side_one.get_active_immutable().hp, 400);
    assert_eq!(state.side_two.get_active_immutable().moves.m1.pp, 7);
    assert_eq!(state.get_all_options().1, vec![NONE, SWITCH]);
}

#[test]
fn a_faster_trapping_move_that_misses_makes_the_foe_repeat_hyper_beam() {
    for (pp, spent, left) in [(7, 1, 6), (0, -63, 63)] {
        let mut state = recharging_battle(pp);
        let start = [
            remove(SideTwo, V::MUSTRECHARGE),
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: SideTwo,
                move_index: PokemonMoveIndex::M1,
                amount: spent,
            }),
        ];

        let branches = resolve(&mut state, TRAP, NONE);

        let misses: Vec<_> = branches
            .iter()
            .filter(|branch| branch.instruction_list.starts_with(&start))
            .collect();
        let total: f32 = misses.iter().map(|branch| branch.percentage).sum();
        assert!((total - 15.0).abs() < 0.001, "{:?}", branches);
        assert!((misses[0].percentage - 1.5).abs() < 0.001);
        assert_eq!(misses[0].instruction_list, start);
        for branch in &misses[1..] {
            assert!(matches!(
                branch.instruction_list[2..],
                [
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideOne,
                        ..
                    }),
                    ..
                ]
            ));
            state.apply_instructions(&branch.instruction_list);
            let user_survives = state.side_one.get_active_immutable().hp > 0;
            assert_eq!(
                state.side_two.volatile_statuses.contains(&V::MUSTRECHARGE),
                user_survives
            );
            assert_eq!(state.side_two.get_active_immutable().moves.m1.pp, left);
            state.reverse_instructions(&branch.instruction_list);
        }
    }
}

#[test]
fn a_slower_trapping_move_frees_the_foe_that_just_used_hyper_beam() {
    let mut state = recharging_battle(8);
    state.side_two.volatile_statuses.remove(&V::MUSTRECHARGE);
    state.side_two.get_active().speed = 300;
    state.side_one.get_active().defense = 400;

    let branches = resolve(&mut state, TRAP, AGILITY);

    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        assert!(!state.side_two.volatile_statuses.contains(&V::MUSTRECHARGE));
        assert!(state.side_one.get_active_immutable().hp > 0);
        assert_eq!(state.side_two.get_active_immutable().moves.m1.pp, 7);
        if !is_locked(&state) {
            assert!(state.get_all_options().1.contains(&AGILITY));
        }
        state.reverse_instructions(&branch.instruction_list);
    }
}

#[test]
fn a_locked_user_repeats_the_move_whatever_the_caller_sends() {
    for other_move in [Choices::HYPERBEAM, Choices::EXPLOSION, Choices::QUICKATTACK] {
        let mut state = trapped_battle(2);
        state
            .side_one
            .get_active()
            .replace_move(PokemonMoveIndex::M1, other_move);
        state.side_two.get_active().status = PokemonStatus::SLEEP;
        state.side_two.get_active().speed = 300;

        let expected = resolve(&mut state, TRAP, TACKLE);
        assert_eq!(resolve(&mut state, AGILITY, TACKLE), expected);
    }
}

#[test]
fn a_substitute_takes_the_damage_and_does_not_stop_the_trap() {
    let mut state = battle(Choices::WRAP);
    state.side_two.volatile_statuses.insert(V::SUBSTITUTE);
    state.side_two.substitute_health = 1;

    let branches = resolve(&mut state, TRAP, NONE);
    apply_branch(&mut state, &branches, is_locked);

    let stored = state.partial_trap_lock(&SideOne).unwrap().damage;
    assert!(stored > 1);
    assert_eq!(state.side_two.get_active_immutable().hp, 400);
    let branches = resolve(&mut state, TRAP, NONE);
    apply_branch(&mut state, &branches, |after| !is_locked(after));
    assert_eq!(state.side_two.get_active_immutable().hp, 400 - stored);
}

#[test]
fn a_charged_move_waits_until_the_trap_ends() {
    let mut state = trapped_battle(4);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SOLARBEAM);
    state.side_two.volatile_statuses.insert(V::SOLARBEAM);
    assert_eq!(state.get_all_options().1, vec![TACKLE]);

    let branches = resolve(&mut state, TRAP, TACKLE);
    apply_branch(&mut state, &branches, |after| !is_locked(after));

    assert!(state.side_two.volatile_statuses.contains(&V::SOLARBEAM));
    assert_eq!(state.get_all_options().1, vec![TACKLE]);
}

#[test]
fn state_text_keeps_the_lock_and_reads_older_texts() {
    let free = battle(Choices::WRAP);
    let trapped = trapped_battle(2);

    assert!(!free.serialize().contains(";p:"));
    let text = trapped.serialize();
    assert!(text.contains("=0;0;0;0;0;0;p:0:2:14="));
    let reloaded = State::deserialize(&text);
    assert_eq!(reloaded.partial_trap_lock(&SideOne), lock(2, DAMAGE));

    let older = State::deserialize(&text.replace(";p:0:2:14", ""));
    assert!(older.partial_trap_lock(&SideOne).is_none());
    assert_eq!(older.get_all_options().1, vec![NONE, SWITCH]);
}

#[test]
fn state_text_rejects_an_invalid_lock() {
    for suffix in [
        "4:1:5", "0:0:5", "0:5:5", "0:1:-1", "0:1", "0:1:5:6", "0:x:5",
    ] {
        let field = format!("0;0;0;0;0;0;p:{suffix}");
        assert!(VolatileStatusDurations::split_partial_trap_lock(&field).is_err());
    }
}

#[test]
fn searches_restore_a_trapped_battle() {
    let mut state = trapped_battle(1);
    let before = format!("{state:?}");
    let (one, two) = state.root_get_all_options();

    let scores = expectiminimax_search(
        &mut state,
        3,
        one.clone(),
        two.clone(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    assert_eq!(scores.len(), one.len() * two.len());
    assert_eq!(format!("{state:?}"), before);

    let result = perform_mcts(&mut state, one, two, Duration::from_secs(5), 500);
    assert!(result.iteration_count >= 500);
    assert_eq!(format!("{state:?}"), before);
}
