#![cfg(not(any(feature = "gen1", feature = "gen2")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus as V};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeVolatileStatusDurationInstruction, Instruction,
    RemoveVolatileStatusInstruction,
};
#[cfg(not(feature = "gen3"))]
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    LastUsedMove, PokemonIndex::P1, PokemonMoveIndex::*, PokemonStatus, PokemonType, SideReference,
    State,
};

const USER: SideReference = SideReference::SideOne;
const RAMPAGE: Choices = if cfg!(feature = "gen3") {
    Choices::THRASH
} else {
    Choices::OUTRAGE
};
const MOVE: MoveChoice = MoveChoice::Move(M0);
const ALL_MOVES: [MoveChoice; 4] = [
    MOVE,
    MoveChoice::Move(M1),
    MoveChoice::Move(M2),
    MoveChoice::Move(M3),
];

fn battle(move_id: Choices, opponent_move: Choices) -> State {
    let mut state = State::default();
    let user = state.side_one.get_active();
    user.speed = 200;
    for (index, id) in [
        (M0, move_id),
        (M1, Choices::SPLASH),
        (M2, Choices::TACKLE),
        (M3, Choices::REST),
    ] {
        user.replace_move(index, id);
        user.moves[&index].pp = 16;
    }
    let foe = state.side_two.get_active();
    foe.hp = 900;
    foe.maxhp = 900;
    foe.replace_move(M0, opponent_move);
    foe.moves[&M0].pp = 16;
    state
}

fn play(state: &mut State, move_choice: &MoveChoice, expected: &[Instruction], hit: Option<bool>) {
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(state, move_choice, &MOVE, false);
    assert_eq!(format!("{state:?}"), before);
    let mut matching = None;
    for branch in branches {
        let target_hp = state.side_two.get_active_immutable().hp;
        state.apply_instructions(&branch.instruction_list);
        let dealt_damage = state.side_two.get_active_immutable().hp < target_hp;
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
        if hit.is_none_or(|hit| dealt_damage == hit) && matching.is_none() {
            matching = Some(branch.instruction_list);
        }
    }
    let instructions = matching.unwrap();
    let actual = instructions
        .iter()
        .filter(|instruction| match instruction {
            Instruction::ApplyVolatileStatus(change) => {
                matches!(change.volatile_status, V::LOCKEDMOVE | V::CONFUSION)
            }
            Instruction::RemoveVolatileStatus(change) => change.volatile_status == V::LOCKEDMOVE,
            Instruction::ChangeVolatileStatusDuration(change) => {
                change.volatile_status == V::LOCKEDMOVE
            }
            _ => false,
        })
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    state.apply_instructions(&instructions);
}

fn start_rampage(state: &mut State) {
    play(
        state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
}

fn outcomes(state: &mut State) -> Vec<(Vec<Instruction>, State)> {
    let before = format!("{state:?}");
    generate_instructions_from_move_pair(state, &MOVE, &MOVE, false)
        .into_iter()
        .map(|branch| {
            state.apply_instructions(&branch.instruction_list);
            let after = state.clone();
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(format!("{state:?}"), before);
            (branch.instruction_list, after)
        })
        .collect()
}

fn disabled(state: &State) -> [bool; 4] {
    let moves = &state.side_one.get_active_immutable().moves;
    [
        moves.m0.disabled,
        moves.m1.disabled,
        moves.m2.disabled,
        moves.m3.disabled,
    ]
}

fn duration(amount: i8) -> Instruction {
    Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
        side_ref: USER,
        volatile_status: V::LOCKEDMOVE,
        amount,
    })
}

fn apply(volatile_status: V) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: USER,
        volatile_status,
    })
}

fn unlock() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: USER,
        volatile_status: V::LOCKEDMOVE,
    })
}

