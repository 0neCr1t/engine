#![cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
#[cfg(feature = "doubles")]
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeSideConditionInstruction,
    ChangeStatusInstruction, ChangeType, DamageInstruction, DecrementRestTurnsInstruction,
    HealInstruction, Instruction, RemoveVolatileStatusInstruction, StateInstructions,
    SwitchInstruction,
};
use poke_engine::state::{
    LastUsedMove, PokemonBoostableStat, PokemonIndex,
    PokemonMoveIndex::{M0, M1},
    PokemonSideCondition, PokemonStatus, PokemonType, SideReference, State,
};

fn singles(user_move: Choices, foe_type: PokemonType) -> State {
    let mut state = State::default();
    let user = state.side_one.get_active();
    user.ability = Abilities::PRANKSTER;
    user.hp = user.maxhp / 2;
    user.replace_move(M0, user_move);
    let foe = state.side_two.get_active();
    foe.types.0 = foe_type;
    foe.replace_move(M0, Choices::SPLASH);
    state
}

fn effects(branches: &[StateInstructions]) -> Vec<(f32, Vec<Instruction>)> {
    branches
        .iter()
        .map(|branch| {
            let list = branch
                .instruction_list
                .iter()
                .filter(|instruction| !matches!(instruction, Instruction::DecrementPP(_)))
                .cloned()
                .collect();
            (branch.percentage, list)
        })
        .collect()
}

fn assert_effects_eq(
    actual: &[(f32, Vec<Instruction>)],
    expected: &[(f32, Vec<Instruction>)],
    label: &str,
) {
    assert_eq!(actual.len(), expected.len(), "{}", label);
    for ((a_pct, a_ins), (e_pct, e_ins)) in actual.iter().zip(expected.iter()) {
        assert!(
            (a_pct - e_pct).abs() < 1e-3,
            "{}: percentage {} != {}",
            label,
            a_pct,
            e_pct
        );
        assert_eq!(a_ins, e_ins, "{}", label);
    }
}

fn play_pair(
    state: &mut State,
    side_one: &MoveChoice,
    side_two: &MoveChoice,
) -> Vec<StateInstructions> {
    let before = format!("{:?}", state);
    let branches = generate_instructions_from_move_pair(state, side_one, side_two, false);
    assert_eq!(format!("{:?}", state), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    branches
}

fn play(state: &mut State) -> Vec<StateInstructions> {
    let action = MoveChoice::Move(M0);
    play_pair(state, &action, &action)
}

fn nothing() -> Vec<(f32, Vec<Instruction>)> {
    vec![(100.0, vec![])]
}

#[test]
fn dark_foe_does_not_stop_moves_without_a_foe_target() {
    for user_move in [
        Choices::REFLECT,
        Choices::LIGHTSCREEN,
        Choices::TAILWIND,
        Choices::SAFEGUARD,
        Choices::NASTYPLOT,
        Choices::SWORDSDANCE,
        Choices::RECOVER,
        Choices::PROTECT,
        Choices::STEALTHROCK,
        Choices::SPIKES,
        Choices::CALMMIND,
        Choices::DESTINYBOND,
        Choices::IMPRISON,
        Choices::MAGNETRISE,
        Choices::FOCUSENERGY,
        Choices::BATONPASS,
        Choices::RAINDANCE,
        Choices::TRICKROOM,
        Choices::PERISHSONG,
        Choices::CURSE,
    ] {
        let dark = effects(&play(&mut singles(user_move, PokemonType::DARK)));
        let normal = effects(&play(&mut singles(user_move, PokemonType::NORMAL)));
        assert_effects_eq(&dark, &normal, &format!("{:?}", user_move));
        assert_ne!(dark, nothing(), "{:?}", user_move);
    }
}

#[test]
fn dark_foe_stops_moves_aimed_at_it() {
    for user_move in [
        Choices::THUNDERWAVE,
        Choices::TAUNT,
        Choices::PARTINGSHOT,
        Choices::DEFOG,
        Choices::CURSE,
    ] {
        let prepare = |foe_type| {
            let mut state = singles(user_move, foe_type);
            if user_move == Choices::CURSE {
                state.side_one.get_active().types.0 = PokemonType::GHOST;
            }
            state.side_one.side_conditions.stealth_rock = 1;
            state
        };

        assert_effects_eq(
            &effects(&play(&mut prepare(PokemonType::DARK))),
            &nothing(),
            &format!("{:?}", user_move),
        );
        assert_ne!(
            effects(&play(&mut prepare(PokemonType::NORMAL))),
            nothing(),
            "{:?}",
            user_move
        );
    }
}

#[test]
fn solar_beam_charges_and_hits_a_dark_foe_in_singles() {
    let mut dark = singles(Choices::SOLARBEAM, PokemonType::DARK);
    let mut normal = singles(Choices::SOLARBEAM, PokemonType::NORMAL);

    let charge_dark = play(&mut dark);
    let charge_normal = play(&mut normal);
    assert_effects_eq(
        &effects(&charge_dark),
        &effects(&charge_normal),
        "charge parity",
    );
    assert_effects_eq(
        &effects(&charge_dark),
        &[(
            100.0,
            vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::SOLARBEAM,
                },
            )],
        )],
        "charge exact",
    );

    dark.apply_instructions(&charge_dark[0].instruction_list);
    normal.apply_instructions(&charge_normal[0].instruction_list);

    let hit_dark = effects(&play(&mut dark));
    let hit_normal = effects(&play(&mut normal));
    assert_effects_eq(&hit_dark, &hit_normal, "release parity");
    assert_eq!(hit_dark.len(), 1);
    assert_eq!(
        hit_dark[0].1[0],
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::SOLARBEAM,
        })
    );
    assert!(matches!(
        hit_dark[0].1[1],
        Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount,
        }) if damage_amount > 0
    ));
}

