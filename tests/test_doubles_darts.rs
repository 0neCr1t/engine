#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
#[cfg(not(feature = "gen4"))]
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::instruction::{DamageInstruction, Instruction, StateInstructions};
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, PokemonIndex, PokemonMoveIndex, PokemonType, SideReference,
    State,
};

use PokemonIndex::{P0, P1, P2, P3};
use PokemonMoveIndex::M0;
use SideReference::{SideOne as A, SideTwo as B};

const PASS: SlotChoice = SlotChoice::NONE;

const fn aim(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(M0),
        target,
    }
}

fn battle(reserves: &[PokemonIndex]) -> State {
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
        for (index, speed) in IntoIterator::into_iter([(P0, speeds[0]), (P1, speeds[1])])
            .chain(reserves.iter().map(|index| (*index, 50)))
        {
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

fn simulate(state: &mut State, a: SideAction, b: SideAction) -> Vec<StateInstructions> {
    state.validate().unwrap();
    let before = format!("{state:?}");
    let out = generate_instructions_from_side_actions(state, &a, &b, false);
    assert_eq!(before, format!("{state:?}"));
    let mass = out.iter().map(|ins| ins.percentage as f64).sum::<f64>();
    assert!((mass - 100.0).abs() < 0.001, "probability mass {}", mass);
    for branch in &out {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
    out
}

// Damage per (side, slot) in instruction order, following the focus swaps.
fn hits(branch: &StateInstructions) -> Vec<(SideReference, usize, i16)> {
    let mut focus = [0; 2];
    let mut out = Vec::new();
    for instruction in &branch.instruction_list {
        match instruction {
            Instruction::SwapSlots(side) => focus[usize::from(*side == B)] ^= 1,
            Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount,
            }) => out.push((
                *side_ref,
                focus[usize::from(*side_ref == B)],
                *damage_amount,
            )),
            _ => {}
        }
    }
    out
}

fn foe_actives(state: &State, branch: &StateInstructions) -> (PokemonIndex, PokemonIndex) {
    let mut after = state.clone();
    after.apply_instructions(&branch.instruction_list);
    (
        after.side_two.active_index,
        after.side_two.slot_b.as_ref().unwrap().active_index,
    )
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
mod dragon_darts {
    use super::*;

    fn mass_where(out: &[StateInstructions], f: impl Fn(&[usize]) -> bool) -> f32 {
        out.iter()
            .filter(|branch| {
                let slots = hits(branch)
                    .iter()
                    .filter(|(side, _, _)| *side == B)
                    .map(|(_, slot, _)| *slot)
                    .collect::<Vec<_>>();
                f(&slots)
            })
            .map(|branch| branch.percentage)
            .sum()
    }

    fn darts(state: &mut State, target: SlotTarget, foes: SideAction) -> Vec<StateInstructions> {
        set_move(state, A, P0, Choices::DRAGONDARTS);
        simulate(state, [aim(target), PASS], foes)
    }

    // Showdown 7aa073f sim/pokemon.ts:778-788, sim/battle-actions.ts:617,959-1013, data/moves.ts:4124.
    #[test]
    fn dragon_darts_hits_each_foe_once_without_the_spread_modifier() {
        let mut state = battle(&[]);
        let out = darts(&mut state, SlotTarget::Foe(0), [PASS, PASS]);
        state.side_two.pokemon[P1].hp = 0;
        let lone = darts(&mut state, SlotTarget::Foe(0), [PASS, PASS]);
        assert_eq!(out.len(), lone.len());
        for (split, lone) in out.iter().zip(&lone) {
            let (split, lone) = (hits(split), hits(lone));
            assert_eq!(
                split.iter().map(|(s, p, _)| (*s, *p)).collect::<Vec<_>>(),
                vec![(B, 0), (B, 1)]
            );
            assert_eq!(split[0].2, lone[0].2);
            assert_eq!(split[1].2, lone[0].2);
        }
    }

    // Showdown 7aa073f sim/battle-actions.ts:959-1013: the first dart faints its target, the
    // second still goes to the partner.
    #[test]
    fn dragon_darts_second_hit_reaches_the_partner_after_a_ko() {
        let mut state = battle(&[]);
        state.side_two.pokemon[P0].hp = 1;
        let out = darts(&mut state, SlotTarget::Foe(0), [PASS, PASS]);
        for branch in &out {
            let hits = hits(branch);
            assert_eq!(hits.len(), 2);
            assert_eq!(hits[0], (B, 0, 1));
            assert_eq!((hits[1].0, hits[1].1), (B, 1));
        }
    }

    // Showdown 7aa073f sim/battle-actions.ts:673,721-729 (type immunity) and
    // sim/battle-actions.ts:687-707 (semi-invulnerability): both darts go to the other foe.
    #[test]
    fn dragon_darts_skips_an_immune_or_semi_invulnerable_target() {
        for fly in [false, true] {
            let mut state = battle(&[]);
            if fly {
                state
                    .side_two
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::FLY);
            } else {
                let fairy = &mut state.side_two.pokemon[P0];
                fairy.types = (PokemonType::FAIRY, PokemonType::TYPELESS);
                fairy.base_types = fairy.types;
            }
            let out = darts(&mut state, SlotTarget::Foe(0), [PASS, PASS]);
            assert!((mass_where(&out, |slots| slots == [1, 1]) - 100.0).abs() < 0.001);
        }
    }

    // Showdown 7aa073f data/moves.ts:13988-13995 and sim/battle-actions.ts:673.
    #[test]
    fn dragon_darts_against_protect_hits_the_unprotected_foe_twice() {
        let mut state = battle(&[]);
        set_move(&mut state, B, P0, Choices::PROTECT);
        let out = darts(
            &mut state,
            SlotTarget::Foe(0),
            [aim(SlotTarget::None), PASS],
        );
        assert!((mass_where(&out, |slots| slots == [1, 1]) - 100.0).abs() < 0.001);

        let out = darts(
            &mut state,
            SlotTarget::Foe(1),
            [aim(SlotTarget::None), PASS],
        );
        assert!((mass_where(&out, |slots| slots == [1, 1]) - 100.0).abs() < 0.001);
    }

    // Showdown 7aa073f sim/battle-actions.ts:756-818: a dart that misses its target leaves both
    // hits to the other foe.
    #[test]
    fn dragon_darts_miss_on_one_foe_sends_both_hits_to_the_other() {
        let mut state = battle(&[]);
        state.side_two.evasion_boost = 1;
        let out = darts(&mut state, SlotTarget::Foe(0), [PASS, PASS]);
        assert!((mass_where(&out, |slots| slots == [0, 1]) - 75.0).abs() < 0.001);
        assert!((mass_where(&out, |slots| slots == [1, 1]) - 25.0).abs() < 0.001);
    }

    // Showdown 7aa073f sim/pokemon.ts:778-783: one live foe, or the user's ally as the target.
    #[test]
    fn dragon_darts_hits_a_lone_target_twice() {
        let mut state = battle(&[]);
        state.side_two.pokemon[P1].hp = 0;
        let out = darts(&mut state, SlotTarget::Foe(1), [PASS, PASS]);
        assert!((mass_where(&out, |slots| slots == [0, 0]) - 100.0).abs() < 0.001);

        let mut state = battle(&[]);
        let out = darts(&mut state, SlotTarget::Own(1), [PASS, PASS]);
        for branch in &out {
            let slots = hits(branch)
                .iter()
                .map(|(side, slot, _)| (*side, *slot))
                .collect::<Vec<_>>();
            assert_eq!(slots, vec![(A, 1), (A, 1)]);
        }
    }

    // Showdown 7aa073f data/moves.ts:6068-6072 (Follow Me cancels the split) and
    // data/moves.ts:17791-17795 (Spotlight keeps it).
    #[test]
    fn dragon_darts_follows_follow_me_but_splits_from_a_spotlight() {
        let mut state = battle(&[]);
        set_move(&mut state, B, P1, Choices::FOLLOWME);
        let out = darts(
            &mut state,
            SlotTarget::Foe(0),
            [PASS, aim(SlotTarget::None)],
        );
        assert!((mass_where(&out, |slots| slots == [1, 1]) - 100.0).abs() < 0.001);

        let mut state = battle(&[]);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SPOTLIGHT);
        let out = darts(&mut state, SlotTarget::Foe(1), [PASS, PASS]);
        assert!((mass_where(&out, |slots| slots == [0, 1]) - 100.0).abs() < 0.001);
    }
}