fn assert_moves(state: &State, expected: &[MoveChoice], can_switch: bool) {
    let (options, _) = state.root_get_all_options();
    assert_eq!(
        options
            .iter()
            .filter(|choice| matches!(choice, MoveChoice::Move(_)))
            .cloned()
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(options.contains(&MoveChoice::Switch(P1)), can_switch);
}

#[test]
fn rampage_fatigue_restores_options_and_preserves_choice_band() {
    for (item, ability) in [
        (Items::NONE, Abilities::NONE),
        (Items::CHOICEBAND, Abilities::NONE),
        (Items::NONE, Abilities::OWNTEMPO),
    ] {
        let mut state = battle(RAMPAGE, Choices::SPLASH);
        state.side_one.get_active().item = item;
        state.side_one.get_active().ability = ability;
        play(
            &mut state,
            &MOVE,
            &[apply(V::LOCKEDMOVE), duration(1)],
            Some(true),
        );
        assert_moves(&state, &[MOVE], false);
        play(&mut state, &MOVE, &[duration(1)], Some(true));
        let mut expected = vec![duration(-2), unlock()];
        if ability != Abilities::OWNTEMPO {
            expected.push(apply(V::CONFUSION));
        }
        play(&mut state, &MOVE, &expected, Some(true));
        assert_moves(
            &state,
            if item == Items::CHOICEBAND {
                &ALL_MOVES[..1]
            } else {
                &ALL_MOVES
            },
            true,
        );
        assert_eq!(
            state.side_one.get_active_immutable().moves.m1.disabled,
            item == Items::CHOICEBAND
        );
    }
}

#[cfg(not(feature = "gen3"))]
#[test]
fn fatigue_uses_lum_berry_in_singles() {
    use poke_engine::instruction::ChangeItemInstruction;

    for item in [Items::LUMBERRY, Items::NONE] {
        let mut state = battle(Choices::PETALDANCE, Choices::AMNESIA);
        state.side_one.get_active().item = item;
        start_rampage(&mut state);
        play(&mut state, &MOVE, &[duration(1)], Some(true));

        for (instructions, after) in outcomes(&mut state) {
            let mut expected = vec![duration(-2), unlock(), apply(V::CONFUSION)];
            if item == Items::LUMBERRY {
                expected.push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: USER,
                        volatile_status: V::CONFUSION,
                    },
                ));
                expected.push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: USER,
                    current_item: Items::LUMBERRY,
                    new_item: Items::NONE,
                }));
            }
            let fatigue_start = instructions.iter().position(|i| *i == expected[0]).unwrap();
            assert_eq!(
                &instructions[fatigue_start..fatigue_start + expected.len()],
                expected.as_slice(),
            );
            let foe_boost = instructions
                .iter()
                .position(|i| matches!(i, Instruction::Boost(boost) if boost.side_ref != USER))
                .unwrap();
            assert_eq!(fatigue_start < foe_boost, !cfg!(feature = "gen4"));
            assert_eq!(after.side_one.get_active_immutable().item, Items::NONE);
            assert_eq!(
                after.side_one.volatile_statuses.contains(&V::CONFUSION),
                item == Items::NONE
            );
        }
    }
}

#[test]
fn rampage_failed_first_use_and_interrupted_second_use() {
    for (move_id, foe_type, foe_move) in [
        (RAMPAGE, PokemonType::NORMAL, Choices::PROTECT),
        (Choices::THRASH, PokemonType::GHOST, Choices::SPLASH),
        #[cfg(not(any(feature = "gen3", feature = "gen4", feature = "gen5")))]
        (Choices::OUTRAGE, PokemonType::FAIRY, Choices::SPLASH),
    ] {
        let mut state = battle(move_id, foe_move);
        state.side_two.get_active().types.0 = foe_type;
        play(&mut state, &MOVE, &[], Some(false));
        assert_moves(&state, &ALL_MOVES, true);
    }

    for (status, opponent_move) in [
        (PokemonStatus::PARALYZE, Choices::SPLASH),
        (PokemonStatus::NONE, Choices::PROTECT),
    ] {
        let mut state = battle(RAMPAGE, Choices::SPLASH);
        play(
            &mut state,
            &MOVE,
            &[apply(V::LOCKEDMOVE), duration(1)],
            Some(true),
        );
        state.side_one.get_active().status = status;
        state.side_two.get_active().replace_move(M0, opponent_move);
        let retains_lock =
            status == PokemonStatus::NONE && cfg!(any(feature = "gen3", feature = "gen4"));
        let expected = if retains_lock {
            vec![duration(1)]
        } else {
            vec![duration(-1), unlock()]
        };
        play(&mut state, &MOVE, &expected, Some(false));
        assert_eq!(
            state.side_one.volatile_statuses.contains(&V::LOCKEDMOVE),
            retains_lock
        );
    }
}

