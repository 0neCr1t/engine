#[cfg(feature = "champions")]
mod champions {
    use poke_engine::choices::{Choices, MOVES};
    use poke_engine::engine::choice_effects::modify_choice;
    use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
    use poke_engine::engine::state::MoveChoice;
    use poke_engine::instruction::{Instruction, StateInstructions};
    use poke_engine::state::{PokemonIndex, PokemonMoveIndex, SideReference, State};

    fn singles_damage(attack: Choices) -> Vec<(f32, Vec<i16>)> {
        let mut state = State::default();
        state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, attack);
        state.side_two.pokemon[PokemonIndex::P0]
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        generate_instructions_from_move_pair(
            &mut state,
            &MoveChoice::Move(PokemonMoveIndex::M0),
            &MoveChoice::Move(PokemonMoveIndex::M0),
            true,
        )
        .iter()
        .map(|branch: &StateInstructions| {
            let damage = branch
                .instruction_list
                .iter()
                .filter_map(|instruction| match instruction {
                    Instruction::Damage(hit) if hit.side_ref == SideReference::SideTwo => {
                        Some(hit.damage_amount)
                    }
                    _ => None,
                })
                .collect();
            (branch.percentage, damage)
        })
        .collect()
    }

    // Champions doubles move data (Showdown 7aa073f data/mods/champions/moves.ts) must not reach a
    // singles state: these numbers hold in both the `champions` and `champions,doubles` builds.
    #[test]
    fn champions_doubles_move_data_leaves_singles_states_unchanged() {
        let state = State::default();
        for (attack, base_power, accuracy) in [
            (Choices::MAKEITRAIN, 95.0, 100.0),
            (Choices::CRABHAMMER, 95.0, 90.0),
        ] {
            let mut choice = MOVES[&attack].clone();
            modify_choice(
                &state,
                &mut choice,
                &MOVES[&Choices::SPLASH],
                &SideReference::SideOne,
            );
            assert_eq!((choice.base_power, choice.accuracy), (base_power, accuracy));
        }
        for (attack, expected) in [
            (
                Choices::MAKEITRAIN,
                vec![(95.83333, vec![74]), (4.166667, vec![100])],
            ),
            (
                Choices::CRABHAMMER,
                vec![(10.0, vec![]), (78.75, vec![74]), (11.25, vec![100])],
            ),
        ] {
            let actual = singles_damage(attack);
            assert_eq!(actual.len(), expected.len());
            for ((pct, damage), (expected_pct, expected_damage)) in actual.iter().zip(expected) {
                assert!(
                    (pct - expected_pct).abs() < 1e-3,
                    "{:?} {:?}",
                    attack,
                    actual
                );
                assert_eq!(*damage, expected_damage);
            }
        }
    }
}

#[cfg(feature = "doubles")]
mod doubles {
    use poke_engine::choices::Choices;
    use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::engine::evaluate::evaluate;
    use poke_engine::engine::items::Items;
    use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
    use poke_engine::instruction::{Instruction, StateInstructions};
    use poke_engine::search::expectiminimax_search;
    use poke_engine::state::{
        pokemon_index_iter, ActiveSlot, PokemonIndex, PokemonMoveIndex, PokemonType, SideReference,
        State,
    };
    use std::sync::{Arc, Mutex};
    use PokemonIndex::{P0, P1, P2};
    use PokemonMoveIndex::M0;
    use SideReference::{SideOne as A, SideTwo as B};

    const PASS: SlotChoice = SlotChoice::NONE;

    fn action(target: SlotTarget) -> SlotChoice {
        SlotChoice {
            choice: MoveChoice::Move(M0),
            target,
        }
    }

    fn battle() -> State {
        let mut state = State::default();
        for (side, speeds) in [
            (&mut state.side_one, [160, 140, 80]),
            (&mut state.side_two, [120, 100, 60]),
        ] {
            side.slot_b = Some(ActiveSlot {
                active_index: P1,
                ..ActiveSlot::default()
            });
            for index in pokemon_index_iter() {
                side.pokemon[index].hp = 0;
            }
            for (index, speed) in [(P0, speeds[0]), (P1, speeds[1]), (P2, speeds[2])] {
                let mon = &mut side.pokemon[index];
                mon.level = 50;
                mon.maxhp = 200;
                mon.hp = 200;
                mon.speed = speed;
                mon.ability = Abilities::NONE;
                mon.item = Items::NONE;
                mon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
                mon.base_types = mon.types;
                mon.replace_move(M0, Choices::SPLASH);
            }
        }
        state
    }

    fn set_move(state: &mut State, side: SideReference, index: PokemonIndex, attack: Choices) {
        state.get_side(&side).pokemon[index].replace_move(M0, attack);
    }