#[test]
fn magic_bounce_and_absorbing_abilities_act_before_the_dark_immunity() {
    let mut state = singles(Choices::THUNDERWAVE, PokemonType::DARK);
    state.side_one.get_active().types.0 = PokemonType::DARK;
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    let paralysis = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::NONE,
        new_status: PokemonStatus::PARALYZE,
    });
    assert_effects_eq(
        &effects(&play(&mut state)),
        &[(10.0, vec![]), (90.0, vec![paralysis])],
        "magic bounce thunder wave",
    );

    for (hazard, condition) in [
        (Choices::STEALTHROCK, PokemonSideCondition::Stealthrock),
        (Choices::SPIKES, PokemonSideCondition::Spikes),
    ] {
        let mut bounced = singles(hazard, PokemonType::DARK);
        bounced.side_two.get_active().ability = Abilities::MAGICBOUNCE;
        assert_effects_eq(
            &effects(&play(&mut bounced)),
            &[(
                100.0,
                vec![Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: SideReference::SideOne,
                        side_condition: condition,
                        amount: 1,
                    },
                )],
            )],
            &format!("magic bounce {:?}", hazard),
        );

        let mut good_as_gold = singles(hazard, PokemonType::DARK);
        good_as_gold.side_two.get_active().ability = Abilities::GOODASGOLD;
        assert_effects_eq(
            &effects(&play(&mut good_as_gold)),
            &[(
                100.0,
                vec![Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: condition,
                        amount: 1,
                    },
                )],
            )],
            &format!("good as gold {:?}", hazard),
        );
    }

    let atk_boost = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::Attack,
        amount: 1,
    });

    let mut state = singles(Choices::LEECHSEED, PokemonType::DARK);
    state.side_two.get_active().ability = Abilities::SAPSIPPER;
    assert_effects_eq(
        &effects(&play(&mut state)),
        &[(100.0, vec![atk_boost.clone()])],
        "sap sipper",
    );

    for wind_move in [Choices::HURRICANE, Choices::WHIRLWIND] {
        let mut state = singles(wind_move, PokemonType::DARK);
        state.side_two.get_active().ability = Abilities::WINDRIDER;
        assert_effects_eq(
            &effects(&play(&mut state)),
            &[(100.0, vec![atk_boost.clone()])],
            &format!("wind rider {:?}", wind_move),
        );
    }

    let mut sleep_wind = singles(Choices::SLEEPTALK, PokemonType::DARK);
    let user = sleep_wind.side_one.get_active();
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 2;
    user.replace_move(M1, Choices::HURRICANE);
    sleep_wind.side_two.get_active().ability = Abilities::WINDRIDER;
    assert_effects_eq(
        &effects(&play(&mut sleep_wind)),
        &[(
            100.0,
            vec![
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                atk_boost,
            ],
        )],
        "sleep talk wind rider",
    );

    let mut flash_fire = singles(Choices::WILLOWISP, PokemonType::DARK);
    flash_fire.side_two.get_active().ability = Abilities::FLASHFIRE;
    assert_effects_eq(
        &effects(&play(&mut flash_fire)),
        &[(
            100.0,
            vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::FLASHFIRE,
                },
            )],
        )],
        "flash fire",
    );

    let mut volt_absorb = singles(Choices::THUNDERWAVE, PokemonType::DARK);
    let foe = volt_absorb.side_two.get_active();
    foe.ability = Abilities::VOLTABSORB;
    foe.hp = foe.maxhp / 2;
    let heal_amount = foe.maxhp / 4;
    assert_effects_eq(
        &effects(&play(&mut volt_absorb)),
        &[(
            100.0,
            vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideTwo,
                heal_amount,
            })],
        )],
        "volt absorb",
    );
}

