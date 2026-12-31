#![cfg(any(feature = "gen2", feature = "gen3"))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
#[cfg(feature = "gen3")]
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
#[cfg(feature = "gen3")]
use poke_engine::instruction::ChangeItemInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeSideConditionInstruction, DamageInstruction,
    DecrementPPInstruction, Instruction, RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{
    PokemonMoveIndex, PokemonSideCondition, PokemonStatus, PokemonType, SideReference, State,
};

const MOVES: &[Choices] = &[
    Choices::SEISMICTOSS,
    Choices::NIGHTSHADE,
    Choices::SUPERFANG,
    Choices::PAINSPLIT,
    Choices::RAPIDSPIN,
    #[cfg(feature = "gen3")]
    Choices::ENDEAVOR,
    #[cfg(feature = "gen3")]
    Choices::TRICK,
];

const PROTECTABLE_STATUS_MOVES: &[Choices] = &[
    Choices::ROAR,
    Choices::WHIRLWIND,
    #[cfg(feature = "gen3")]
    Choices::BLOCK,
    #[cfg(feature = "gen3")]
    Choices::MEANLOOK,
    #[cfg(feature = "gen3")]
    Choices::SPIDERWEB,
];

fn run_turn(
    attack: Choices,
    reply: Choices,
    attacker_status: PokemonStatus,
) -> Vec<StateInstructions> {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.hp = 30;
    attacker.level = 50;
    attacker.status = attacker_status;
    attacker.replace_move(PokemonMoveIndex::M0, attack);
    attacker.moves[&PokemonMoveIndex::M0].pp = 5;
    let defender = state.side_two.get_active();
    defender.types.0 = PokemonType::FIRE;
    defender.replace_move(PokemonMoveIndex::M0, reply);
    #[cfg(feature = "gen3")]
    if attack == Choices::TRICK {
        state.side_one.get_active().item = Items::SILKSCARF;
        state.side_two.get_active().item = Items::CHARCOAL;
    }
    state.side_one.side_conditions.spikes = 1;

    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);
    let branches = generate_instructions_from_move_pair(&mut state, &action, &action, false);

    assert_eq!(format!("{state:?}"), before, "{attack:?} into {reply:?}");
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before, "{attack:?} into {reply:?}");
    }
    branches
}

const ATTACK_PP: Instruction = Instruction::DecrementPP(DecrementPPInstruction {
    side_ref: SideReference::SideOne,
    move_index: PokemonMoveIndex::M0,
    amount: 1,
});

#[test]
fn protect_blocks_move_specific_effects() {
    let expected = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
            ATTACK_PP,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideReference::SideTwo,
                side_condition: PokemonSideCondition::Protect,
                amount: 1,
            }),
        ],
    }];
    let mut failures = Vec::new();
    for &attack in MOVES.iter().chain(PROTECTABLE_STATUS_MOVES) {
        for status in [PokemonStatus::NONE, PokemonStatus::PARALYZE] {
            let actual = run_turn(attack, Choices::PROTECT, status);
            if actual != expected {
                failures.push((attack, status, actual));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "expected {:?}, got {:?}",
        expected,
        failures
    );
}

#[test]
fn move_specific_effects_still_resolve_without_protect() {
    let damage = |side_ref, damage_amount| {
        Instruction::Damage(DamageInstruction {
            side_ref,
            damage_amount,
        })
    };
    for &attack in MOVES {
        let mut instructions = vec![ATTACK_PP];
        instructions.extend(match attack {
            Choices::SEISMICTOSS | Choices::NIGHTSHADE | Choices::SUPERFANG => {
                vec![damage(SideReference::SideTwo, 50)]
            }
            Choices::PAINSPLIT => vec![
                damage(SideReference::SideOne, -35),
                damage(SideReference::SideTwo, 35),
            ],
            Choices::RAPIDSPIN => vec![
                damage(SideReference::SideTwo, 13),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -1,
                }),
            ],
            #[cfg(feature = "gen3")]
            Choices::ENDEAVOR => vec![damage(SideReference::SideTwo, 70)],
            #[cfg(feature = "gen3")]
            Choices::TRICK => vec![
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideOne,
                    current_item: Items::SILKSCARF,
                    new_item: Items::CHARCOAL,
                }),
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::CHARCOAL,
                    new_item: Items::SILKSCARF,
                }),
            ],
            _ => unreachable!(),
        });
        let mut expected = Vec::new();
        if attack == Choices::SUPERFANG {
            expected.push(StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![ATTACK_PP],
            });
        }
        expected.push(StateInstructions {
            percentage: if attack == Choices::SUPERFANG {
                90.0
            } else {
                100.0
            },
            instruction_list: instructions,
        });
        assert_eq!(
            run_turn(attack, Choices::SPLASH, PokemonStatus::NONE),
            expected,
            "{attack:?}"
        );
    }
}

#[cfg(feature = "gen2")]
#[test]
fn protect_does_not_block_trapping_moves() {
    let trapped = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status: PokemonVolatileStatus::TRAPPED,
    });
    for attack in [Choices::SPIDERWEB, Choices::MEANLOOK] {
        let branches = run_turn(attack, Choices::PROTECT, PokemonStatus::NONE);
        assert!(
            branches[0].instruction_list.contains(&trapped),
            "{:?}: {:?}",
            attack,
            branches
        );
    }
}