#[test]
fn sleep_talk_and_yawn_clear_rampage_without_fatigue() {
    for move_id in [
        RAMPAGE,
        #[cfg(not(any(
            feature = "gen3",
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )))]
        Choices::RAGINGFURY,
    ] {
        let mut state = battle(Choices::SLEEPTALK, Choices::SPLASH);
        let user = state.side_one.get_active();
        user.status = PokemonStatus::SLEEP;
        user.rest_turns = 2;
        user.replace_move(M1, move_id);
        user.replace_move(M2, Choices::NONE);
        user.replace_move(M3, Choices::NONE);
        user.moves.m2.pp = 0;
        user.moves.m3.pp = 0;
        play(
            &mut state,
            &MOVE,
            &[apply(V::LOCKEDMOVE), unlock()],
            Some(true),
        );
        assert_moves(&state, &[MOVE, MoveChoice::Move(M1)], true);
    }

    let mut state = battle(RAMPAGE, Choices::YAWN);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state
        .side_two
        .get_active()
        .replace_move(M0, Choices::SPLASH);
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(true));
    assert_eq!(
        state.side_one.get_active_immutable().status,
        PokemonStatus::SLEEP
    );
    assert_moves(&state, &ALL_MOVES, true);
    play(&mut state, &MoveChoice::Move(M1), &[], None);
    assert!(!state.side_one.volatile_statuses.contains(&V::CONFUSION));
}

#[test]
fn the_lock_follows_the_rampage_move_that_was_used() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    let user = state.side_one.get_active();
    user.replace_move(M2, Choices::PETALDANCE);
    user.moves.m2.pp = 16;
    let petal_dance = MoveChoice::Move(M2);
    play(
        &mut state,
        &petal_dance,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    assert_moves(&state, &[petal_dance], false);
}

#[test]
fn locked_turns_spend_no_pp() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    state.side_one.get_active().moves.m0.pp = 1;
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    assert_moves(&state, &[MOVE], false);
    play(&mut state, &MOVE, &[duration(1)], Some(true));
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 0);
}

#[test]
fn a_locked_side_keeps_its_move_after_a_slow_pivot() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state.side_one.slow_uturn_move = true;
    assert_eq!(state.root_get_all_options().0, vec![MOVE]);
}

#[test]
fn a_locked_user_that_cannot_hit_ends_the_rampage() {
    let mut state = battle(Choices::THRASH, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state.side_two.get_active().types.0 = PokemonType::GHOST;
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(false));

    let mut state = battle(RAMPAGE, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state.side_one.volatile_statuses.insert(V::TRUANT);
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(false));

    let mut state = battle(RAMPAGE, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    play(&mut state, &MOVE, &[duration(1)], Some(true));
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    play(
        &mut state,
        &MOVE,
        &[duration(-2), unlock(), apply(V::CONFUSION)],
        Some(false),
    );

    let mut state = battle(RAMPAGE, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state.side_one.volatile_statuses.insert(V::CONFUSION);
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(false));

    let mut state = battle(RAMPAGE, Choices::SPLASH);
    play(
        &mut state,
        &MOVE,
        &[apply(V::LOCKEDMOVE), duration(1)],
        Some(true),
    );
    state.side_two.get_active().ability = Abilities::WONDERGUARD;
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(false));
}

#[test]
fn a_rampage_called_by_sleep_talk_keeps_sleep_talk_as_the_last_move() {
    let mut state = battle(Choices::SLEEPTALK, Choices::SPLASH);
    state.use_last_used_move = true;
    let user = state.side_one.get_active();
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 2;
    user.replace_move(M1, RAMPAGE);
    user.replace_move(M2, Choices::PETALDANCE);
    user.replace_move(M3, Choices::NONE);
    for branch in generate_instructions_from_move_pair(&mut state, &MOVE, &MOVE, false) {
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(state.side_one.last_used_move, LastUsedMove::Move(M0));
        state.reverse_instructions(&branch.instruction_list);
    }
}

