#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus as V};
use poke_engine::instruction::{
    ChangeItemInstruction, DisableMoveInstruction, EnableMoveInstruction, Instruction,
    StateInstructions,
};
use poke_engine::state::{
    pokemon_index_iter, Pokemon, PokemonMoveIndex, PokemonMoveIndex::*, SideReference,
    SideReference::SideOne as A, SideReference::SideTwo as B, State,
};

const ALL: [PokemonMoveIndex; 4] = [M0, M1, M2, M3];
const LOCKABLE: [PokemonMoveIndex; 3] = [M1, M2, M3];
const DISABLE_M1: i8 = 0x13;
const EMBARGO_TIMER: usize = 4;
const GEN4: bool = cfg!(feature = "gen4");

fn battle() -> State {
    let mut state = State::default();
    for (side, speed) in [(&mut state.side_one, 200), (&mut state.side_two, 100)] {
        for index in pokemon_index_iter() {
            let pokemon = &mut side.pokemon[index];
            pokemon.hp = 500;
            pokemon.maxhp = 500;
            pokemon.speed = speed;
            for (slot, id) in [
                (M0, Choices::SPLASH),
                (M1, Choices::TACKLE),
                (M2, Choices::POUND),
                (M3, Choices::WATERGUN),
            ] {
                pokemon.replace_move(slot, id);
            }
        }
    }
    state
}

fn lock(pokemon: &mut Pokemon, item: Items) {
    pokemon.item = item;
    for slot in LOCKABLE {
        pokemon.moves[&slot].disabled = true;
    }
}

fn usable(state: &State) -> [Vec<PokemonMoveIndex>; 2] {
    let (one, two) = state.get_all_options();
    [one, two].map(|options| {
        options
            .into_iter()
            .filter_map(|option| match option {
                MoveChoice::Move(index) => Some(index),
                _ => None,
            })
            .collect()
    })
}

fn apply_and_check_reversal(state: &mut State, branch: &StateInstructions) -> Vec<Instruction> {
    let before = format!("{state:?}");
    state.apply_instructions(&branch.instruction_list);
    state.reverse_instructions(&branch.instruction_list);
    assert_eq!(format!("{state:?}"), before);
    state.apply_instructions(&branch.instruction_list);
    branch
        .instruction_list
        .iter()
        .filter(|instruction| {
            matches!(
                instruction,
                Instruction::ChangeItem(_)
                    | Instruction::DisableMove(_)
                    | Instruction::EnableMove(_)
            )
        })
        .cloned()
        .collect()
}

fn turn(state: &mut State, one: PokemonMoveIndex, two: PokemonMoveIndex) -> Vec<Instruction> {
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(
        state,
        &MoveChoice::Move(one),
        &MoveChoice::Move(two),
        false,
    );
    assert_eq!(format!("{state:?}"), before);
    assert_eq!(branches.len(), 1);
    apply_and_check_reversal(state, &branches[0])
}

fn change(side_ref: SideReference, current_item: Items, new_item: Items) -> Instruction {
    Instruction::ChangeItem(ChangeItemInstruction {
        side_ref,
        current_item,
        new_item,
    })
}

fn disable(side_ref: SideReference) -> Vec<Instruction> {
    LOCKABLE
        .map(|move_index| {
            Instruction::DisableMove(DisableMoveInstruction {
                side_ref,
                move_index,
            })
        })
        .to_vec()
}

fn enable(side_ref: SideReference) -> Vec<Instruction> {
    LOCKABLE
        .map(|move_index| {
            Instruction::EnableMove(EnableMoveInstruction {
                side_ref,
                move_index,
            })
        })
        .to_vec()
}

