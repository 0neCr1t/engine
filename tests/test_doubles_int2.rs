#[cfg(feature = "champions")]
mod champions {
    use poke_engine::choices::Choices;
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

    #[test]
    fn champions_shared_move_data_applies_to_singles() {
        for (attack, expected) in [
            (
                Choices::MAKEITRAIN,
                vec![(5.0, vec![]), (79.66146, vec![92]), (15.338541, vec![100])],
            ),
            (
                Choices::CRABHAMMER,
                vec![(5.0, vec![]), (83.125, vec![79]), (11.875, vec![100])],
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

    #[test]
    fn drain_punch_heals_from_damage_to_substitute() {
        let mut state = battle();
        state.side_one.pokemon[P0].hp = 100;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_two.substitute_health = 21;
        set_move(&mut state, A, P0, Choices::DRAINPUNCH);

        let branches = simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]);
        assert!(!branches.is_empty());
        for (_, after) in branches {
            assert_eq!(after.side_one.pokemon[P0].hp, 111);
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
            assert_eq!(after.side_two.substitute_health, 0);
        }

        let mut spread = battle();
        spread.side_one.pokemon[P0].hp = 50;
        spread
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        spread.side_two.substitute_health = 21;
        spread.side_two.pokemon[P1].types = (PokemonType::FIRE, PokemonType::TYPELESS);
        set_move(&mut spread, A, P0, Choices::MATCHAGOTCHA);

        let branches = simulate(&spread, [action(SlotTarget::None), PASS], [PASS, PASS]);
        assert!(!branches.is_empty());
        let mut saw_hit_both = false;
        for (_, after) in branches {
            let sub_broken = after.side_two.substitute_health == 0;
            let foe_b_damage = 200 - after.side_two.pokemon[P1].hp;
            if sub_broken && foe_b_damage > 0 {
                saw_hit_both = true;
                let hp_heal = if cfg!(feature = "gen4") {
                    (f32::from(foe_b_damage) * 0.5).floor() as i16
                } else {
                    (f32::from(foe_b_damage) * 0.5).round() as i16
                };
                assert_eq!(after.side_one.pokemon[P0].hp, 50 + 11 + hp_heal);
            }
        }
        assert!(saw_hit_both);

        let mut ooze = state.clone();
        ooze.side_two.pokemon[P0].ability = Abilities::LIQUIDOOZE;
        for (_, after) in simulate(&ooze, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_one.pokemon[P0].hp, 89);
        }

        let mut ooze_suppressed = ooze.clone();
        ooze_suppressed.side_two.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
        for (_, after) in simulate(
            &ooze_suppressed,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
        ) {
            assert_eq!(after.side_one.pokemon[P0].hp, 111);
        }

        let mut recoil = state.clone();
        set_move(&mut recoil, A, P0, Choices::DOUBLEEDGE);
        for (_, after) in simulate(&recoil, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_one.pokemon[P0].hp, 93);
        }