// Showdown 7aa073f sim/battle-actions.ts:1413-1428, sim/battle.ts:2884-2887 and
// sim/battle-actions.ts:216-217 (dragIn picks a random switchable reserve).
#[test]
fn dragon_tail_replaces_the_hit_slot_with_either_reserve() {
    let mut state = battle(&[P2, P3]);
    set_move(&mut state, A, P0, Choices::DRAGONTAIL);
    let out = simulate(&mut state, [aim(SlotTarget::Foe(1)), PASS], [PASS, PASS]);
    let accuracy = 90.0;
    let mut replaced = [0.0; 4];
    for branch in &out {
        let (slot0, slot1) = foe_actives(&state, branch);
        assert_eq!(slot0, P0);
        replaced[slot1 as usize] += branch.percentage;
        if slot1 != P1 {
            assert_eq!(hits(branch)[0].1, 1);
        }
    }
    assert!((replaced[P1 as usize] - (100.0 - accuracy)).abs() < 0.001);
    assert!((replaced[P2 as usize] - accuracy / 2.0).abs() < 0.001);
    assert!((replaced[P3 as usize] - accuracy / 2.0).abs() < 0.001);
}

// Showdown 7aa073f data/abilities.ts:4704-4708 (Suction Cups) and data/moves.ts:9636-9639
// (Ingrain) block the drag; the hit itself still lands.
#[test]
fn dragon_tail_does_not_drag_suction_cups_or_ingrain() {
    for ingrain in [false, true] {
        let mut state = battle(&[P2, P3]);
        set_move(&mut state, A, P0, Choices::DRAGONTAIL);
        if ingrain {
            state
                .side_two
                .slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::INGRAIN);
        } else {
            state.side_two.pokemon[P1].ability = Abilities::SUCTIONCUPS;
        }
        let out = simulate(&mut state, [aim(SlotTarget::Foe(1)), PASS], [PASS, PASS]);
        for branch in &out {
            assert_eq!(foe_actives(&state, branch), (P0, P1));
        }
        assert!(out.iter().any(|branch| !hits(branch).is_empty()));
    }
}