#[test]
fn a_foe_that_takes_a_choice_item_frees_every_move() {
    let band = Items::CHOICEBAND;
    for taker in [
        Choices::KNOCKOFF,
        Choices::THIEF,
        Choices::TRICK,
        Choices::SWITCHEROO,
    ] {
        let mut state = battle();
        lock(state.side_one.get_active(), band);
        state.side_two.get_active().replace_move(M0, taker);

        let instructions = turn(&mut state, M0, M0);

        let mut expected = match taker {
            Choices::TRICK | Choices::SWITCHEROO => {
                vec![change(B, Items::NONE, band), change(A, band, Items::NONE)]
            }
            _ => vec![change(A, band, Items::NONE)],
        };
        expected.extend(enable(A));
        if taker == Choices::THIEF {
            expected.push(change(B, Items::NONE, band));
        }
        let receiver_locks = GEN4 && taker != Choices::KNOCKOFF;
        if receiver_locks {
            expected.extend(disable(B));
        }
        assert_eq!(instructions, expected, "{taker:?}");
        let receiver = if receiver_locks {
            vec![M0]
        } else {
            ALL.to_vec()
        };
        assert_eq!(usable(&state), [ALL.to_vec(), receiver], "{taker:?}");
    }
}

#[test]
fn giving_a_choice_item_away_with_trick_frees_the_user() {
    let scarf = Items::CHOICESCARF;
    for trick in [Choices::TRICK, Choices::SWITCHEROO] {
        let mut state = battle();
        state.side_one.get_active().item = scarf;
        state.side_one.get_active().replace_move(M0, trick);

        let instructions = turn(&mut state, M0, M0);

        let expected = [
            disable(A),
            vec![change(A, scarf, Items::NONE)],
            enable(A),
            vec![change(B, Items::NONE, scarf)],
            disable(B),
        ]
        .concat();
        assert_eq!(instructions, expected, "{trick:?}");
        assert_eq!(usable(&state), [ALL.to_vec(), vec![M0]], "{trick:?}");
    }
}

#[test]
fn a_second_choice_item_locks_the_move_used_after_it() {
    let mut state = battle();
    state.side_two.get_active().speed = 400;
    state.side_one.get_active().item = Items::CHOICESCARF;
    state.side_one.get_active().replace_move(M0, Choices::TRICK);
    lock(state.side_two.get_active(), Items::CHOICESPECS);

    turn(&mut state, M0, M0);

    if GEN4 {
        assert_eq!(usable(&state), [vec![M0], vec![M0]]);
        return;
    }
    assert_eq!(usable(&state), [ALL.to_vec(), ALL.to_vec()]);
    turn(&mut state, M1, M2);
    assert_eq!(usable(&state), [vec![M1], vec![M2]]);
}

#[cfg(feature = "gen4")]
#[test]
fn a_trick_called_by_sleep_talk_locks_sleep_talk() {
    let band = Items::CHOICEBAND;
    let mut state = battle();
    state.side_two.get_active().item = band;
    let sleeper = state.side_one.get_active();
    sleeper.status = poke_engine::state::PokemonStatus::SLEEP;
    sleeper.rest_turns = 2;
    for (slot, id) in [
        (M0, Choices::SLEEPTALK),
        (M1, Choices::TRICK),
        (M2, Choices::NONE),
        (M3, Choices::NONE),
    ] {
        sleeper.replace_move(slot, id);
    }

    let instructions = turn(&mut state, M0, M0);

    let expected = [
        vec![change(A, Items::NONE, band), change(B, band, Items::NONE)],
        disable(A),
    ]
    .concat();
    assert_eq!(instructions, expected);
    assert_eq!(usable(&state), [vec![M0], ALL.to_vec()]);
}

#[test]
fn trick_between_identical_choice_items_resets_both_locks() {
    let mut state = battle();
    state.side_two.get_active().speed = 400;
    state.side_one.get_active().replace_move(M0, Choices::TRICK);
    lock(state.side_one.get_active(), Items::CHOICEBAND);
    lock(state.side_two.get_active(), Items::CHOICEBAND);

    let instructions = turn(&mut state, M0, M0);

    let (expected, left) = if GEN4 {
        (vec![], vec![M0])
    } else {
        ([enable(A), enable(B)].concat(), ALL.to_vec())
    };
    assert_eq!(instructions, expected);
    assert_eq!(usable(&state), [left.clone(), left]);
}