    fn simulate(state: &State, a: SideAction, b: SideAction) -> Vec<(StateInstructions, State)> {
        state.validate().unwrap();
        let mut work = state.clone();
        let before = format!("{work:?}");
        let out = generate_instructions_from_side_actions(&mut work, &a, &b, false);
        assert_eq!(before, format!("{work:?}"));
        let mass: f32 = out.iter().map(|ins| ins.percentage).sum();
        assert!((mass - 100.0).abs() < 1e-3, "probability mass {}", mass);
        out.into_iter()
            .map(|ins| {
                work.apply_instructions(&ins.instruction_list);
                let after = work.clone();
                after.validate().unwrap();
                work.reverse_instructions(&ins.instruction_list);
                assert_eq!(before, format!("{work:?}"));
                (ins, after)
            })
            .collect()
    }

    fn damage_to(ins: &StateInstructions, side: SideReference) -> Vec<i16> {
        ins.instruction_list
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::Damage(hit) if hit.side_ref == side => Some(hit.damage_amount),
                _ => None,
            })
            .collect()
    }

    // Showdown 7aa073f sim/battle.ts:2677-2681: search and MCTS stop on battle_is_over() != 0,
    // which is set whenever battle_has_ended(), including the gen4 double KO draw.
    #[test]
    fn double_ko_is_terminal_for_search_in_every_generation() {
        let mut state = battle();
        for side in [&mut state.side_one, &mut state.side_two] {
            for index in pokemon_index_iter() {
                side.pokemon[index].hp = 0;
            }
        }
        assert!(state.battle_has_ended());
        assert_ne!(state.battle_is_over(), 0.0);
        let scores = expectiminimax_search(
            &mut state,
            3,
            vec![[PASS, PASS]],
            vec![[PASS, PASS]],
            false,
            &Arc::new(Mutex::new(true)),
        );
        assert_eq!(
            scores,
            vec![200.0 * state.battle_is_over() + evaluate(&state)]
        );
    }

    // Showdown 7aa073f data/moves.ts:4959-4967
    #[cfg(any(
        feature = "gen8",
        feature = "gen9",
        feature = "terastallization",
        feature = "champions",
        feature = "bss"
    ))]
    #[test]
    fn expanding_force_spreads_only_for_a_grounded_user_in_psychic_terrain() {
        use poke_engine::engine::state::Terrain;
        let mut state = battle();
        state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
        state.terrain.turns_remaining = 5;
        set_move(&mut state, A, P0, Choices::EXPANDINGFORCE);
        for (flying, hits) in [(false, 2), (true, 1)] {
            if flying {
                state.side_one.pokemon[P0].types = (PokemonType::FLYING, PokemonType::TYPELESS);
            }
            for (ins, _) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
                assert_eq!(damage_to(&ins, B).len(), hits);
            }
        }
    }

    // Showdown 7aa073f data/moves.ts:8589-8590
    #[test]
    fn helping_hand_succeeds_on_an_ally_that_just_switched_in() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::HELPINGHAND);
        let switch = SlotChoice {
            choice: MoveChoice::Switch(P2),
            target: SlotTarget::None,
        };
        for (ins, _) in simulate(&state, [action(SlotTarget::Own(1)), switch], [PASS, PASS]) {
            assert!(ins.instruction_list.iter().any(|instruction| matches!(
                instruction,
                Instruction::ApplyVolatileStatus(v)
                    if v.volatile_status == PokemonVolatileStatus::HELPINGHAND
            )));
        }
    }

    // Showdown 7aa073f data/moves.ts:17710-17760: the swapped Intimidate starts in a full turn
    #[test]
    fn skill_swap_on_an_ally_starts_the_new_abilities_in_a_full_turn() {
        let mut state = battle();
        state.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
        state.side_one.pokemon[P1].ability = Abilities::LEVITATE;
        set_move(&mut state, A, P0, Choices::SKILLSWAP);
        let out = simulate(&state, [action(SlotTarget::Own(1)), PASS], [PASS, PASS]);
        assert_eq!(out.len(), 1);
        let after = &out[0].1;
        assert_eq!(after.side_one.pokemon[P1].ability, Abilities::INTIMIDATE);
        assert_eq!(after.side_two.attack_boost, -1);
        assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    }

    // Showdown 7aa073f data/moves.ts:13247-13262, data/abilities.ts:4437-4443
    #[test]
    fn perish_song_reads_effective_soundproof_and_misses_semi_invulnerable_targets() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::PERISHSONG);
        state.side_one.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
        state.side_two.pokemon[P0].ability = Abilities::SOUNDPROOF;
        state
            .side_two
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::FLY);
        let perish = |volatiles: &poke_engine::state::VolatileStatusBitset| {
            [
                PokemonVolatileStatus::PERISH4,
                PokemonVolatileStatus::PERISH3,
            ]
            .iter()
            .any(|v| volatiles.contains(v))
        };
        for (_, after) in simulate(&state, [action(SlotTarget::None), PASS], [PASS, PASS]) {
            assert!(perish(&after.side_one.volatile_statuses));
            assert!(perish(&after.side_two.volatile_statuses));
            assert!(!perish(
                &after.side_two.slot_b.as_ref().unwrap().volatile_statuses
            ));
        }
    }

    // Showdown 7aa073f data/moves.ts:15506-15524, sim/battle-queue.ts:282
    #[test]
    fn round_promotes_the_queued_round_and_doubles_its_power() {
        let mut state = battle();
        state.side_one.pokemon[P1].speed = 50;
        set_move(&mut state, A, P0, Choices::ROUND);
        set_move(&mut state, A, P1, Choices::ROUND);
        set_move(&mut state, B, P0, Choices::SWORDSDANCE);
        for (ins, _) in simulate(
            &state,
            [action(SlotTarget::Foe(1)), action(SlotTarget::Foe(1))],
            [action(SlotTarget::None), PASS],
        ) {
            let damage = damage_to(&ins, B);
            assert_eq!(damage.len(), 2);
            assert!(damage[1] > damage[0] * 3 / 2, "{:?}", damage);
            let last_hit = ins
                .instruction_list
                .iter()
                .rposition(|i| matches!(i, Instruction::Damage(d) if d.side_ref == B))
                .unwrap();
            let dance = ins
                .instruction_list
                .iter()
                .position(|i| matches!(i, Instruction::Boost(b) if b.side_ref == B))
                .unwrap();
            assert!(last_hit < dance);
        }
    }

    // Showdown 7aa073f data/mods/gen4/moves.ts:446-449
    #[test]
    fn fake_out_priority_is_plus_one_only_in_gen4() {
        let mut state = battle();
        state.side_one.pokemon[P0].speed = 10;
        set_move(&mut state, A, P0, Choices::FAKEOUT);
        set_move(&mut state, B, P0, Choices::QUICKATTACK);
        for (ins, _) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), PASS],
            [action(SlotTarget::Foe(1)), PASS],
        ) {
            let first = ins
                .instruction_list
                .iter()
                .find_map(|i| match i {
                    Instruction::Damage(d) => Some(d.side_ref),
                    _ => None,
                })
                .unwrap();
            assert_eq!(first, if cfg!(feature = "gen4") { A } else { B });
        }
    }

    // Showdown 7aa073f data/items.ts:5015-5024, sim/battle-queue.ts:249
    #[test]
    fn quick_claw_moves_its_holder_first_a_fifth_of_the_time() {
        let mut state = battle();
        state.side_one.pokemon[P1].speed = 50;
        state.side_one.pokemon[P1].item = Items::QUICKCLAW;
        set_move(&mut state, A, P1, Choices::SWORDSDANCE);
        set_move(&mut state, B, P0, Choices::SWORDSDANCE);
        let first_mass: f32 = simulate(
            &state,
            [PASS, action(SlotTarget::None)],
            [action(SlotTarget::None), PASS],
        )
        .iter()
        .filter(|(ins, _)| {
            ins.instruction_list.iter().find_map(|i| match i {
                Instruction::Boost(b) => Some(b.side_ref),
                _ => None,
            }) == Some(A)
        })
        .map(|(ins, _)| ins.percentage)
        .sum();
        assert!((first_mass - 20.0).abs() < 1e-3, "{}", first_mass);
    }

    // Showdown 7aa073f data/moves.ts:15211 (Rage Powder), data/items.ts:5484-5498
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    #[test]
    fn safety_goggles_ignore_rage_powder_and_block_powder_moves() {
        let mut state = battle();
        state.side_one.pokemon[P0].item = Items::SAFETYGOGGLES;
        set_move(&mut state, A, P0, Choices::TACKLE);
        set_move(&mut state, B, P1, Choices::RAGEPOWDER);
        for (ins, _) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, action(SlotTarget::None)],
        ) {
            let after = {
                let mut s = state.clone();
                s.apply_instructions(&ins.instruction_list);
                s
            };
            assert!(after.side_two.pokemon[P0].hp < 200);
            assert_eq!(after.side_two.pokemon[P1].hp, 200);
        }

        let mut spore = battle();
        spore.side_two.pokemon[P0].item = Items::SAFETYGOGGLES;
        set_move(&mut spore, A, P0, Choices::SPORE);
        for (_, after) in simulate(&spore, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(
                after.side_two.pokemon[P0].status,
                poke_engine::state::PokemonStatus::NONE
            );
        }
    }

    // Showdown 7aa073f data/items.ts:1692-1716 (Eject Button), 5172-5200 (Red Card)
    #[cfg(not(feature = "gen4"))]
    #[test]
    fn eject_button_and_red_card_act_after_the_hit() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::TACKLE);
        state.side_two.pokemon[P0].item = Items::EJECTBUTTON;
        for (ins, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            assert!(ins
                .instruction_list
                .iter()
                .any(|i| matches!(i, Instruction::ToggleSideTwoForceSwitch)));
        }

        state.side_two.pokemon[P0].item = Items::REDCARD;
        for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            assert_eq!(after.side_one.active_index, P2);
        }
    }

    // Showdown 7aa073f data/moves.ts:10579-10605: Lunar Dance leaves Healing Wish in its slot
    #[test]
    fn lunar_dance_faints_the_user_and_heals_its_slot() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::LUNARDANCE);
        for (_, after) in simulate(&state, [action(SlotTarget::None), PASS], [PASS, PASS]) {
            assert_eq!(after.side_one.pokemon[P0].hp, 0);
            assert!(after.side_one.doubles_effects.healing_wish[0]);
        }
    }
}