#[test]
fn sleep_talk_propagates_prankster_to_called_attacks_including_snore() {
    let direct_dark = effects(&play(&mut singles(Choices::SNORE, PokemonType::DARK)));
    let direct_normal = effects(&play(&mut singles(Choices::SNORE, PokemonType::NORMAL)));
    assert_effects_eq(&direct_dark, &direct_normal, "direct snore");
    assert!(direct_dark[0]
        .1
        .iter()
        .any(|instruction| matches!(instruction, Instruction::Damage(_))));

    for called_move in [Choices::TACKLE, Choices::SNORE] {
        let prepare = |foe_type| {
            let mut state = singles(Choices::SLEEPTALK, foe_type);
            let user = state.side_one.get_active();
            user.status = PokemonStatus::SLEEP;
            user.rest_turns = 2;
            user.replace_move(M1, called_move);
            state
        };

        let dark = effects(&play(&mut prepare(PokemonType::DARK)));
        assert_effects_eq(
            &dark,
            &[(
                100.0,
                vec![Instruction::DecrementRestTurns(
                    DecrementRestTurnsInstruction {
                        side_ref: SideReference::SideOne,
                    },
                )],
            )],
            &format!("sleep talk {:?}", called_move),
        );

        let normal = effects(&play(&mut prepare(PokemonType::NORMAL)));
        assert_ne!(normal, dark, "{:?}", called_move);
        assert!(
            normal[0]
                .1
                .iter()
                .any(|instruction| matches!(instruction, Instruction::Damage(_))),
            "{:?}",
            called_move
        );
    }
}

#[test]
fn protect_substitute_and_prankster_suppression_controls_in_singles() {
    let mut shielded = singles(Choices::SLEEPTALK, PokemonType::DARK);
    let user = shielded.side_one.get_active();
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 2;
    user.replace_move(M1, Choices::TACKLE);
    let contact_damage = user.maxhp / 8;
    shielded
        .side_two
        .get_active()
        .replace_move(M0, Choices::SPIKYSHIELD);
    assert_effects_eq(
        &effects(&play(&mut shielded)),
        &[(
            100.0,
            vec![
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::SPIKYSHIELD,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: -contact_damage,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::SPIKYSHIELD,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Protect,
                    amount: 1,
                }),
            ],
        )],
        "spiky shield",
    );

    let mut sub_dark = singles(Choices::PARTINGSHOT, PokemonType::DARK);
    sub_dark
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    sub_dark.side_two.substitute_health = 50;
    assert_effects_eq(&effects(&play(&mut sub_dark)), &nothing(), "sub dark");

    let mut sub_normal = singles(Choices::PARTINGSHOT, PokemonType::NORMAL);
    sub_normal
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    sub_normal.side_two.substitute_health = 50;
    assert_ne!(effects(&play(&mut sub_normal)), nothing());

    let mut gas = singles(Choices::THUNDERWAVE, PokemonType::DARK);
    gas.side_two.get_active().ability = Abilities::NEUTRALIZINGGAS;
    assert_effects_eq(
        &effects(&play(&mut gas)),
        &[
            (10.0, vec![]),
            (
                90.0,
                vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                })],
            ),
        ],
        "neutralizing gas",
    );
}