#[test]
fn other_locks_survive_losing_the_choice_item() {
    let mut disabled = battle();
    lock(disabled.side_one.get_active(), Items::CHOICEBAND);
    disabled.side_one.volatile_statuses.insert(V::DISABLE);
    disabled.side_one.volatile_status_durations.timed[0] = DISABLE_M1;

    let mut rampaging = battle();
    rampaging
        .side_one
        .get_active()
        .replace_move(M0, Choices::OUTRAGE);
    lock(rampaging.side_one.get_active(), Items::CHOICEBAND);
    rampaging.side_one.volatile_statuses.insert(V::LOCKEDMOVE);

    let mut gorilla = battle();
    gorilla.side_one.get_active().ability = Abilities::GORILLATACTICS;
    lock(gorilla.side_one.get_active(), Items::CHOICEBAND);

    for (mut state, expected) in [
        (disabled, vec![M0, M2, M3]),
        (rampaging, vec![M0]),
        (gorilla, vec![M0]),
    ] {
        state
            .side_two
            .get_active()
            .replace_move(M0, Choices::KNOCKOFF);

        turn(&mut state, M0, M0);

        assert_eq!(state.side_one.get_active_immutable().item, Items::NONE);
        assert_eq!(usable(&state)[0], expected);
    }
}

#[test]
fn embargo_suspends_the_choice_lock_until_it_ends() {
    let mut state = battle();
    lock(state.side_one.get_active(), Items::CHOICEBAND);
    state.side_two.get_active().item = Items::CHOICESCARF;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.volatile_statuses.insert(V::EMBARGO);
        side.volatile_status_durations.timed[EMBARGO_TIMER] = 2;
    }

    assert_eq!(usable(&state), [ALL.to_vec(), ALL.to_vec()]);
    assert_eq!(turn(&mut state, M2, M1), vec![]);
    assert_eq!(usable(&state), [ALL.to_vec(), ALL.to_vec()]);
    assert_eq!(turn(&mut state, M1, M2), vec![]);
    assert_eq!(usable(&state), [vec![M0], ALL.to_vec()]);
}