#[cfg(not(feature = "gen3"))]
#[test]
fn a_forme_that_absorbs_the_hit_keeps_the_rampage() {
    for (move_id, forme, ability) in [
        (
            Choices::PETALDANCE,
            PokemonName::MIMIKYU,
            Abilities::DISGUISE,
        ),
        (Choices::OUTRAGE, PokemonName::EISCUE, Abilities::ICEFACE),
    ] {
        let mut state = battle(move_id, Choices::SPLASH);
        state.side_two.get_active().ability = ability;
        for expected in [
            vec![apply(V::LOCKEDMOVE), duration(1)],
            vec![duration(1)],
            vec![duration(-2), unlock(), apply(V::CONFUSION)],
        ] {
            state.side_two.get_active().id = forme;
            play(&mut state, &MOVE, &expected, None);
            assert_ne!(state.side_two.get_active_immutable().id, forme);
        }
    }
}

#[test]
fn losing_the_choice_item_during_a_rampage_leaves_no_disabled_move() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    state.side_one.get_active().item = Items::CHOICEBAND;
    start_rampage(&mut state);
    state
        .side_two
        .get_active()
        .replace_move(M0, Choices::KNOCKOFF);
    play(&mut state, &MOVE, &[duration(1)], Some(true));
    assert_eq!(state.side_one.get_active_immutable().item, Items::NONE);
    assert_eq!(disabled(&state), [false; 4]);
    assert_moves(&state, &[MOVE], false);
}

#[cfg(not(any(feature = "gen3", feature = "gen4")))]
#[test]
fn a_traded_choice_item_keeps_no_old_lock_when_the_rampage_stops() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    state.side_one.get_active().item = Items::CHOICEBAND;
    start_rampage(&mut state);
    let foe = state.side_two.get_active();
    foe.speed = 400;
    foe.item = Items::CHOICESCARF;
    foe.replace_move(M0, Choices::TRICK);
    state.side_one.volatile_statuses.insert(V::TRUANT);
    play(&mut state, &MOVE, &[duration(-1), unlock()], Some(false));
    assert_eq!(
        state.side_one.get_active_immutable().item,
        Items::CHOICESCARF
    );
    assert_eq!(disabled(&state), [false; 4]);
    assert_moves(&state, &ALL_MOVES, true);
}

#[test]
fn fatigue_still_confuses_a_user_paralyzed_after_its_confusion_ends() {
    let mut state = battle(RAMPAGE, Choices::SPLASH);
    start_rampage(&mut state);
    play(&mut state, &MOVE, &[duration(1)], Some(true));
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state.side_one.volatile_statuses.insert(V::CONFUSION);
    state.side_one.volatile_status_durations.confusion = 1;
    for (_, after) in outcomes(&mut state) {
        assert!(!after.side_one.volatile_statuses.contains(&V::LOCKEDMOVE));
        assert!(after.side_one.volatile_statuses.contains(&V::CONFUSION));
    }
}

#[test]
fn a_loafing_user_is_judged_after_the_foe_moved() {
    for (foe_move, hp, confusions) in [(Choices::CONFUSERAY, 100, 1), (Choices::POUND, 1, 0)] {
        let mut state = battle(RAMPAGE, Choices::SPLASH);
        start_rampage(&mut state);
        play(&mut state, &MOVE, &[duration(1)], Some(true));
        let foe = state.side_two.get_active();
        foe.speed = 400;
        foe.replace_move(M0, foe_move);
        state.side_one.get_active().hp = hp;
        state.side_one.volatile_statuses.insert(V::TRUANT);
        for (instructions, _) in outcomes(&mut state) {
            assert_eq!(
                instructions
                    .iter()
                    .filter(|instruction| **instruction == apply(V::CONFUSION))
                    .count(),
                confusions,
                "{foe_move:?}"
            );
        }
    }
}