#[test]
fn foe_that_turned_dark_with_protean_this_turn_is_immune() {
    let prepare = |ability| {
        let mut state = singles(Choices::ROAR, PokemonType::NORMAL);
        let user = state.side_one.get_active();
        user.hp = user.maxhp;
        for index in [
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            state.side_two.pokemon[index].hp = 0;
        }
        let foe = state.side_two.get_active();
        foe.ability = ability;
        foe.replace_move(M0, Choices::NIGHTSLASH);
        state
    };

    let protean = effects(&play(&mut prepare(Abilities::PROTEAN)));
    assert_eq!(protean.len(), 1);
    assert_eq!(
        protean[0].1[..2],
        [
            Instruction::ChangeType(ChangeType {
                side_ref: SideReference::SideTwo,
                new_types: (PokemonType::DARK, PokemonType::TYPELESS),
                old_types: (PokemonType::NORMAL, PokemonType::TYPELESS),
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::TYPECHANGE,
            }),
        ]
    );
    assert!(matches!(
        protean[0].1.as_slice(),
        [
            Instruction::ChangeType(_),
            Instruction::ApplyVolatileStatus(_),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                ..
            })
        ]
    ));

    let plain = effects(&play(&mut prepare(Abilities::NONE)));
    assert_eq!(plain.len(), 1);
    assert!(matches!(
        plain[0].1.as_slice(),
        [
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                ..
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideTwo,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })
        ]
    ));
}