#[test]
fn embargo_keeps_rampage_and_gorilla_tactics_locks() {
    let mut rampaging = battle();
    rampaging
        .side_one
        .get_active()
        .replace_move(M0, Choices::OUTRAGE);
    lock(rampaging.side_one.get_active(), Items::CHOICEBAND);
    rampaging.side_one.volatile_statuses.insert(V::LOCKEDMOVE);

    let mut gorilla = battle();
    gorilla.side_one.get_active().ability = Abilities::GORILLATACTICS;
    lock(gorilla.side_one.get_active(), Items::CHOICEBAND);

    for mut state in [rampaging, gorilla] {
        state.side_one.volatile_statuses.insert(V::EMBARGO);
        state.side_one.volatile_status_durations.timed[EMBARGO_TIMER] = 2;

        assert_eq!(usable(&state)[0], vec![M0]);
    }
}

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    use poke_engine::decision::{
        generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
        SideAction,
    };
    use poke_engine::state::{ActiveSlot, PokemonIndex::*};

    fn doubles_battle() -> State {
        let mut state = battle();
        for (side, speeds) in [
            (&mut state.side_one, [160, 140]),
            (&mut state.side_two, [120, 100]),
        ] {
            side.slot_b = Some(ActiveSlot {
                active_index: P1,
                ..ActiveSlot::default()
            });
            side.pokemon[P0].speed = speeds[0];
            side.pokemon[P1].speed = speeds[1];
        }
        state
    }

    fn select(state: &State, side: SideReference, text: &str) -> SideAction {
        let (one, two) = root_get_all_side_options(state);
        let (options, side) = match side {
            A => (one, &state.side_one),
            B => (two, &state.side_two),
        };
        options
            .into_iter()
            .find(|action| side_action_to_string(action, side).eq_ignore_ascii_case(text))
            .unwrap_or_else(|| panic!("{} is not legal", text))
    }

    fn usable_in_slot(state: &State, side: SideReference, slot: usize) -> Vec<PokemonMoveIndex> {
        let (one, two) = root_get_all_side_options(state);
        let options = match side {
            A => one,
            B => two,
        };
        ALL.iter()
            .copied()
            .filter(|index| {
                options
                    .iter()
                    .any(|action| action[slot].choice == MoveChoice::Move(*index))
            })
            .collect()
    }

    fn play(state: &mut State, one: &str, two: &str) -> Vec<Instruction> {
        state.validate().unwrap();
        let (one, two) = (select(state, A, one), select(state, B, two));
        let before = format!("{state:?}");
        let branches = generate_instructions_from_side_actions(state, &one, &two, false);
        assert_eq!(format!("{state:?}"), before);
        assert_eq!(branches.len(), 1);
        let instructions = apply_and_check_reversal(state, &branches[0]);
        state.validate().unwrap();
        instructions
    }

    #[test]
    fn flinging_a_choice_item_frees_every_move() {
        let band = Items::CHOICEBAND;
        let mut state = doubles_battle();
        state.side_one.pokemon[P0].item = band;
        state.side_one.pokemon[P0].replace_move(M0, Choices::FLING);

        let instructions = play(&mut state, "fling,0;splash", "splash;splash");

        let expected = [disable(A), vec![change(A, band, Items::NONE)], enable(A)].concat();
        assert_eq!(instructions, expected);
        assert_eq!(usable_in_slot(&state, A, 0), ALL);
    }

    #[test]
    fn a_trick_on_the_partner_frees_the_user() {
        let mut state = doubles_battle();
        state.side_one.pokemon[P0].item = Items::CHOICEBAND;
        state.side_one.pokemon[P0].replace_move(M0, Choices::TRICK);

        play(&mut state, "trick,-2;splash", "splash;splash");

        assert_eq!(state.side_one.pokemon[P1].item, Items::CHOICEBAND);
        assert_eq!(usable_in_slot(&state, A, 0), ALL);
        assert_eq!(usable_in_slot(&state, A, 1), [M0]);
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn bestowing_a_choice_item_frees_every_move() {
        let mut state = doubles_battle();
        state.side_one.pokemon[P0].item = Items::CHOICEBAND;
        state.side_one.pokemon[P0].replace_move(M0, Choices::BESTOW);

        play(&mut state, "bestow,0;splash", "splash;splash");

        assert_eq!(state.side_two.pokemon[P0].item, Items::CHOICEBAND);
        assert_eq!(usable_in_slot(&state, A, 0), ALL);
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    #[test]
    fn magician_and_symbiosis_free_the_holder_they_take_from() {
        let mut magician = doubles_battle();
        magician.side_one.pokemon[P0].ability = Abilities::MAGICIAN;
        lock(&mut magician.side_two.pokemon[P0], Items::CHOICEBAND);

        play(&mut magician, "tackle,0;splash", "splash;splash");

        assert_eq!(magician.side_one.pokemon[P0].item, Items::CHOICEBAND);
        assert_eq!(usable_in_slot(&magician, B, 0), ALL);

        let mut symbiosis = doubles_battle();
        symbiosis.side_one.pokemon[P0].item = Items::NORMALGEM;
        symbiosis.side_one.pokemon[P1].ability = Abilities::SYMBIOSIS;
        lock(&mut symbiosis.side_one.pokemon[P1], Items::CHOICEBAND);

        play(&mut symbiosis, "tackle,0;splash", "splash;splash");

        assert_eq!(symbiosis.side_one.pokemon[P0].item, Items::CHOICEBAND);
        assert_eq!(usable_in_slot(&symbiosis, A, 1), ALL);
    }

    #[test]
    fn embargo_suspends_the_choice_lock_of_a_slot() {
        let mut state = doubles_battle();
        lock(&mut state.side_one.pokemon[P0], Items::CHOICEBAND);
        state.side_one.volatile_statuses.insert(V::EMBARGO);
        state.side_one.volatile_status_durations.timed[EMBARGO_TIMER] = 1;

        assert_eq!(usable_in_slot(&state, A, 0), ALL);
        assert_eq!(play(&mut state, "pound,0;splash", "splash;splash"), vec![]);
        assert_eq!(usable_in_slot(&state, A, 0), [M0]);
    }
}
