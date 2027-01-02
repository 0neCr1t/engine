#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeItemInstruction, ChangeSideConditionInstruction, ChangeStatusInstruction,
    DamageInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions,
};
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition, PokemonStatus,
    PokemonType, SideReference, State,
};

use SideReference::{SideOne, SideTwo};

const MOVES: [Choices; 13] = [
    Choices::SEISMICTOSS,
    Choices::NIGHTSHADE,
    Choices::SUPERFANG,
    Choices::RUINATION,
    Choices::NATURESMADNESS,
    Choices::ENDEAVOR,
    Choices::FINALGAMBIT,
    Choices::PAINSPLIT,
    Choices::TRICK,
    Choices::SWITCHEROO,
    Choices::RAPIDSPIN,
    Choices::MORTALSPIN,
    Choices::DEFOG,
];

fn battle(attack: Choices, reply: Choices) -> State {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.hp = 30;
    attacker.level = 50;
    attacker.item = Items::SILKSCARF;
    attacker.replace_move(PokemonMoveIndex::M0, attack);
    let defender = state.side_two.get_active();
    defender.types.0 = PokemonType::WATER;
    defender.item = Items::CHARCOAL;
    defender.replace_move(PokemonMoveIndex::M0, reply);
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_two.side_conditions.stealth_rock = 1;
    state
}

fn run_turn(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_instructions_from_move_pair(state, &action, &action, false);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn shielded(shield: PokemonVolatileStatus, effects: Vec<Instruction>) -> Vec<StateInstructions> {
    let mut instructions = vec![Instruction::ApplyVolatileStatus(
        ApplyVolatileStatusInstruction {
            side_ref: SideTwo,
            volatile_status: shield,
        },
    )];
    instructions.extend(effects);
    instructions.extend([
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: SideTwo,
            volatile_status: shield,
        }),
        Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: SideTwo,
            side_condition: PokemonSideCondition::Protect,
            amount: 1,
        }),
    ]);
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list: instructions,
    }]
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn change_item(side_ref: SideReference, current_item: Items, new_item: Items) -> Instruction {
    Instruction::ChangeItem(ChangeItemInstruction {
        side_ref,
        current_item,
        new_item,
    })
}

fn remove_stealth_rock(side_ref: SideReference) -> Instruction {
    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
        side_ref,
        side_condition: PokemonSideCondition::Stealthrock,
        amount: -1,
    })
}

fn status_move_effects(attack: Choices) -> Vec<Instruction> {
    match attack {
        Choices::PAINSPLIT => vec![damage(SideOne, -35), damage(SideTwo, 35)],
        Choices::TRICK | Choices::SWITCHEROO => vec![
            change_item(SideOne, Items::SILKSCARF, Items::CHARCOAL),
            change_item(SideTwo, Items::CHARCOAL, Items::SILKSCARF),
        ],
        Choices::DEFOG => vec![
            Instruction::Boost(BoostInstruction {
                side_ref: SideTwo,
                stat: PokemonBoostableStat::Evasion,
                amount: -1,
            }),
            remove_stealth_rock(SideOne),
            remove_stealth_rock(SideTwo),
        ],
        _ => unreachable!(),
    }
}

fn spiky_shield_damage() -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref: SideOne,
        heal_amount: -12,
    })
}

#[test]
fn protect_blocks_effects_that_depend_on_the_move_id() {
    for attack in MOVES {
        for status in [PokemonStatus::NONE, PokemonStatus::PARALYZE] {
            let mut state = battle(attack, Choices::PROTECT);
            state.side_one.get_active().status = status;

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(PokemonVolatileStatus::PROTECT, vec![]),
                "{attack:?} {status:?}"
            );
        }
    }
}

fn attacker_boost(stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref: SideOne,
        stat,
        amount,
    })
}

fn attacker_status(new_status: PokemonStatus) -> Instruction {
    Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::NONE,
        new_status,
    })
}