#[cfg(feature = "terastallization")]
#[test]
fn foe_that_terastallized_into_dark_this_turn_is_immune() {
    let mut state = singles(Choices::THUNDERWAVE, PokemonType::NORMAL);
    state.side_two.get_active().tera_type = PokemonType::DARK;

    let tera = effects(&play_pair(
        &mut state,
        &MoveChoice::Move(M0),
        &MoveChoice::MoveTera(M0),
    ));
    assert_effects_eq(
        &tera,
        &[(
            100.0,
            vec![Instruction::ToggleTerastallized(
                poke_engine::instruction::ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideTwo,
                },
            )],
        )],
        "tera dark",
    );

    let plain = effects(&play(&mut state));
    assert_effects_eq(
        &plain,
        &[
            (10.0, vec![]),
            (
                90.0,
                vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                })],
            ),
        ],
        "no tera",
    );
}

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    use poke_engine::decision::generate_instructions_from_side_actions;
    use poke_engine::engine::state::{SlotChoice, SlotTarget};
    use poke_engine::instruction::{ChangeAbilityInstruction, DecrementPPInstruction};
    use poke_engine::state::{pokemon_index_iter, ActiveSlot};
    use PokemonIndex::{P0, P1};
    use SideReference::{SideOne, SideTwo};

    fn battle(user_move: Choices, dark: (SideReference, PokemonIndex)) -> State {
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b = Some(ActiveSlot {
                active_index: P1,
                ..ActiveSlot::default()
            });
            for index in pokemon_index_iter() {
                side.pokemon[index].hp = 0;
            }
            for index in [P0, P1] {
                let pokemon = &mut side.pokemon[index];
                pokemon.level = 50;
                pokemon.maxhp = 200;
                pokemon.hp = 150;
                pokemon.speed = 100;
                pokemon.ability = Abilities::NONE;
                pokemon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
                pokemon.base_types = pokemon.types;
            }
        }
        let user = &mut state.side_one.pokemon[P0];
        user.ability = Abilities::PRANKSTER;
        user.replace_move(M0, user_move);
        user.moves[&M0].pp = 12;
        state.get_side(&dark.0).pokemon[dark.1].types.1 = PokemonType::DARK;
        state
    }

    fn run_actions(
        state: &mut State,
        side_one: [SlotChoice; 2],
        side_two: [SlotChoice; 2],
    ) -> Vec<StateInstructions> {
        state.validate().unwrap();
        let before = format!("{:?}", state);
        let branches = generate_instructions_from_side_actions(state, &side_one, &side_two, false);
        assert_eq!(format!("{:?}", state), before);
        for branch in &branches {
            state.apply_instructions(&branch.instruction_list);
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(format!("{:?}", state), before);
        }
        branches
    }

    fn turn(state: &mut State, target: SlotTarget) -> Vec<StateInstructions> {
        let user = SlotChoice {
            choice: MoveChoice::Move(M0),
            target,
        };
        run_actions(state, [user, SlotChoice::NONE], [SlotChoice::NONE; 2])
    }

    fn spent_pp(side_ref: SideReference) -> Instruction {
        Instruction::DecrementPP(DecrementPPInstruction {
            side_ref,
            move_index: M0,
            amount: 1,
        })
    }

    fn assert_branches_eq(
        actual: &[StateInstructions],
        expected: &[(f32, Vec<Instruction>)],
        label: &str,
    ) {
        let pairs: Vec<(f32, Vec<Instruction>)> = actual
            .iter()
            .map(|b| (b.percentage, b.instruction_list.clone()))
            .collect();
        assert_effects_eq(&pairs, expected, label);
    }

    #[test]
    fn dark_foe_in_any_slot_does_not_stop_moves_without_a_foe_target() {
        for dark in [(SideTwo, P0), (SideTwo, P1)] {
            for user_move in [
                Choices::REFLECT,
                Choices::LIGHTSCREEN,
                Choices::SAFEGUARD,
                Choices::NASTYPLOT,
                Choices::RECOVER,
                Choices::STEALTHROCK,
                Choices::SPIKES,
                Choices::FOLLOWME,
                Choices::CALMMIND,
                Choices::DESTINYBOND,
                Choices::IMPRISON,
                Choices::PERISHSONG,
                Choices::CURSE,
            ] {
                let changed = turn(&mut battle(user_move, dark), SlotTarget::None);
                let normal = turn(&mut battle(user_move, (SideOne, P0)), SlotTarget::None);
                assert_eq!(changed, normal, "{:?}", user_move);
                assert_ne!(
                    changed[0].instruction_list,
                    [spent_pp(SideOne)],
                    "{:?}",
                    user_move
                );
            }
        }

        let branches = turn(
            &mut battle(Choices::REFLECT, (SideTwo, P0)),
            SlotTarget::None,
        );
        assert_branches_eq(
            &branches,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideOne,
                        side_condition: PokemonSideCondition::Reflect,
                        amount: 5,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideOne,
                        side_condition: PokemonSideCondition::Reflect,
                        amount: -1,
                    }),
                ],
            )],
            "reflect",
        );
    }

    #[test]
    fn dark_ally_receives_moves_and_dark_foe_does_not() {
        for user_move in [Choices::HELPINGHAND, Choices::SWAGGER, Choices::DECORATE] {
            let dark = turn(&mut battle(user_move, (SideOne, P1)), SlotTarget::Own(1));
            let normal = turn(&mut battle(user_move, (SideTwo, P0)), SlotTarget::Own(1));
            assert_eq!(dark, normal, "{:?}", user_move);
            assert!(
                dark.iter()
                    .any(|b| b.instruction_list != [spent_pp(SideOne)]),
                "{:?}",
                user_move
            );
        }
        for user_move in [
            Choices::THUNDERWAVE,
            Choices::TAUNT,
            Choices::PARTINGSHOT,
            Choices::DEFOG,
            Choices::SWAGGER,
            Choices::CURSE,
        ] {
            let mut state = battle(user_move, (SideTwo, P1));
            if user_move == Choices::CURSE {
                state.side_one.pokemon[P0].types.0 = PokemonType::GHOST;
            }
            state.side_one.side_conditions.stealth_rock = 1;
            let blocked = turn(&mut state, SlotTarget::Foe(1));
            assert_branches_eq(
                &blocked,
                &[(100.0, vec![spent_pp(SideOne)])],
                &format!("blocked {:?}", user_move),
            );
        }
    }

    #[test]
    fn spread_move_only_skips_the_dark_foe() {
        let dark_p0 = turn(&mut battle(Choices::GROWL, (SideTwo, P0)), SlotTarget::None);
        assert_branches_eq(
            &dark_p0,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::SwapSlots(SideTwo),
                    Instruction::Boost(BoostInstruction {
                        side_ref: SideTwo,
                        stat: PokemonBoostableStat::Attack,
                        amount: -1,
                    }),
                    Instruction::SwapSlots(SideTwo),
                ],
            )],
            "growl dark p0",
        );

        let dark_p1 = turn(&mut battle(Choices::GROWL, (SideTwo, P1)), SlotTarget::None);
        assert_branches_eq(
            &dark_p1,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::Boost(BoostInstruction {
                        side_ref: SideTwo,
                        stat: PokemonBoostableStat::Attack,
                        amount: -1,
                    }),
                ],
            )],
            "growl dark p1",
        );
    }

    #[test]
    fn quash_does_not_delay_a_dark_foe() {
        let setup = |dark| {
            let mut state = battle(Choices::QUASH, (SideTwo, dark));
            for index in [P0, P1] {
                let foe = &mut state.side_two.pokemon[index];
                foe.replace_move(M0, Choices::SPLASH);
                foe.moves[&M0].pp = 12;
            }
            state.side_two.pokemon[P0].speed = 200;
            state.side_two.pokemon[P1].speed = 90;
            state
        };
        let quash = SlotChoice {
            choice: MoveChoice::Move(M0),
            target: SlotTarget::Foe(0),
        };
        let splash = SlotChoice {
            choice: MoveChoice::Move(M0),
            target: SlotTarget::None,
        };

        let blocked = run_actions(&mut setup(P0), [quash, SlotChoice::NONE], [splash, splash]);
        assert_branches_eq(
            &blocked,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    spent_pp(SideTwo),
                    Instruction::SwapSlots(SideTwo),
                    spent_pp(SideTwo),
                    Instruction::SwapSlots(SideTwo),
                ],
            )],
            "quash blocked",
        );

        let delayed = run_actions(&mut setup(P1), [quash, SlotChoice::NONE], [splash, splash]);
        assert_branches_eq(
            &delayed,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::SwapSlots(SideTwo),
                    spent_pp(SideTwo),
                    Instruction::SwapSlots(SideTwo),
                    spent_pp(SideTwo),
                ],
            )],
            "quash delayed",
        );
    }

    #[test]
    fn wind_rider_and_magic_bounce_act_before_dark_immunity_in_doubles() {
        let boost = Instruction::Boost(BoostInstruction {
            side_ref: SideTwo,
            stat: PokemonBoostableStat::Attack,
            amount: 1,
        });

        for wind_move in [Choices::HURRICANE, Choices::WHIRLWIND] {
            let mut state = battle(wind_move, (SideTwo, P0));
            state.side_two.pokemon[P0].ability = Abilities::WINDRIDER;
            assert_branches_eq(
                &turn(&mut state, SlotTarget::Foe(0)),
                &[(100.0, vec![spent_pp(SideOne), boost.clone()])],
                &format!("wind rider {:?}", wind_move),
            );
        }

        let mut sleep_wind = battle(Choices::SLEEPTALK, (SideTwo, P0));
        let user = &mut sleep_wind.side_one.pokemon[P0];
        user.status = PokemonStatus::SLEEP;
        user.rest_turns = 2;
        user.replace_move(M1, Choices::HURRICANE);
        sleep_wind.side_two.pokemon[P0].ability = Abilities::WINDRIDER;
        sleep_wind.side_two.pokemon[P1].hp = 0;
        assert_branches_eq(
            &turn(&mut sleep_wind, SlotTarget::None),
            &[(
                100.0,
                vec![
                    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                        side_ref: SideOne,
                    }),
                    spent_pp(SideOne),
                    boost,
                ],
            )],
            "sleep talk wind rider",
        );

        let mut bounced = battle(Choices::STEALTHROCK, (SideTwo, P0));
        bounced.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
        assert_branches_eq(
            &turn(&mut bounced, SlotTarget::None),
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::SwapSlots(SideTwo),
                    Instruction::SwapSlots(SideOne),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideOne,
                        side_condition: PokemonSideCondition::Stealthrock,
                        amount: 1,
                    }),
                    Instruction::SwapSlots(SideOne),
                    Instruction::SwapSlots(SideTwo),
                ],
            )],
            "slot 1 magic bounce",
        );

        let mut good_as_gold = battle(Choices::STEALTHROCK, (SideTwo, P0));
        good_as_gold.side_two.pokemon[P0].ability = Abilities::GOODASGOLD;
        assert_branches_eq(
            &turn(&mut good_as_gold, SlotTarget::None),
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideTwo,
                        side_condition: PokemonSideCondition::Stealthrock,
                        amount: 1,
                    }),
                ],
            )],
            "good as gold stealth rock",
        );
    }

    #[test]
    fn snore_direct_hits_dark_foe_while_sleep_talk_snore_is_blocked_in_doubles() {
        let prepare_direct = |dark| {
            let mut state = battle(Choices::SNORE, dark);
            let user = &mut state.side_one.pokemon[P0];
            user.status = PokemonStatus::SLEEP;
            user.rest_turns = 2;
            state
        };
        let direct_dark = turn(&mut prepare_direct((SideTwo, P0)), SlotTarget::Foe(0));
        let direct_normal = turn(&mut prepare_direct((SideTwo, P1)), SlotTarget::Foe(0));
        assert_eq!(direct_dark, direct_normal);
        assert!(direct_dark[0]
            .instruction_list
            .iter()
            .any(|instruction| matches!(instruction, Instruction::Damage(_))));

        let prepare_called = |dark| {
            let mut state = battle(Choices::SLEEPTALK, dark);
            let user = &mut state.side_one.pokemon[P0];
            user.status = PokemonStatus::SLEEP;
            user.rest_turns = 2;
            user.replace_move(M1, Choices::SNORE);
            state.side_two.pokemon[P1].hp = 0;
            state
        };
        let called_dark = turn(&mut prepare_called((SideTwo, P0)), SlotTarget::None);
        assert_branches_eq(
            &called_dark,
            &[(
                100.0,
                vec![
                    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                        side_ref: SideOne,
                    }),
                    spent_pp(SideOne),
                ],
            )],
            "sleep talk snore blocked",
        );
        let called_normal = turn(&mut prepare_called((SideOne, P1)), SlotTarget::None);
        assert!(called_normal[0]
            .instruction_list
            .iter()
            .any(|instruction| matches!(instruction, Instruction::Damage(_))));
    }

    #[test]
    fn skill_swap_prankster_follows_generation_queue_rules_in_doubles() {
        let mut state = battle(Choices::SKILLSWAP, (SideTwo, P0));
        let ally = &mut state.side_one.pokemon[P1];
        ally.ability = Abilities::OBLIVIOUS;
        ally.speed = 50;
        ally.replace_move(M0, Choices::THUNDERWAVE);
        ally.moves[&M0].pp = 12;

        let branches = run_actions(
            &mut state,
            [
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::Own(1),
                },
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::Foe(0),
                },
            ],
            [SlotChoice::NONE; 2],
        );

        let common_prefix = vec![
            spent_pp(SideOne),
            Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: SideOne,
                ability_change: Abilities::OBLIVIOUS as i16 - Abilities::PRANKSTER as i16,
            }),
            Instruction::SwapSlots(SideOne),
            Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: SideOne,
                ability_change: Abilities::PRANKSTER as i16 - Abilities::OBLIVIOUS as i16,
            }),
            spent_pp(SideOne),
        ];

        if cfg!(feature = "gen7") {
            let mut paralyzed = common_prefix.clone();
            paralyzed.push(Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideTwo,
                pokemon_index: P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::PARALYZE,
            }));
            paralyzed.push(Instruction::SwapSlots(SideOne));

            let mut missed = common_prefix;
            missed.push(Instruction::SwapSlots(SideOne));

            assert_branches_eq(
                &branches,
                &[(10.0, missed), (90.0, paralyzed)],
                "gen7 skill swap prankster",
            );
        } else {
            let mut blocked = common_prefix;
            blocked.push(Instruction::SwapSlots(SideOne));
            assert_branches_eq(&branches, &[(100.0, blocked)], "gen8+ skill swap prankster");
        }
    }

    #[test]
    fn protect_substitute_and_prankster_suppression_controls_in_doubles() {
        let mut shielded = battle(Choices::SLEEPTALK, (SideTwo, P0));
        let user = &mut shielded.side_one.pokemon[P0];
        user.status = PokemonStatus::SLEEP;
        user.rest_turns = 2;
        user.replace_move(M1, Choices::TACKLE);
        let contact_damage = user.maxhp / 8;
        shielded.side_two.pokemon[P0].replace_move(M0, Choices::SPIKYSHIELD);
        shielded.side_two.pokemon[P0].moves[&M0].pp = 12;
        shielded.side_two.pokemon[P1].hp = 0;
        let shield_branches = run_actions(
            &mut shielded,
            [
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::None,
                },
                SlotChoice::NONE,
            ],
            [
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::None,
                },
                SlotChoice::NONE,
            ],
        );
        assert_branches_eq(
            &shield_branches,
            &[(
                100.0,
                vec![
                    spent_pp(SideTwo),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideTwo,
                        volatile_status: PokemonVolatileStatus::SPIKYSHIELD,
                    }),
                    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                        side_ref: SideOne,
                    }),
                    spent_pp(SideOne),
                    Instruction::Heal(HealInstruction {
                        side_ref: SideOne,
                        heal_amount: -contact_damage,
                    }),
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: SideTwo,
                        volatile_status: PokemonVolatileStatus::SPIKYSHIELD,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideTwo,
                        side_condition: PokemonSideCondition::Protect,
                        amount: 1,
                    }),
                ],
            )],
            "spiky shield doubles",
        );

        let mut sub_dark = battle(Choices::PARTINGSHOT, (SideTwo, P0));
        sub_dark
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        sub_dark.side_two.substitute_health = 50;
        assert_branches_eq(
            &turn(&mut sub_dark, SlotTarget::Foe(0)),
            &[(100.0, vec![spent_pp(SideOne)])],
            "sub dark doubles",
        );

        let mut sub_ally = battle(Choices::HELPINGHAND, (SideOne, P1));
        sub_ally
            .side_one
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        sub_ally.side_one.slot_b.as_mut().unwrap().substitute_health = 50;
        sub_ally.side_one.pokemon[P1].replace_move(M0, Choices::SPLASH);
        sub_ally.side_one.pokemon[P1].moves[&M0].pp = 12;
        let ally_branches = run_actions(
            &mut sub_ally,
            [
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::Own(1),
                },
                SlotChoice {
                    choice: MoveChoice::Move(M0),
                    target: SlotTarget::None,
                },
            ],
            [SlotChoice::NONE; 2],
        );
        assert_branches_eq(
            &ally_branches,
            &[(
                100.0,
                vec![
                    spent_pp(SideOne),
                    Instruction::SwapSlots(SideOne),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideOne,
                        volatile_status: PokemonVolatileStatus::HELPINGHAND,
                    }),
                    spent_pp(SideOne),
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: SideOne,
                        volatile_status: PokemonVolatileStatus::HELPINGHAND,
                    }),
                    Instruction::SwapSlots(SideOne),
                ],
            )],
            "sub ally helping hand",
        );

        let mut gas = battle(Choices::THUNDERWAVE, (SideTwo, P0));
        gas.side_two.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
        assert_branches_eq(
            &turn(&mut gas, SlotTarget::Foe(0)),
            &[
                (10.0, vec![spent_pp(SideOne)]),
                (
                    90.0,
                    vec![
                        spent_pp(SideOne),
                        Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: SideTwo,
                            pokemon_index: P0,
                            old_status: PokemonStatus::NONE,
                            new_status: PokemonStatus::PARALYZE,
                        }),
                    ],
                ),
            ],
            "neutralizing gas doubles",
        );

        if cfg!(any(feature = "gen9", feature = "champions")) {
            gas.side_one.pokemon[P0].item = Items::ABILITYSHIELD;
            assert_branches_eq(
                &turn(&mut gas, SlotTarget::Foe(0)),
                &[(100.0, vec![spent_pp(SideOne)])],
                "ability shield doubles",
            );
        }

        let mut gastro = battle(Choices::THUNDERWAVE, (SideTwo, P0));
        gastro
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::GASTROACID);
        assert_branches_eq(
            &turn(&mut gastro, SlotTarget::Foe(0)),
            &[
                (10.0, vec![spent_pp(SideOne)]),
                (
                    90.0,
                    vec![
                        spent_pp(SideOne),
                        Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: SideTwo,
                            pokemon_index: P0,
                            old_status: PokemonStatus::NONE,
                            new_status: PokemonStatus::PARALYZE,
                        }),
                    ],
                ),
            ],
            "gastro acid doubles",
        );
    }
}