        let mut shell_bell = state.clone();
        shell_bell.side_one.pokemon[P0].item = Items::SHELLBELL;
        set_move(&mut shell_bell, A, P0, Choices::TACKLE);
        for (_, after) in simulate(
            &shell_bell,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
        ) {
            assert_eq!(after.side_one.pokemon[P0].hp, 100);
        }
    }

    #[test]
    fn scrappy_and_minds_eye_hit_ghosts_in_doubles() {
        for ability in [Abilities::SCRAPPY, Abilities::MINDSEYE] {
            for attack in [Choices::FACADE, Choices::FAKEOUT, Choices::DRAINPUNCH] {
                let mut state = battle();
                state.side_one.pokemon[P0].ability = ability;
                state.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::POISON);
                set_move(&mut state, A, P0, attack);
                let branches = simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]);
                assert!(!branches.is_empty());
                for (_, after) in branches {
                    assert!(
                        after.side_two.pokemon[P0].hp < 200,
                        "{:?} {:?} should damage Ghost/Poison",
                        ability,
                        attack
                    );
                }
            }

            let mut spread = battle();
            spread.side_one.pokemon[P0].ability = ability;
            spread.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::POISON);
            spread.side_two.pokemon[P1].types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            set_move(&mut spread, A, P0, Choices::HYPERVOICE);
            let branches = simulate(&spread, [action(SlotTarget::None), PASS], [PASS, PASS]);
            assert!(!branches.is_empty());
            for (_, after) in branches {
                assert!(after.side_two.pokemon[P0].hp < 200);
                assert!(after.side_two.pokemon[P1].hp < 200);
            }
        }

        for attack in [
            Choices::FACADE,
            Choices::FAKEOUT,
            Choices::DRAINPUNCH,
            Choices::HYPERVOICE,
        ] {
            let mut state = battle();
            state.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::POISON);
            set_move(&mut state, A, P0, attack);
            let target = if attack == Choices::HYPERVOICE {
                SlotTarget::None
            } else {
                SlotTarget::Foe(0)
            };
            let branches = simulate(&state, [action(target), PASS], [PASS, PASS]);
            assert!(!branches.is_empty());
            for (_, after) in branches {
                assert_eq!(after.side_two.pokemon[P0].hp, 200);
            }
        }

        let mut suppressed = battle();
        suppressed.side_one.pokemon[P0].ability = Abilities::SCRAPPY;
        suppressed.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::POISON);
        suppressed.side_two.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
        set_move(&mut suppressed, A, P0, Choices::FACADE);
        for (_, after) in simulate(
            &suppressed,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
        ) {
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
        }

        #[cfg(any(
            feature = "gen9",
            feature = "terastallization",
            feature = "champions",
            feature = "bss"
        ))]
        {
            let mut shielded = suppressed.clone();
            shielded.side_one.pokemon[P0].item = Items::ABILITYSHIELD;
            for (_, after) in simulate(&shielded, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS])
            {
                assert!(after.side_two.pokemon[P0].hp < 200);
            }
        }

        #[cfg(not(any(feature = "gen4", feature = "gen5")))]
        for (types, activates) in [
            ((PokemonType::GHOST, PokemonType::ICE), true),
            ((PokemonType::GHOST, PokemonType::TYPELESS), false),
        ] {
            let mut policy = battle();
            policy.side_one.pokemon[P0].ability = Abilities::SCRAPPY;
            policy.side_two.pokemon[P0].types = types;
            policy.side_two.pokemon[P0].item = Items::WEAKNESSPOLICY;
            set_move(&mut policy, A, P0, Choices::DRAINPUNCH);
            for (_, after) in simulate(&policy, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
                assert!(after.side_two.pokemon[P0].hp < 200);
                assert_eq!(
                    after.side_two.pokemon[P0].item == Items::NONE,
                    activates && after.side_two.pokemon[P0].hp > 0
                );
            }
        }

        let mut slot_one = battle();
        slot_one.side_one.pokemon[P1].ability = Abilities::SCRAPPY;
        slot_one.side_two.pokemon[P1].types = (PokemonType::GHOST, PokemonType::POISON);
        set_move(&mut slot_one, A, P1, Choices::DRAINPUNCH);
        for (_, after) in simulate(&slot_one, [PASS, action(SlotTarget::Foe(1))], [PASS, PASS]) {
            assert!(after.side_two.pokemon[P1].hp < 200);
        }

        #[cfg(feature = "terastallization")]
        {
            let mut tera = battle();
            tera.side_one.pokemon[P0].ability = Abilities::MINDSEYE;
            tera.side_two.pokemon[P0].terastallized = true;
            tera.side_two.pokemon[P0].tera_type = PokemonType::GHOST;
            set_move(&mut tera, A, P0, Choices::FACADE);
            for (_, after) in simulate(&tera, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
                assert!(after.side_two.pokemon[P0].hp < 200);
            }
        }
    }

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
            vec![10_300.0 * state.battle_is_over() + 0.01 * evaluate(&state)]
        );
    }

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

    #[test]
    fn leech_seed_bypasses_powder_protection_but_not_grass() {
        for (ability, item, types, hit) in [
            (
                Abilities::OVERCOAT,
                Items::NONE,
                (PokemonType::BUG, PokemonType::STEEL),
                90.0,
            ),
            (
                Abilities::OVERCOAT,
                Items::NONE,
                (PokemonType::GRASS, PokemonType::TYPELESS),
                0.0,
            ),
            #[cfg(not(any(feature = "gen4", feature = "gen5")))]
            (
                Abilities::NONE,
                Items::SAFETYGOGGLES,
                (PokemonType::NORMAL, PokemonType::TYPELESS),
                90.0,
            ),
        ] {
            let mut state = battle();
            let target = &mut state.side_two.pokemon[P0];
            target.ability = ability;
            target.item = item;
            target.types = types;
            set_move(&mut state, A, P0, Choices::LEECHSEED);
            state.side_one.pokemon[P0].item = Items::BLUNDERPOLICY;

            let branches = simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]);
            assert!(
                hit > 0.0
                    || branches
                        .iter()
                        .all(|(_, after)| after.side_one.pokemon[P0].item == Items::BLUNDERPOLICY)
            );
            let mass: f32 = branches
                .iter()
                .filter(|(_, after)| {
                    after
                        .side_two
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::LEECHSEED)
                })
                .map(|(branch, _)| branch.percentage)
                .sum();
            assert!(
                (mass - hit).abs() < 1e-3,
                "{:?} {:?} {:?}: {}",
                ability,
                item,
                types,
                mass
            );
        }
    }

    #[cfg(any(feature = "gen9", feature = "champions"))]
    #[test]
    fn armor_cannon_lowers_only_the_users_defenses_against_either_side() {
        for target in [SlotTarget::Foe(0), SlotTarget::Own(1)] {
            let mut state = battle();
            set_move(&mut state, A, P0, Choices::ARMORCANNON);

            let branches = simulate(&state, [action(target), PASS], [PASS, PASS]);
            assert!(!branches.is_empty());
            for (_, mut after) in branches {
                assert_eq!(after.side_one.defense_boost, -1);
                assert_eq!(after.side_one.special_defense_boost, -1);
                assert_eq!(after.side_two.defense_boost, 0);
                assert_eq!(after.side_two.special_defense_boost, 0);
                after.side_one.swap_slots();
                assert_eq!(after.side_one.defense_boost, 0);
                assert_eq!(after.side_one.special_defense_boost, 0);
            }
        }
    }

    #[cfg(any(feature = "gen9", feature = "champions"))]
    #[test]
    fn armor_cannon_keeps_the_users_defenses_when_it_is_blocked_or_misses() {
        let shield = action(SlotTarget::None);
        for (guard_side, guard_index, a, b) in [
            (B, P0, [action(SlotTarget::Foe(0)), PASS], [shield, PASS]),
            (A, P1, [action(SlotTarget::Own(1)), shield], [PASS, PASS]),
        ] {
            let mut state = battle();
            set_move(&mut state, A, P0, Choices::ARMORCANNON);
            set_move(&mut state, guard_side, guard_index, Choices::PROTECT);
            for (_, after) in simulate(&state, a, b) {
                assert_eq!(after.side_one.defense_boost, 0);
                assert_eq!(after.side_one.special_defense_boost, 0);
            }

            state.side_one.accuracy_boost = -1;
            let mut missed = 0.0;
            for (ins, after) in simulate(&state, [a[0], PASS], [PASS, PASS]) {
                let hit = !damage_to(&ins, guard_side).is_empty();
                let drop = if hit { -1 } else { 0 };
                assert_eq!(after.side_one.defense_boost, drop);
                assert_eq!(after.side_one.special_defense_boost, drop);
                if !hit {
                    missed += ins.percentage;
                }
            }
            assert!((missed - 25.0f32).abs() < 1e-3, "{}", missed);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    #[test]
    fn spore_and_sleep_powder_stay_blocked_by_overcoat_and_safety_goggles() {
        for attack in [Choices::SPORE, Choices::SLEEPPOWDER] {
            for (ability, item) in [
                (Abilities::OVERCOAT, Items::NONE),
                (Abilities::NONE, Items::SAFETYGOGGLES),
            ] {
                let mut state = battle();
                state.side_two.pokemon[P0].ability = ability;
                state.side_two.pokemon[P0].item = item;
                set_move(&mut state, A, P0, attack);

                for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS])
                {
                    assert_eq!(
                        after.side_two.pokemon[P0].status,
                        poke_engine::state::PokemonStatus::NONE
                    );
                }
            }
        }
    }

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

    #[test]
    fn lunar_dance_faints_the_user_and_heals_its_slot() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::LUNARDANCE);
        for (_, after) in simulate(&state, [action(SlotTarget::None), PASS], [PASS, PASS]) {
            assert_eq!(after.side_one.pokemon[P0].hp, 0);
            assert!(after.side_one.doubles_effects.lunar_dance[0]);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
    fn force_switch_at(state: &State, side: SideReference, slot: usize) -> bool {
        let side = match side {
            A => &state.side_one,
            B => &state.side_two,
        };
        if slot == 0 {
            side.force_switch
        } else {
            side.slot_b.as_ref().unwrap().force_switch
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
    #[test]
    fn eject_pack_switches_after_own_and_spread_drops_but_not_parting_shot() {
        let mut state = battle();
        state.side_one.pokemon[P0].item = Items::EJECTPACK;
        set_move(&mut state, A, P0, Choices::CLOSECOMBAT);
        set_move(&mut state, B, P0, Choices::TACKLE);
        let out = simulate(
            &state,
            [action(SlotTarget::Foe(1)), PASS],
            [action(SlotTarget::Foe(0)), PASS],
        );
        for (ins, after) in out {
            assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
            assert!(force_switch_at(&after, A, 0));
            let drop = ins
                .instruction_list
                .iter()
                .position(|i| matches!(i, Instruction::Boost(b) if b.side_ref == A && b.amount < 0))
                .unwrap();
            let eject = ins
                .instruction_list
                .iter()
                .position(|i| matches!(i, Instruction::ToggleSideOneForceSwitch))
                .unwrap();
            assert!(drop < eject);
            assert!(
                damage_to(&ins, A).is_empty(),
                "the switch precedes the slower foe"
            );
        }

        let mut state = battle();
        state.side_one.pokemon[P1].item = Items::EJECTPACK;
        state.side_two.pokemon[P1].item = Items::EJECTPACK;
        set_move(&mut state, B, P0, Choices::BULLDOZE);
        for (_, after) in simulate(&state, [PASS, PASS], [action(SlotTarget::None), PASS]) {
            assert_eq!(after.side_one.pokemon[P1].item, Items::NONE);
            assert!(force_switch_at(&after, A, 1));
            assert_eq!(after.side_two.pokemon[P1].item, Items::EJECTPACK);
            assert!(!force_switch_at(&after, B, 1));
        }

        let mut state = battle();
        state.side_two.pokemon[P0].item = Items::EJECTPACK;
        set_move(&mut state, A, P0, Choices::PARTINGSHOT);
        for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.attack_boost, -1);
            assert_eq!(after.side_two.pokemon[P0].item, Items::EJECTPACK);
            assert!(!force_switch_at(&after, B, 0));
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
    #[test]
    fn eject_pack_reacts_to_intimidate_on_switch_and_replacement() {
        use poke_engine::decision::get_all_side_options;
        let mut state = battle();
        state.side_one.pokemon[P2].ability = Abilities::INTIMIDATE;
        state.side_two.pokemon[P0].item = Items::EJECTPACK;
        let switch = SlotChoice {
            choice: MoveChoice::Switch(P2),
            target: SlotTarget::None,
        };
        for (_, after) in simulate(&state, [PASS, switch], [PASS, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            assert!(force_switch_at(&after, B, 0));
            assert!(!force_switch_at(&after, B, 1));
        }

        state.side_one.pokemon[P0].hp = 0;
        let (options, _) = get_all_side_options(&state);
        assert_eq!(options.len(), 1);
        for (_, after) in simulate(&state, options[0], [PASS, PASS]) {
            assert_eq!(after.side_one.active_index, P2);
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            assert!(force_switch_at(&after, B, 0));
        }
    }

    #[cfg(any(feature = "gen9", feature = "champions"))]
    #[test]
    fn eject_pack_switches_after_a_residual_syrup_bomb_drop() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::SYRUPBOMB);
        let mut syruped = simulate(&state, [action(SlotTarget::Foe(1)), PASS], [PASS, PASS])
            .into_iter()
            .map(|(_, after)| after)
            .find(|after| {
                after
                    .side_two
                    .slot_b
                    .as_ref()
                    .unwrap()
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SYRUPBOMB)
            })
            .unwrap();
        syruped.side_two.pokemon[P1].item = Items::EJECTPACK;
        for (ins, after) in simulate(&syruped, [PASS, PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, -2);
            assert_eq!(after.side_two.pokemon[P1].item, Items::NONE);
            assert!(force_switch_at(&after, B, 1));
            assert!(ins
                .instruction_list
                .iter()
                .any(|i| matches!(i, Instruction::ToggleSideTwoForceSwitch)));
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn taunt_counter_follows_its_pokemon_through_ally_switch_and_switches() {
        let mut state = battle();
        set_move(&mut state, B, P0, Choices::ALLYSWITCH);
        set_move(&mut state, B, P1, Choices::TACKLE);
        let taunted = |state: &mut State| {
            state
                .side_two
                .slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::TAUNT);
        };
        taunted(&mut state);
        let switch = SlotChoice {
            choice: MoveChoice::Switch(P2),
            target: SlotTarget::None,
        };
        let (_, replaced) = simulate(&state, [PASS, PASS], [PASS, switch]).remove(0);
        let slot_b = replaced.side_two.slot_b.as_ref().unwrap();
        assert_eq!(slot_b.active_index, P2);
        assert!(!slot_b
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT));
        assert_eq!(slot_b.volatile_status_durations.taunt, 0);

        let (_, mut after) = simulate(
            &state,
            [PASS, PASS],
            [action(SlotTarget::None), action(SlotTarget::Foe(0))],
        )
        .remove(0);
        assert_eq!(after.side_two.active_index, P1);
        assert_eq!(after.side_two.volatile_status_durations.taunt, 1);
        let ally = after.side_two.slot_b.as_ref().unwrap();
        assert!(!ally
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT));
        for taunt in [2, 0] {
            after = simulate(&after, [PASS, PASS], [action(SlotTarget::Foe(0)), PASS])
                .remove(0)
                .1;
            assert_eq!(after.side_two.volatile_status_durations.taunt, taunt);
            assert_eq!(
                after
                    .side_two
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TAUNT),
                taunt != 0
            );
        }
    }

    fn ins_position(ins: &StateInstructions, f: impl Fn(&Instruction) -> bool) -> usize {
        ins.instruction_list.iter().position(f).unwrap()
    }

    #[cfg(any(feature = "gen9", feature = "champions"))]
    #[test]
    fn covert_cloak_keeps_the_users_secondaries() {
        let mut state = battle();
        state.side_two.pokemon[P0].item = Items::COVERTCLOAK;
        set_move(&mut state, A, P0, Choices::FLAMECHARGE);
        set_move(&mut state, A, P1, Choices::NUZZLE);
        for (_, after) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(0))],
            [PASS, PASS],
        ) {
            assert_eq!(after.side_one.speed_boost, 1);
            assert_eq!(
                after.side_two.pokemon[P0].status,
                poke_engine::state::PokemonStatus::NONE
            );
        }
    }

    #[test]
    fn sitrus_berry_heals_right_after_the_hit() {
        let mut state = battle();
        state.side_two.pokemon[P0].item = Items::SITRUSBERRY;
        state.side_two.pokemon[P0].hp = 110;
        set_move(&mut state, A, P0, Choices::TACKLE);
        set_move(&mut state, A, P1, Choices::TACKLE);
        for (ins, after) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
            [PASS, PASS],
        ) {
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            let heal = ins_position(
                &ins,
                |i| matches!(i, Instruction::Heal(h) if h.side_ref == B),
            );
            let second_hit = ins
                .instruction_list
                .iter()
                .rposition(|i| matches!(i, Instruction::Damage(d) if d.side_ref == B))
                .unwrap();
            assert!(heal < second_hit);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    #[test]
    fn weakness_policy_consumption_triggers_symbiosis() {
        let mut state = battle();
        state.side_two.pokemon[P0].item = Items::WEAKNESSPOLICY;
        state.side_two.pokemon[P1].item = Items::LEFTOVERS;
        state.side_two.pokemon[P1].ability = Abilities::SYMBIOSIS;
        set_move(&mut state, A, P0, Choices::CLOSECOMBAT);
        for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.attack_boost, 2);
            assert_eq!(after.side_two.pokemon[P0].item, Items::LEFTOVERS);
            assert_eq!(after.side_two.pokemon[P1].item, Items::NONE);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    #[test]
    fn safety_goggles_block_sandstorm_damage() {
        use poke_engine::engine::state::Weather;
        let mut state = battle();
        state.weather.weather_type = Weather::SAND;
        state.weather.turns_remaining = 5;
        state.side_two.pokemon[P0].item = Items::SAFETYGOGGLES;
        for (_, after) in simulate(&state, [PASS, PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
            assert!(after.side_two.pokemon[P1].hp < 200);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7")))]
    #[test]
    fn room_service_reacts_to_trick_room_and_to_entry_under_it() {
        let mut state = battle();
        state.side_two.pokemon[P1].item = Items::ROOMSERVICE;
        set_move(&mut state, A, P0, Choices::TRICKROOM);
        for (_, after) in simulate(&state, [action(SlotTarget::None), PASS], [PASS, PASS]) {
            assert!(after.trick_room.active);
            assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, -1);
            assert_eq!(after.side_two.pokemon[P1].item, Items::NONE);
        }

        let mut state = battle();
        state.trick_room.active = true;
        state.trick_room.turns_remaining = 3;
        state.side_one.pokemon[P2].item = Items::ROOMSERVICE;
        let switch = SlotChoice {
            choice: MoveChoice::Switch(P2),
            target: SlotTarget::None,
        };
        for (_, after) in simulate(&state, [switch, PASS], [PASS, PASS]) {
            assert_eq!(after.side_one.active_index, P2);
            assert_eq!(after.side_one.speed_boost, -1);
            assert_eq!(after.side_one.pokemon[P2].item, Items::NONE);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    #[test]
    fn terrain_seed_reacts_to_a_terrain_move_mid_turn() {
        use poke_engine::engine::state::Terrain;
        let mut state = battle();
        state.side_one.pokemon[P1].item = Items::PSYCHICSEED;
        state.side_two.pokemon[P0].item = Items::PSYCHICSEED;
        set_move(&mut state, A, P0, Choices::PSYCHICTERRAIN);
        for (_, after) in simulate(&state, [action(SlotTarget::None), PASS], [PASS, PASS]) {
            assert_eq!(after.terrain.terrain_type, Terrain::PSYCHICTERRAIN);
            assert_eq!(
                after
                    .side_one
                    .slot_b
                    .as_ref()
                    .unwrap()
                    .special_defense_boost,
                1
            );
            assert_eq!(after.side_one.pokemon[P1].item, Items::NONE);
            assert_eq!(after.side_two.special_defense_boost, 1);
            assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
        }
    }

    #[cfg(any(feature = "gen9", feature = "champions"))]
    #[test]
    fn booster_energy_waits_for_a_slower_partners_sun_in_a_batched_entry() {
        use poke_engine::decision::get_all_side_options;
        use poke_engine::state::PokemonIndex::P3;
        let mut state = battle();
        state.side_one.pokemon[P0].hp = 0;
        state.side_one.pokemon[P1].hp = 0;
        let mut slow = state.side_one.pokemon[P2].clone();
        slow.ability = Abilities::DROUGHT;
        slow.speed = 10;
        state.side_one.pokemon[P3] = slow;
        let fast = &mut state.side_one.pokemon[P2];
        fast.ability = Abilities::PROTOSYNTHESIS;
        fast.item = Items::BOOSTERENERGY;
        fast.speed = 300;
        let (options, _) = get_all_side_options(&state);
        assert!(!options.is_empty());
        for option in options {
            for (_, after) in simulate(&state, option, [PASS, PASS]) {
                assert_eq!(after.side_one.pokemon[P2].item, Items::BOOSTERENERGY);
                let fast_slot = if after.side_one.active_index == P2 {
                    &after.side_one.volatile_statuses
                } else {
                    &after.side_one.slot_b.as_ref().unwrap().volatile_statuses
                };
                assert!(fast_slot.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE));
            }
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn role_play_and_skill_swap_bypass_substitute() {
        for attack in [Choices::ROLEPLAY, Choices::SKILLSWAP] {
            let mut state = battle();
            state.side_one.pokemon[P0].ability = Abilities::KEENEYE;
            state.side_two.pokemon[P0].ability = Abilities::LEVITATE;
            state.side_two.substitute_health = 50;
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            set_move(&mut state, A, P0, attack);
            for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
                assert_eq!(after.side_one.pokemon[P0].ability, Abilities::LEVITATE);
            }
        }
    }

    fn first_damaged_side(ins: &StateInstructions) -> SideReference {
        ins.instruction_list
            .iter()
            .find_map(|i| match i {
                Instruction::Damage(d) => Some(d.side_ref),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn extreme_speed_priority_is_plus_one_only_in_gen4() {
        let mut state = battle();
        state.side_one.pokemon[P0].speed = 10;
        set_move(&mut state, A, P0, Choices::EXTREMESPEED);
        set_move(&mut state, B, P0, Choices::QUICKATTACK);
        for (ins, _) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), PASS],
            [action(SlotTarget::Foe(1)), PASS],
        ) {
            assert_eq!(
                first_damaged_side(&ins),
                if cfg!(feature = "gen4") { A } else { B }
            );
        }
    }

    #[test]
    fn unused_helping_hand_ends_with_the_turn() {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::HELPINGHAND);
        for (_, after) in simulate(&state, [action(SlotTarget::Own(1)), PASS], [PASS, PASS]) {
            let ally = after.side_one.slot_b.as_ref().unwrap();
            assert!(!ally
                .volatile_statuses
                .contains(&PokemonVolatileStatus::HELPINGHAND));
        }
    }

    #[test]
    fn a_flinched_fake_out_user_cannot_fake_out_next_turn() {
        use poke_engine::state::LastUsedMove;
        let mut state = battle();
        state.use_last_used_move = true;
        state.side_two.last_used_move = LastUsedMove::Switch(P0);
        set_move(&mut state, A, P0, Choices::FAKEOUT);
        set_move(&mut state, B, P0, Choices::FAKEOUT);
        for (_, turn_two) in simulate(
            &state,
            [action(SlotTarget::Foe(0)), PASS],
            [action(SlotTarget::Foe(0)), PASS],
        ) {
            assert_eq!(turn_two.side_one.pokemon[P0].hp, 200);
            #[cfg(feature = "champions")]
            {
                use poke_engine::decision::get_all_side_options;
                assert!(!get_all_side_options(&turn_two)
                    .1
                    .iter()
                    .any(|side| side[0].choice == MoveChoice::Move(M0)));
            }
            for (ins, _) in simulate(&turn_two, [PASS, PASS], [action(SlotTarget::Foe(0)), PASS]) {
                assert!(damage_to(&ins, A).is_empty());
            }
        }
    }

    #[cfg(feature = "champions")]
    #[test]
    fn champions_disables_fake_out_after_the_first_action() {
        use poke_engine::decision::get_all_side_options;
        use poke_engine::state::LastUsedMove;
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::FAKEOUT);
        state.side_one.pokemon[P0].replace_move(PokemonMoveIndex::M1, Choices::TACKLE);
        let offers_fake_out = |state: &State| {
            get_all_side_options(state)
                .0
                .iter()
                .any(|side| side[0].choice == MoveChoice::Move(M0))
        };
        state.side_one.last_used_move = LastUsedMove::Switch(P0);
        assert!(offers_fake_out(&state));
        state.side_one.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M1);
        assert!(!offers_fake_out(&state));
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    #[test]
    fn emergency_exit_only_triggers_if_the_holder_stays_below_half() {
        for (item, switches) in [(Items::SITRUSBERRY, false), (Items::NONE, true)] {
            let mut state = battle();
            let holder = &mut state.side_two.pokemon[P0];
            holder.ability = Abilities::EMERGENCYEXIT;
            holder.item = item;
            holder.hp = 105;
            set_move(&mut state, A, P0, Choices::TACKLE);
            for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
                assert_eq!(after.side_two.pokemon[P0].hp > 100, !switches);
                assert_eq!(after.side_two.force_switch, switches);
            }
        }
    }

    #[cfg(feature = "champions")]
    #[test]
    fn champions_stalwart_hits_through_substitute() {
        let mut state = battle();
        state.side_one.pokemon[P0].ability = Abilities::STALWART;
        state.side_two.substitute_health = 50;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        set_move(&mut state, A, P0, Choices::TACKLE);
        for (_, after) in simulate(&state, [action(SlotTarget::Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.substitute_health, 50);
            assert!(after.side_two.pokemon[P0].hp < 200);
        }
    }
}
