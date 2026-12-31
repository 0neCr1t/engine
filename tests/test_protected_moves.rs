#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeStatusInstruction, DamageInstruction, HealInstruction,
    Instruction, RemoveVolatileStatusInstruction, StateInstructions,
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
        Choices::DEFOG => vec![remove_stealth_rock(SideOne), remove_stealth_rock(SideTwo)],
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

#[test]
fn contact_shields_block_the_move_and_only_punish_the_attacker() {
    let shields = [
        (
            Choices::SPIKYSHIELD,
            PokemonVolatileStatus::SPIKYSHIELD,
            spiky_shield_damage(),
        ),
        (
            Choices::BANEFULBUNKER,
            PokemonVolatileStatus::BANEFULBUNKER,
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::POISON,
            }),
        ),
        (
            Choices::BURNINGBULWARK,
            PokemonVolatileStatus::BURNINGBULWARK,
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::BURN,
            }),
        ),
        (
            Choices::SILKTRAP,
            PokemonVolatileStatus::SILKTRAP,
            Instruction::Boost(BoostInstruction {
                side_ref: SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: -1,
            }),
        ),
    ];
    for (shield, volatile_status, punishment) in shields {
        for attack in [
            Choices::SEISMICTOSS,
            Choices::SUPERFANG,
            Choices::ENDEAVOR,
            Choices::RAPIDSPIN,
            Choices::MORTALSPIN,
        ] {
            let mut state = battle(attack, shield);
            let residual = match &punishment {
                Instruction::ChangeStatus(change) => {
                    let burn = change.new_status == PokemonStatus::BURN;
                    let weak_burn =
                        !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));
                    Some(damage(SideOne, if burn && weak_burn { 6 } else { 12 }))
                }
                _ => None,
            };

            let branches = run_turn(&mut state);

            let mut expected = shielded(volatile_status, vec![punishment.clone()]);
            let instructions = &mut expected[0].instruction_list;
            instructions.splice(2..2, residual);
            assert_eq!(branches, expected, "{attack:?} into {shield:?}");
        }
        for attack in [
            Choices::NIGHTSHADE,
            Choices::RUINATION,
            Choices::NATURESMADNESS,
            Choices::FINALGAMBIT,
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