// Showdown 7aa073f data/moves.ts:15162-15176 and sim/battle-actions.ts:1413-1428: Roar
// drags only the chosen slot.
#[test]
fn roar_drags_the_chosen_foe_slot() {
    for slot in [0, 1] {
        let mut state = battle(&[P2, P3]);
        set_move(&mut state, A, P0, Choices::ROAR);
        let out = simulate(&mut state, [aim(SlotTarget::Foe(slot)), PASS], [PASS, PASS]);
        assert_eq!(out.len(), 2);
        for branch in &out {
            assert!((branch.percentage - 50.0).abs() < 0.001);
            let actives = foe_actives(&state, branch);
            let (dragged, kept) = if slot == 0 {
                (actives.0, actives.1)
            } else {
                (actives.1, actives.0)
            };
            assert!(matches!(dragged, P2 | P3));
            assert_eq!(kept, if slot == 0 { P1 } else { P0 });
        }
    }
}

#[test]
fn ingrain_blocks_drags_in_every_target_slot_and_the_holder_still_acts() {
    for drag_move in [Choices::DRAGONTAIL, Choices::ROAR] {
        for target in [SlotTarget::Foe(0), SlotTarget::Foe(1), SlotTarget::Own(1)] {
            for ingrain in [false, true] {
                let mut state = battle(&[P2, P3]);
                set_move(&mut state, A, P0, drag_move);
                set_move(&mut state, B, P1, Choices::TRICKROOM);
                let holder = match target {
                    SlotTarget::Foe(0) => &mut state.side_two.volatile_statuses,
                    SlotTarget::Foe(_) => {
                        &mut state.side_two.slot_b.as_mut().unwrap().volatile_statuses
                    }
                    _ => &mut state.side_one.slot_b.as_mut().unwrap().volatile_statuses,
                };
                if ingrain {
                    holder.insert(PokemonVolatileStatus::INGRAIN);
                }
                let out = simulate(
                    &mut state,
                    [aim(target), PASS],
                    [PASS, aim(SlotTarget::None)],
                );
                let dragged = out.iter().any(|branch| {
                    branch
                        .instruction_list
                        .iter()
                        .any(|ins| matches!(ins, Instruction::Switch(_)))
                });
                assert_eq!(dragged, !ingrain, "{drag_move:?} {target:?}");
                if ingrain {
                    for branch in &out {
                        state.apply_instructions(&branch.instruction_list);
                        assert!(state.trick_room.active, "{:?} {:?}", drag_move, target);
                        state.reverse_instructions(&branch.instruction_list);
                    }
                }
            }
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn ingrain_leaves_the_holders_red_card_active_and_blocks_a_red_card_drag() {
    for attacker_rooted in [false, true] {
        let mut state = battle(&[P2, P3]);
        set_move(&mut state, A, P0, Choices::DRAGONTAIL);
        state.side_two.pokemon[P0].item = Items::REDCARD;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::INGRAIN);
        if attacker_rooted {
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::INGRAIN);
        }
        let out = simulate(&mut state, [aim(SlotTarget::Foe(0)), PASS], [PASS, PASS]);
        let mut landed = 0;
        for branch in &out {
            let hit = !hits(branch).is_empty();
            landed += i32::from(hit);
            state.apply_instructions(&branch.instruction_list);
            assert_eq!(state.side_two.active_index, P0);
            assert_eq!(state.side_two.pokemon[P0].item == Items::NONE, hit);
            assert_eq!(state.side_one.active_index != P0, hit && !attacker_rooted);
            state.reverse_instructions(&branch.instruction_list);
        }
        assert!(landed > 0);
    }
}