fn contact_shields() -> [(Choices, PokemonVolatileStatus, Instruction); 6] {
    let kings_shield_drop = if cfg!(any(feature = "gen6", feature = "gen7")) {
        -2
    } else {
        -1
    };
    [
        (
            Choices::SPIKYSHIELD,
            PokemonVolatileStatus::SPIKYSHIELD,
            spiky_shield_damage(),
        ),
        (
            Choices::BANEFULBUNKER,
            PokemonVolatileStatus::BANEFULBUNKER,
            attacker_status(PokemonStatus::POISON),
        ),
        (
            Choices::BURNINGBULWARK,
            PokemonVolatileStatus::BURNINGBULWARK,
            attacker_status(PokemonStatus::BURN),
        ),
        (
            Choices::SILKTRAP,
            PokemonVolatileStatus::SILKTRAP,
            attacker_boost(PokemonBoostableStat::Speed, -1),
        ),
        (
            Choices::KINGSSHIELD,
            PokemonVolatileStatus::KINGSSHIELD,
            attacker_boost(PokemonBoostableStat::Attack, kings_shield_drop),
        ),
        (
            Choices::OBSTRUCT,
            PokemonVolatileStatus::OBSTRUCT,
            attacker_boost(PokemonBoostableStat::Defense, -2),
        ),
    ]
}

fn with_status_damage(mut effects: Vec<Instruction>) -> Vec<Instruction> {
    if let Instruction::ChangeStatus(change) = &effects[0] {
        let burn = change.new_status == PokemonStatus::BURN;
        let weak_burn = !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));
        effects.push(damage(SideOne, if burn && weak_burn { 6 } else { 12 }));
    }
    effects
}