#[test]
fn encored_move_boost_comes_from_the_new_move_only_in_champions() {
    let champions = cfg!(feature = "champions");
    for (chosen, encored, foe_type, hits) in [
        (
            Choices::CALMMIND,
            Choices::THUNDERWAVE,
            PokemonType::DARK,
            false,
        ),
        (
            Choices::CALMMIND,
            Choices::THUNDERWAVE,
            PokemonType::NORMAL,
            true,
        ),
        (
            Choices::TACKLE,
            Choices::THUNDERWAVE,
            PokemonType::DARK,
            !champions,
        ),
        (
            Choices::CALMMIND,
            Choices::TACKLE,
            PokemonType::DARK,
            champions,
        ),
        (
            Choices::CALMMIND,
            Choices::TACKLE,
            PokemonType::NORMAL,
            true,
        ),
    ] {
        let mut state = singles(chosen, foe_type);
        state.side_one.get_active().replace_move(M1, encored);
        state.side_one.last_used_move = LastUsedMove::Move(M1);
        let foe = state.side_two.get_active();
        foe.ability = Abilities::PRANKSTER;
        foe.speed = 200;
        foe.replace_move(M0, Choices::ENCORE);
        let foe_was_hit = play(&mut state).iter().any(|branch| {
            branch.instruction_list.iter().any(|instruction| {
                matches!(
                    instruction,
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        ..
                    }) | Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        ..
                    })
                )
            })
        });
        assert_eq!(
            foe_was_hit, hits,
            "{:?} replaced by {:?} against {:?}",
            chosen, encored, foe_type
        );
    }
}