#[test]
fn contact_shields_block_the_move_and_only_punish_the_attacker() {
    for (shield, volatile_status, punishment) in contact_shields() {
        for attack in [
            Choices::SEISMICTOSS,
            Choices::SUPERFANG,
            Choices::ENDEAVOR,
            Choices::RAPIDSPIN,
            Choices::MORTALSPIN,
            Choices::CRUNCH,
        ] {
            let mut state = battle(attack, shield);

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(
                    volatile_status,
                    with_status_damage(vec![punishment.clone()])
                ),
                "{attack:?} into {shield:?}"
            );
        }
        for attack in [
            Choices::NIGHTSHADE,
            Choices::RUINATION,
            Choices::NATURESMADNESS,
            Choices::FINALGAMBIT,
            Choices::EARTHQUAKE,
        ] {
            let mut state = battle(attack, shield);

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(volatile_status, vec![]),
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn a_contact_move_that_fails_before_the_shield_is_not_punished() {
    for (attack, weather) in [
        (Choices::SUCKERPUNCH, Weather::NONE),
        (Choices::STEELROLLER, Weather::NONE),
        (Choices::COUNTER, Weather::NONE),
        (Choices::COMEUPPANCE, Weather::NONE),
        (Choices::FIREPUNCH, Weather::HEAVYRAIN),
        (Choices::AQUAJET, Weather::HARSHSUN),
    ] {
        for (shield, volatile_status, _) in contact_shields() {
            let mut state = battle(attack, shield);
            state.weather.weather_type = weather;
            state.weather.turns_remaining = -1;

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(volatile_status, vec![]),
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn damage_from_an_earlier_turn_does_not_let_a_shield_punish_counter() {
    for attack in [Choices::COUNTER, Choices::COMEUPPANCE] {
        for (shield, volatile_status, _) in contact_shields() {
            let mut state = battle(attack, shield);
            state.side_two.damage_dealt.damage = 40;
            state.set_conditional_mechanics();
            let mut expected = shielded(volatile_status, vec![]);
            expected[0].instruction_list.insert(
                0,
                Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                    side_ref: SideTwo,
                    damage_change: -40,
                }),
            );

            let branches = run_turn(&mut state);

            assert_eq!(branches, expected, "{attack:?} into {shield:?}");
        }
    }
}

#[test]
fn a_contact_move_that_reaches_the_shield_is_still_punished() {
    for (attack, terrain, weather) in [
        (Choices::STEELROLLER, Terrain::GRASSYTERRAIN, Weather::NONE),
        (Choices::FIREPUNCH, Terrain::NONE, Weather::HARSHSUN),
        (Choices::AQUAJET, Terrain::NONE, Weather::HEAVYRAIN),
    ] {
        let mut state = battle(attack, Choices::KINGSSHIELD);
        state.terrain.terrain_type = terrain;
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;
        let (_, volatile_status, punishment) = contact_shields()[4].clone();

        let branches = run_turn(&mut state);

        assert_eq!(
            branches,
            shielded(volatile_status, vec![punishment]),
            "{attack:?}"
        );
    }
}

#[test]
fn status_moves_stop_at_spiky_shield_and_baneful_bunker_but_not_at_attack_only_shields() {
    for attack in [
        Choices::PAINSPLIT,
        Choices::TRICK,
        Choices::SWITCHEROO,
        Choices::DEFOG,
    ] {
        for (shield, volatile_status, blocked) in [
            (
                Choices::SPIKYSHIELD,
                PokemonVolatileStatus::SPIKYSHIELD,
                true,
            ),
            (
                Choices::BANEFULBUNKER,
                PokemonVolatileStatus::BANEFULBUNKER,
                true,
            ),
            (Choices::SILKTRAP, PokemonVolatileStatus::SILKTRAP, false),
            (
                Choices::BURNINGBULWARK,
                PokemonVolatileStatus::BURNINGBULWARK,
                false,
            ),
            (
                Choices::KINGSSHIELD,
                PokemonVolatileStatus::KINGSSHIELD,
                false,
            ),
            (Choices::OBSTRUCT, PokemonVolatileStatus::OBSTRUCT, false),
        ] {
            let mut state = battle(attack, shield);
            let effects = if blocked {
                vec![]
            } else {
                status_move_effects(attack)
            };

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(volatile_status, effects),
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn growl_goes_through_attack_only_shields() {
    for (shield, volatile_status) in [
        (Choices::SILKTRAP, PokemonVolatileStatus::SILKTRAP),
        (
            Choices::BURNINGBULWARK,
            PokemonVolatileStatus::BURNINGBULWARK,
        ),
        (Choices::KINGSSHIELD, PokemonVolatileStatus::KINGSSHIELD),
        (Choices::OBSTRUCT, PokemonVolatileStatus::OBSTRUCT),
    ] {
        let mut state = battle(Choices::GROWL, shield);
        let attack_drop = Instruction::Boost(BoostInstruction {
            side_ref: SideTwo,
            stat: PokemonBoostableStat::Attack,
            amount: -1,
        });

        let branches = run_turn(&mut state);

        assert_eq!(
            branches,
            shielded(volatile_status, vec![attack_drop]),
            "Growl into {shield:?}"
        );
    }
}

#[test]
fn effects_that_depend_on_the_move_id_still_resolve_without_protect() {
    for attack in MOVES {
        let mut state = battle(attack, Choices::SPLASH);
        let expected = match attack {
            Choices::SEISMICTOSS
            | Choices::NIGHTSHADE
            | Choices::SUPERFANG
            | Choices::RUINATION
            | Choices::NATURESMADNESS => vec![damage(SideTwo, 50)],
            Choices::ENDEAVOR => vec![damage(SideTwo, 70)],
            Choices::FINALGAMBIT => vec![damage(SideTwo, 30), damage(SideOne, 30)],
            Choices::RAPIDSPIN | Choices::MORTALSPIN => {
                let branches = run_turn(&mut state);
                assert!(branches.iter().all(|branch| branch
                    .instruction_list
                    .contains(&remove_stealth_rock(SideOne))));
                continue;
            }
            _ => status_move_effects(attack),
        };

        let branches = run_turn(&mut state);

        let hit = &branches.last().unwrap().instruction_list;
        assert_eq!(hit, &expected, "{attack:?}");
    }
}

#[test]
fn spiky_shield_damages_the_attacker_once_per_move() {
    for attack in [
        Choices::TACKLE,
        Choices::DOUBLEKICK,
        Choices::DOUBLEHIT,
        Choices::FURYSWIPES,
    ] {
        for accuracy_boost in [0, -6] {
            let mut state = battle(attack, Choices::SPIKYSHIELD);
            state.side_one.accuracy_boost = accuracy_boost;

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(
                    PokemonVolatileStatus::SPIKYSHIELD,
                    vec![spiky_shield_damage()]
                ),
                "{attack:?} {accuracy_boost}"
            );
        }
    }
}

#[test]
fn multi_hit_moves_still_hit_several_times_without_protect() {
    for (attack, hits) in [
        (Choices::TACKLE, 1),
        (Choices::DOUBLEKICK, 2),
        (Choices::DOUBLEHIT, 2),
        (Choices::FURYSWIPES, 3),
    ] {
        let mut state = battle(attack, Choices::SPLASH);

        let branches = run_turn(&mut state);

        let most_hits = branches
            .iter()
            .map(|branch| {
                branch
                    .instruction_list
                    .iter()
                    .filter(|instruction| {
                        matches!(instruction, Instruction::Damage(hit) if hit.side_ref == SideTwo)
                    })
                    .count()
            })
            .max();
        assert_eq!(most_hits, Some(hits), "{attack:?}");
    }
}

#[test]
fn a_protected_high_jump_kick_still_crashes() {
    let mut state = battle(Choices::HIGHJUMPKICK, Choices::PROTECT);

    let branches = run_turn(&mut state);

    assert_eq!(
        branches,
        shielded(PokemonVolatileStatus::PROTECT, vec![damage(SideOne, 30)])
    );
}

#[test]
fn thunder_wave_and_screech_only_stop_at_shields_that_block_status() {
    for (shield, blocked) in [
        (Choices::PROTECT, true),
        (Choices::SPIKYSHIELD, true),
        (Choices::BANEFULBUNKER, true),
        (Choices::SILKTRAP, false),
        (Choices::BURNINGBULWARK, false),
        (Choices::KINGSSHIELD, false),
        (Choices::OBSTRUCT, false),
    ] {
        for (attack, effect) in [
            (
                Choices::THUNDERWAVE,
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideTwo,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                }),
            ),
            (
                Choices::SCREECH,
                Instruction::Boost(BoostInstruction {
                    side_ref: SideTwo,
                    stat: PokemonBoostableStat::Defense,
                    amount: -2,
                }),
            ),
        ] {
            let mut state = battle(attack, shield);

            let branches = run_turn(&mut state);

            assert_eq!(
                branches
                    .iter()
                    .any(|branch| branch.instruction_list.contains(&effect)),
                !blocked,
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn every_shield_shares_the_streak_of_protect() {
    let success_chance = |shield| {
        let mut state = battle(Choices::SPLASH, shield);
        state.side_two.side_conditions.protect = 1;
        run_turn(&mut state)
            .iter()
            .filter(|branch| {
                branch
                    .instruction_list
                    .iter()
                    .any(|instruction| matches!(instruction, Instruction::ApplyVolatileStatus(_)))
            })
            .map(|branch| branch.percentage)
            .collect::<Vec<_>>()
    };
    let protect = success_chance(Choices::PROTECT);
    assert_eq!(protect.len(), 1);
    assert!(protect[0] < 100.0);

    for (shield, _, _) in contact_shields() {
        assert_eq!(success_chance(shield), protect, "{shield:?}");
    }
}

#[test]
fn kings_shield_and_obstruct_fail_when_the_foe_switches() {
    for shield in [Choices::KINGSSHIELD, Choices::OBSTRUCT] {
        let mut state = battle(Choices::SPLASH, shield);
        state.side_one.side_conditions.stealth_rock = 0;

        let branches = generate_instructions_from_move_pair(
            &mut state,
            &MoveChoice::Switch(PokemonIndex::P1),
            &MoveChoice::Move(PokemonMoveIndex::M0),
            false,
        );

        assert_eq!(branches.len(), 1);
        assert!(
            branches[0].instruction_list.iter().all(|instruction| {
                !matches!(
                    instruction,
                    Instruction::ApplyVolatileStatus(_) | Instruction::ChangeSideCondition(_)
                )
            }),
            "{:?}",
            shield
        );
    }
}

#[test]
fn a_crash_move_takes_the_effect_of_the_shield_before_the_crash() {
    for attack in [
        Choices::HIGHJUMPKICK,
        Choices::JUMPKICK,
        Choices::AXEKICK,
        Choices::SUPERCELLSLAM,
    ] {
        for (shield, volatile_status, punishment) in contact_shields() {
            let mut state = battle(attack, shield);
            state.side_one.get_active().hp = 100;

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(
                    volatile_status,
                    with_status_damage(vec![punishment, damage(SideOne, 50)])
                ),
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn an_attacker_that_faints_from_spiky_shield_does_not_crash() {
    let mut state = battle(Choices::HIGHJUMPKICK, Choices::SPIKYSHIELD);
    state.side_one.get_active().hp = 12;

    let branches = run_turn(&mut state);

    assert_eq!(
        branches,
        shielded(
            PokemonVolatileStatus::SPIKYSHIELD,
            vec![spiky_shield_damage()]
        )
    );
}

const TYPE_IMMUNITY_PRECEDES_PROTECT: bool =
    cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));

#[test]
fn contact_shields_punish_an_ineffective_attack_since_gen7() {
    for (attack, immune_type) in [
        (Choices::THUNDERPUNCH, PokemonType::GROUND),
        (Choices::TACKLE, PokemonType::GHOST),
        (Choices::SEISMICTOSS, PokemonType::GHOST),
        (Choices::SUPERFANG, PokemonType::GHOST),
        (Choices::ENDEAVOR, PokemonType::GHOST),
        (Choices::DRILLRUN, PokemonType::FLYING),
    ] {
        for (shield, volatile_status, punishment) in contact_shields() {
            let mut state = battle(attack, shield);
            state.side_two.get_active().types.0 = immune_type;
            let effects = if TYPE_IMMUNITY_PRECEDES_PROTECT {
                vec![]
            } else {
                with_status_damage(vec![punishment])
            };

            let branches = run_turn(&mut state);

            assert_eq!(
                branches,
                shielded(volatile_status, effects),
                "{attack:?} into {shield:?}"
            );
        }
    }
}

#[test]
fn an_ineffective_crash_move_still_crashes_against_a_shield() {
    let mut state = battle(Choices::HIGHJUMPKICK, Choices::SPIKYSHIELD);
    state.side_one.get_active().hp = 100;
    state.side_two.get_active().types.0 = PokemonType::GHOST;
    let mut effects = vec![damage(SideOne, 50)];
    if !TYPE_IMMUNITY_PRECEDES_PROTECT {
        effects.insert(0, spiky_shield_damage());
    }

    let branches = run_turn(&mut state);

    assert_eq!(
        branches,
        shielded(PokemonVolatileStatus::SPIKYSHIELD, effects)
    );
}

#[test]
fn scrappy_and_grounding_let_a_shield_punish_in_every_generation() {
    for (attack, attacker_ability, defender_type, defender_item) in [
        (
            Choices::TACKLE,
            Abilities::SCRAPPY,
            PokemonType::GHOST,
            Items::NONE,
        ),
        (
            Choices::DRILLRUN,
            Abilities::NONE,
            PokemonType::FLYING,
            Items::IRONBALL,
        ),
    ] {
        let mut state = battle(attack, Choices::SPIKYSHIELD);
        state.side_one.get_active().ability = attacker_ability;
        let defender = state.side_two.get_active();
        defender.types.0 = defender_type;
        defender.item = defender_item;

        let branches = run_turn(&mut state);

        assert_eq!(
            branches,
            shielded(
                PokemonVolatileStatus::SPIKYSHIELD,
                vec![spiky_shield_damage()]
            ),
            "{attack:?}"
        );
    }
}

#[test]
fn an_ineffective_attack_without_contact_or_without_a_shield_has_no_effect() {
    let mut state = battle(Choices::THUNDERBOLT, Choices::SPIKYSHIELD);
    state.side_two.get_active().types.0 = PokemonType::GROUND;

    let branches = run_turn(&mut state);

    assert_eq!(
        branches,
        shielded(PokemonVolatileStatus::SPIKYSHIELD, vec![])
    );

    for attack in [Choices::THUNDERBOLT, Choices::THUNDERPUNCH] {
        let mut state = battle(attack, Choices::SPLASH);
        state.side_two.get_active().types.0 = PokemonType::GROUND;

        let branches = run_turn(&mut state);

        assert_eq!(branches, vec![StateInstructions::default()], "{attack:?}");
    }
}

#[test]
fn psychic_terrain_stops_a_priority_move_before_the_shield() {
    let mut state = battle(Choices::QUICKATTACK, Choices::SPIKYSHIELD);
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 5;

    let branches = run_turn(&mut state);

    assert_eq!(
        branches,
        shielded(
            PokemonVolatileStatus::SPIKYSHIELD,
            vec![Instruction::DecrementTerrainTurnsRemaining]
        )
    );
}

#[test]
fn state_text_keeps_the_obstruct_volatile() {
    let mut state = battle(Choices::TACKLE, Choices::OBSTRUCT);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::OBSTRUCT);

    let text = state.serialize();
    let loaded = State::deserialize(&text);

    assert!(text.contains("=OBSTRUCT:="));
    assert!(loaded
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::OBSTRUCT));
}

#[test]
fn protect_stops_forced_switches_before_gen6() {
    let drags = !cfg!(any(feature = "gen4", feature = "gen5"));
    for attack in [Choices::ROAR, Choices::WHIRLWIND] {
        let mut state = battle(attack, Choices::PROTECT);

        let branches = run_turn(&mut state);

        if drags {
            assert!(
                branches.iter().all(|branch| branch.instruction_list.iter().any(
                    |instruction| matches!(instruction, Instruction::Switch(s) if s.side_ref == SideTwo)
                )),
                "{:?}: {:?}",
                attack,
                branches
            );
        } else {
            assert_eq!(
                branches,
                shielded(PokemonVolatileStatus::PROTECT, vec![]),
                "{attack:?}"
            );
        }
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
fn punch(
    attack: Choices,
    item: Items,
    ability: Abilities,
    defender_ability: Abilities,
    reply: Choices,
) -> Vec<StateInstructions> {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.ability = ability;
    attacker.item = item;
    attacker.replace_move(PokemonMoveIndex::M0, attack);
    let defender = state.side_two.get_active();
    defender.ability = defender_ability;
    defender.replace_move(PokemonMoveIndex::M0, reply);
    run_turn(&mut state)
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn punching_glove_stops_unseen_fist_from_piercing_protect() {
    let (mach_punch, tackle) = if cfg!(feature = "champions") {
        (15, 12)
    } else {
        (64, 48)
    };
    for (attack, item, effects) in [
        (Choices::MACHPUNCH, Items::PUNCHINGGLOVE, vec![]),
        (
            Choices::MACHPUNCH,
            Items::NONE,
            vec![damage(SideTwo, mach_punch)],
        ),
        (
            Choices::TACKLE,
            Items::PUNCHINGGLOVE,
            vec![damage(SideTwo, tackle)],
        ),
    ] {
        let branches = punch(
            attack,
            item,
            Abilities::UNSEENFIST,
            Abilities::NONE,
            Choices::PROTECT,
        );

        assert_eq!(
            branches,
            shielded(PokemonVolatileStatus::PROTECT, effects),
            "{attack:?} with {item:?}"
        );
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn punching_glove_removes_contact_before_any_ability_reads_it() {
    let gloved = |ability, defender_ability| {
        punch(
            Choices::MACHPUNCH,
            Items::PUNCHINGGLOVE,
            ability,
            defender_ability,
            Choices::SPLASH,
        )
    };
    let plain = gloved(Abilities::NONE, Abilities::NONE);
    for (ability, defender_ability) in [
        (Abilities::TOUGHCLAWS, Abilities::NONE),
        (Abilities::POISONTOUCH, Abilities::NONE),
        (Abilities::NONE, Abilities::FLUFFY),
        (Abilities::NONE, Abilities::STATIC),
        (Abilities::NONE, Abilities::FLAMEBODY),
        (Abilities::NONE, Abilities::POISONPOINT),
        (Abilities::NONE, Abilities::EFFECTSPORE),
        (Abilities::NONE, Abilities::GOOEY),
        (Abilities::NONE, Abilities::TANGLINGHAIR),
    ] {
        assert_eq!(
            gloved(ability, defender_ability),
            plain,
            "{ability:?} into {defender_ability:?}"
        );
    }
}
