#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
#[cfg(feature = "doubles")]
use poke_engine::decision::generate_instructions_from_side_actions;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
#[cfg(feature = "doubles")]
use poke_engine::engine::state::{SlotChoice, SlotTarget};
#[cfg(feature = "doubles")]
use poke_engine::instruction::DecrementPPInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeSideConditionInstruction,
    ChangeStatInstruction, ChangeType, DamageInstruction, FormeChangeInstruction, Instruction,
    RemoveVolatileStatusInstruction, SetSleepTurnsInstruction, StateInstructions,
    SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use poke_engine::state::ActiveSlot;
use poke_engine::state::{
    Pokemon, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonNature,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideReference, State,
};

const DELTA: i16 = if cfg!(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7"
)) {
    100
} else {
    90
};

const SHIELD_HIGH: i16 = 70 + DELTA;

const GEN6_OR_EARLIER: bool = cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));

const FULL_PARALYSIS_PCT: f32 = if cfg!(feature = "champions") {
    12.5
} else {
    25.0
};

fn aegislash(id: PokemonName, moves: [Choices; 4]) -> Pokemon {
    let mut pkmn = Pokemon::default();
    pkmn.id = id;
    pkmn.level = 50;
    pkmn.types = (PokemonType::STEEL, PokemonType::GHOST);
    pkmn.base_types = pkmn.types;
    pkmn.hp = 135;
    pkmn.maxhp = 135;
    pkmn.ability = Abilities::STANCECHANGE;
    pkmn.base_ability = Abilities::STANCECHANGE;
    pkmn.nature = PokemonNature::SERIOUS;
    pkmn.evs = (0, 0, 0, 0, 0, 0);
    pkmn.weight_kg = 53.0;
    let stats = pkmn.calculate_stats_from_base_stats();
    pkmn.attack = stats.1;
    pkmn.defense = stats.2;
    pkmn.special_attack = stats.3;
    pkmn.special_defense = stats.4;
    pkmn.speed = stats.5;
    for (index, move_id) in [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ]
    .iter()
    .zip(moves.iter().copied())
    {
        pkmn.replace_move(*index, move_id);
        pkmn.moves[index].pp = 16;
    }
    pkmn
}

fn slowbro(speed: i16, move_id: Choices) -> Pokemon {
    let mut pkmn = Pokemon::default();
    pkmn.id = PokemonName::SLOWBRO;
    pkmn.level = 50;
    pkmn.types = (PokemonType::WATER, PokemonType::PSYCHIC);
    pkmn.base_types = pkmn.types;
    pkmn.hp = 300;
    pkmn.maxhp = 300;
    pkmn.ability = Abilities::OBLIVIOUS;
    pkmn.base_ability = Abilities::OBLIVIOUS;
    pkmn.nature = PokemonNature::SERIOUS;
    pkmn.evs = (0, 0, 0, 0, 0, 0);
    pkmn.attack = 95;
    pkmn.defense = 130;
    pkmn.special_attack = 120;
    pkmn.special_defense = 100;
    pkmn.speed = speed;
    pkmn.replace_move(PokemonMoveIndex::M0, move_id);
    pkmn.moves[&PokemonMoveIndex::M0].pp = 20;
    pkmn
}

fn snorlax(speed: i16, move_id: Choices) -> Pokemon {
    let mut pkmn = Pokemon::default();
    pkmn.id = PokemonName::SNORLAX;
    pkmn.level = 50;
    pkmn.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
    pkmn.base_types = pkmn.types;
    pkmn.hp = 300;
    pkmn.maxhp = 300;
    pkmn.ability = Abilities::IMMUNITY;
    pkmn.base_ability = Abilities::IMMUNITY;
    pkmn.nature = PokemonNature::SERIOUS;
    pkmn.evs = (0, 0, 0, 0, 0, 0);
    pkmn.attack = 130;
    pkmn.defense = 85;
    pkmn.special_attack = 85;
    pkmn.special_defense = 130;
    pkmn.speed = speed;
    pkmn.replace_move(PokemonMoveIndex::M0, move_id);
    pkmn.moves[&PokemonMoveIndex::M0].pp = 20;
    pkmn
}

fn singles_battle(side_one_active: Pokemon, side_two_active: Pokemon) -> State {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P0] = side_one_active;
    state.side_one.pokemon[PokemonIndex::P1] = snorlax(40, Choices::SPLASH);
    state.side_two.pokemon[PokemonIndex::P0] = side_two_active;
    state.side_two.pokemon[PokemonIndex::P1] = snorlax(40, Choices::SPLASH);
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            side.pokemon[index].hp = 0;
        }
    }
    state
}

fn run_singles(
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

fn blade_instructions(side_ref: SideReference) -> Vec<Instruction> {
    vec![
        Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: PokemonName::AEGISLASHBLADE as i16 - PokemonName::AEGISLASH as i16,
        }),
        Instruction::ChangeAttack(ChangeStatInstruction {
            side_ref,
            amount: DELTA,
        }),
        Instruction::ChangeDefense(ChangeStatInstruction {
            side_ref,
            amount: -DELTA,
        }),
        Instruction::ChangeSpecialAttack(ChangeStatInstruction {
            side_ref,
            amount: DELTA,
        }),
        Instruction::ChangeSpecialDefense(ChangeStatInstruction {
            side_ref,
            amount: -DELTA,
        }),
    ]
}

fn shield_instructions(side_ref: SideReference) -> Vec<Instruction> {
    vec![
        Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: PokemonName::AEGISLASH as i16 - PokemonName::AEGISLASHBLADE as i16,
        }),
        Instruction::ChangeAttack(ChangeStatInstruction {
            side_ref,
            amount: -DELTA,
        }),
        Instruction::ChangeDefense(ChangeStatInstruction {
            side_ref,
            amount: DELTA,
        }),
        Instruction::ChangeSpecialAttack(ChangeStatInstruction {
            side_ref,
            amount: -DELTA,
        }),
        Instruction::ChangeSpecialDefense(ChangeStatInstruction {
            side_ref,
            amount: DELTA,
        }),
    ]
}

#[test]
fn stance_change_shadow_ball_switches_to_blade_and_exposes_blade_defenses() {
    let mut state = singles_battle(
        aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::SWORDSDANCE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::WATERGUN),
    );
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;

    let branches = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_shadow_ball = if cfg!(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7"
    )) {
        169
    } else {
        160
    };
    let expected_water_gun = 44;
    let mut expected = blade_instructions(SideReference::SideOne);
    expected.push(Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount: expected_shadow_ball,
    }));
    expected.push(Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount: expected_water_gun,
    }));
    let main = branches
        .iter()
        .find(|branch| branch.instruction_list == expected);
    assert!(main.is_some(), "branches: {:?}", branches);

    state.apply_instructions(&main.unwrap().instruction_list);
    let active = state.side_one.get_active_immutable();
    assert_eq!(active.id, PokemonName::AEGISLASHBLADE);
    assert_eq!(active.special_attack, SHIELD_HIGH);
    assert_eq!(active.special_defense, 70);

    let mut soaked = singles_battle(
        aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::NONE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );
    soaked.side_one.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
    soaked
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TYPECHANGE);
    let soaked_branches = run_singles(
        &mut soaked,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert!(soaked_branches.iter().all(|branch| {
        branch
            .instruction_list
            .contains(&Instruction::ChangeType(ChangeType {
                side_ref: SideReference::SideOne,
                new_types: (PokemonType::STEEL, PokemonType::GHOST),
                old_types: (PokemonType::WATER, PokemonType::TYPELESS),
            }))
            && branch
                .instruction_list
                .contains(&Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::TYPECHANGE,
                    },
                ))
    }));
    soaked.apply_instructions(&soaked_branches[0].instruction_list);
    assert_eq!(
        soaked.side_one.get_active_immutable().types,
        (PokemonType::STEEL, PokemonType::GHOST)
    );
    assert!(!soaked
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TYPECHANGE));
}

#[test]
fn stance_change_kings_shield_returns_to_shield_and_swords_dance_keeps_forme() {
    let mut state = singles_battle(
        aegislash(
            PokemonName::AEGISLASHBLADE,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::SWORDSDANCE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );
    state.side_two.get_active().ability = Abilities::NEUTRALIZINGGAS;
    state.side_two.get_active().base_ability = Abilities::NEUTRALIZINGGAS;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);

    let ks_branches = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    let mut expected = shield_instructions(SideReference::SideOne);
    expected.extend([
        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::KINGSSHIELD,
        }),
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::KINGSSHIELD,
        }),
        Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: SideReference::SideOne,
            side_condition: PokemonSideCondition::Protect,
            amount: 1,
        }),
    ]);
    assert_eq!(ks_branches.len(), 1);
    assert_eq!(ks_branches[0].instruction_list, expected);

    let sd_blade = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M2),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert_eq!(
        sd_blade,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 2,
            })],
        }]
    );

    state.apply_instructions(&ks_branches[0].instruction_list);
    assert_eq!(
        state.side_one.get_active_immutable().id,
        PokemonName::AEGISLASH
    );

    let sd_shield = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M2),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert_eq!(
        sd_shield,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Protect,
                    amount: -1,
                }),
            ],
        }]
    );
}

#[test]
fn stance_change_kings_shield_still_reverts_when_consecutive_protect_fails() {
    let mut state = singles_battle(
        aegislash(
            PokemonName::AEGISLASHBLADE,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::SWORDSDANCE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );
    state.side_one.side_conditions.protect = 1;

    let branches = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    assert_eq!(branches.len(), 2);
    for branch in &branches {
        let mut check = state.clone();
        check.apply_instructions(&branch.instruction_list);
        assert_eq!(
            check.side_one.get_active_immutable().id,
            PokemonName::AEGISLASH
        );
        assert_eq!(check.side_one.get_active_immutable().defense, SHIELD_HIGH);
    }
}

#[test]
fn stance_change_status_blocking_order_by_generation() {
    let mut paralyzed = singles_battle(
        aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::SLEEPTALK,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );
    paralyzed.side_one.get_active().status = PokemonStatus::PARALYZE;

    let par_branches = run_singles(
        &mut paralyzed,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let full_para = par_branches
        .iter()
        .find(|branch| (branch.percentage - FULL_PARALYSIS_PCT).abs() < 0.01)
        .expect("full paralysis branch");
    let expected_para = if GEN6_OR_EARLIER {
        blade_instructions(SideReference::SideOne)
    } else {
        vec![]
    };
    assert_eq!(full_para.instruction_list, expected_para);

    let mut asleep = singles_battle(
        aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::SLEEPTALK,
                Choices::NONE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );
    asleep.side_one.get_active().status = PokemonStatus::SLEEP;
    asleep.side_one.get_active().sleep_turns = 0;

    let sleep_branches = run_singles(
        &mut asleep,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    let mut expected_sleep = if GEN6_OR_EARLIER {
        blade_instructions(SideReference::SideOne)
    } else {
        vec![]
    };
    expected_sleep.push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        new_turns: 1,
        previous_turns: 0,
    }));
    assert_eq!(
        sleep_branches,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: expected_sleep,
        }]
    );

    let sleep_talk_branches = run_singles(
        &mut asleep,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert!(!sleep_talk_branches.is_empty());
    for branch in &sleep_talk_branches {
        let mut check = asleep.clone();
        check.apply_instructions(&branch.instruction_list);
        let expected_id = if GEN6_OR_EARLIER {
            PokemonName::AEGISLASH
        } else {
            PokemonName::AEGISLASHBLADE
        };
        assert_eq!(check.side_one.get_active_immutable().id, expected_id);
    }
}

#[test]
fn stance_change_reverts_to_shield_on_switch_out() {
    let mut state = singles_battle(
        aegislash(
            PokemonName::AEGISLASHBLADE,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::NONE,
                Choices::NONE,
            ],
        ),
        slowbro(50, Choices::SPLASH),
    );

    let branches = run_singles(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let mut expected = shield_instructions(SideReference::SideOne);
    expected.push(Instruction::Switch(SwitchInstruction {
        side_ref: SideReference::SideOne,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    }));
    assert_eq!(
        branches,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: expected,
        }]
    );

    state.apply_instructions(&branches[0].instruction_list);
    let benched = &state.side_one.pokemon[PokemonIndex::P0];
    assert_eq!(benched.id, PokemonName::AEGISLASH);
    assert_eq!(benched.attack, 70);
    assert_eq!(benched.defense, SHIELD_HIGH);
}

#[test]
fn transformed_pokemon_does_not_trigger_stance_change() {
    let mut mew = Pokemon::default();
    mew.id = PokemonName::MEW;
    mew.level = 50;
    mew.types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
    mew.base_types = mew.types;
    mew.hp = 200;
    mew.maxhp = 200;
    mew.ability = Abilities::SYNCHRONIZE;
    mew.base_ability = Abilities::SYNCHRONIZE;
    mew.speed = 120;
    mew.replace_move(PokemonMoveIndex::M0, Choices::TRANSFORM);
    mew.moves[&PokemonMoveIndex::M0].pp = 10;

    let mut state = singles_battle(
        mew,
        aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::SPLASH,
                Choices::NONE,
                Choices::NONE,
            ],
        ),
    );

    let transform = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M1),
    );
    assert_eq!(transform.len(), 1);
    state.apply_instructions(&transform[0].instruction_list);
    assert_eq!(
        state.side_one.get_active_immutable().id,
        PokemonName::AEGISLASH
    );

    let attack = run_singles(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M1),
    );
    for branch in &attack {
        assert!(!branch
            .instruction_list
            .iter()
            .any(|ins| matches!(ins, Instruction::FormeChange(_))));
        let mut check = state.clone();
        check.apply_instructions(&branch.instruction_list);
        assert_eq!(
            check.side_one.get_active_immutable().id,
            PokemonName::AEGISLASH
        );
    }

    let switch = run_singles(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M1),
    );
    assert_eq!(switch.len(), 1);
    state.apply_instructions(&switch[0].instruction_list);
    assert_eq!(
        state.side_one.pokemon[PokemonIndex::P0].id,
        PokemonName::MEW
    );
}

#[cfg(feature = "doubles")]
fn doubles_side(p0: Pokemon, p1: Pokemon, p2: Pokemon) -> Side {
    let mut side = Side::default();
    side.pokemon[PokemonIndex::P0] = p0;
    side.pokemon[PokemonIndex::P1] = p1;
    side.pokemon[PokemonIndex::P2] = p2;
    for index in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
        side.pokemon[index].hp = 0;
    }
    side.active_index = PokemonIndex::P0;
    side.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..Default::default()
    });
    side
}

#[cfg(feature = "doubles")]
fn doubles_battle(side_one: Side, side_two: Side) -> State {
    let mut state = State {
        side_one,
        side_two,
        ..Default::default()
    };
    state.set_conditional_mechanics();
    assert!(state.validate().is_ok());
    state
}

#[cfg(feature = "doubles")]
fn run_doubles(
    state: &mut State,
    side_one: [SlotChoice; 2],
    side_two: [SlotChoice; 2],
) -> Vec<StateInstructions> {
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

#[cfg(feature = "doubles")]
fn slot(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

#[cfg(feature = "doubles")]
#[test]
fn stance_change_doubles_both_slots_ally_hit_suppression_and_switch_out() {
    let idle = slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::None);
    for position in [0usize, 1usize] {
        let aegi = aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::KINGSSHIELD,
                Choices::SWORDSDANCE,
                Choices::NONE,
            ],
        );
        let mut partner = slowbro(40, Choices::SPLASH);
        partner.ability = Abilities::NEUTRALIZINGGAS;
        partner.base_ability = Abilities::NEUTRALIZINGGAS;
        let (p0, p1) = if position == 0 {
            (aegi, partner)
        } else {
            (partner, aegi)
        };
        let mut foe_slowbro = slowbro(50, Choices::WATERGUN);
        foe_slowbro.replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
        foe_slowbro.moves[&PokemonMoveIndex::M1].pp = 20;
        let foe_idle = [
            slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::None),
            idle,
        ];
        let mut state = doubles_battle(
            doubles_side(p0, p1, snorlax(30, Choices::SPLASH)),
            doubles_side(
                foe_slowbro,
                snorlax(35, Choices::SPLASH),
                snorlax(25, Choices::SPLASH),
            ),
        );
        let mut actions = [idle, idle];
        actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::Foe(0));
        let foe_actions = [
            slot(
                MoveChoice::Move(PokemonMoveIndex::M0),
                SlotTarget::Foe(position),
            ),
            idle,
        ];

        let branches = run_doubles(&mut state, actions, foe_actions);
        let expected_shadow_ball = if cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7"
        )) {
            168
        } else {
            160
        };
        let hit_branch = branches
            .iter()
            .find(|branch| {
                branch
                    .instruction_list
                    .contains(&Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: expected_shadow_ball,
                    }))
                    && !branch
                        .instruction_list
                        .iter()
                        .any(|ins| matches!(ins, Instruction::Boost(_)))
            })
            .expect("blade damage branch");

        state.apply_instructions(&hit_branch.instruction_list);
        let aegi_idx = if position == 0 {
            PokemonIndex::P0
        } else {
            PokemonIndex::P1
        };
        assert_eq!(
            state.side_one.pokemon[aegi_idx].id,
            PokemonName::AEGISLASHBLADE
        );
        assert_eq!(state.side_one.pokemon[aegi_idx].defense, 70);
        assert_eq!(state.side_one.pokemon[aegi_idx].hp, 135 - 44);

        let mut sd_actions = [idle, idle];
        sd_actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M2), SlotTarget::None);
        let sd_branches = run_doubles(&mut state, sd_actions, foe_idle);
        assert_eq!(sd_branches.len(), 1);
        assert!(!sd_branches[0]
            .instruction_list
            .iter()
            .any(|ins| matches!(ins, Instruction::FormeChange(_))));

        let mut ks_actions = [idle, idle];
        ks_actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::None);
        let ks_branches = run_doubles(&mut state, ks_actions, foe_idle);
        assert_eq!(ks_branches.len(), 1);
        state.apply_instructions(&ks_branches[0].instruction_list);
        assert_eq!(state.side_one.pokemon[aegi_idx].id, PokemonName::AEGISLASH);
        assert_eq!(state.side_one.pokemon[aegi_idx].defense, SHIELD_HIGH);

        let ally_target = if position == 0 {
            SlotTarget::Own(1)
        } else {
            SlotTarget::Own(0)
        };
        let mut ally_actions = [idle, idle];
        ally_actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M0), ally_target);
        let ally_branches = run_doubles(&mut state, ally_actions, foe_idle);
        let ally_hit = ally_branches
            .iter()
            .find(|branch| {
                branch
                    .instruction_list
                    .contains(&Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: expected_shadow_ball,
                    }))
                    && !branch
                        .instruction_list
                        .iter()
                        .any(|ins| matches!(ins, Instruction::Boost(_)))
            })
            .expect("ally blade damage branch");
        state.apply_instructions(&ally_hit.instruction_list);
        assert_eq!(
            state.side_one.pokemon[aegi_idx].id,
            PokemonName::AEGISLASHBLADE
        );

        let mut switch_actions = [idle, idle];
        switch_actions[position] = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
        let switch_branches = run_doubles(&mut state, switch_actions, foe_idle);
        assert_eq!(switch_branches.len(), 1);
        state.apply_instructions(&switch_branches[0].instruction_list);
        assert_eq!(state.side_one.pokemon[aegi_idx].id, PokemonName::AEGISLASH);
        assert_eq!(state.side_one.pokemon[aegi_idx].defense, SHIELD_HIGH);
    }
}

#[cfg(feature = "doubles")]
#[test]
fn stance_change_doubles_status_order_and_transformed_user() {
    let idle = slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::None);
    for position in [0usize, 1usize] {
        let mut aegi = aegislash(
            PokemonName::AEGISLASH,
            [
                Choices::SHADOWBALL,
                Choices::SLEEPTALK,
                Choices::NONE,
                Choices::NONE,
            ],
        );
        aegi.status = PokemonStatus::PARALYZE;
        let partner = snorlax(40, Choices::SPLASH);
        let (p0, p1) = if position == 0 {
            (aegi, partner)
        } else {
            (partner, aegi)
        };
        let mut state = doubles_battle(
            doubles_side(p0, p1, snorlax(30, Choices::SPLASH)),
            doubles_side(
                slowbro(50, Choices::SPLASH),
                snorlax(35, Choices::SPLASH),
                snorlax(25, Choices::SPLASH),
            ),
        );
        let aegi_idx = if position == 0 {
            PokemonIndex::P0
        } else {
            PokemonIndex::P1
        };
        let mut actions = [idle, idle];
        actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::Foe(0));

        let par_branches = run_doubles(&mut state, actions, [idle, idle]);
        let full_para = par_branches
            .iter()
            .find(|branch| (branch.percentage - FULL_PARALYSIS_PCT).abs() < 0.01)
            .expect("doubles full paralysis branch");
        let mut check = state.clone();
        check.apply_instructions(&full_para.instruction_list);
        assert_eq!(
            check.side_one.pokemon[aegi_idx].id,
            if GEN6_OR_EARLIER {
                PokemonName::AEGISLASHBLADE
            } else {
                PokemonName::AEGISLASH
            }
        );

        state.side_one.pokemon[aegi_idx].status = PokemonStatus::SLEEP;
        state.side_one.pokemon[aegi_idx].sleep_turns = 0;

        let sleep_branches = run_doubles(&mut state, actions, [idle, idle]);
        assert_eq!(sleep_branches.len(), 1);
        let mut check = state.clone();
        check.apply_instructions(&sleep_branches[0].instruction_list);
        assert_eq!(
            check.side_one.pokemon[aegi_idx].id,
            if GEN6_OR_EARLIER {
                PokemonName::AEGISLASHBLADE
            } else {
                PokemonName::AEGISLASH
            }
        );

        let mut talk_actions = [idle, idle];
        talk_actions[position] = slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::None);
        let talk_branches = run_doubles(&mut state, talk_actions, [idle, idle]);
        assert!(!talk_branches.is_empty());
        for branch in &talk_branches {
            assert!(branch.instruction_list.contains(&Instruction::DecrementPP(
                DecrementPPInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M1,
                    amount: 1,
                }
            )));
            let mut check = state.clone();
            check.apply_instructions(&branch.instruction_list);
            assert_eq!(
                check.side_one.pokemon[aegi_idx].id,
                if GEN6_OR_EARLIER {
                    PokemonName::AEGISLASH
                } else {
                    PokemonName::AEGISLASHBLADE
                }
            );
        }
    }

    let mut mew = Pokemon::default();
    mew.id = PokemonName::MEW;
    mew.level = 50;
    mew.types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
    mew.base_types = mew.types;
    mew.hp = 200;
    mew.maxhp = 200;
    mew.ability = Abilities::SYNCHRONIZE;
    mew.base_ability = Abilities::SYNCHRONIZE;
    mew.speed = 120;
    mew.replace_move(PokemonMoveIndex::M0, Choices::TRANSFORM);
    mew.moves[&PokemonMoveIndex::M0].pp = 10;
    let mut state = doubles_battle(
        doubles_side(
            mew,
            snorlax(40, Choices::SPLASH),
            snorlax(30, Choices::SPLASH),
        ),
        doubles_side(
            aegislash(
                PokemonName::AEGISLASH,
                [
                    Choices::SHADOWBALL,
                    Choices::SPLASH,
                    Choices::NONE,
                    Choices::NONE,
                ],
            ),
            snorlax(35, Choices::SPLASH),
            snorlax(25, Choices::SPLASH),
        ),
    );
    let transform = run_doubles(
        &mut state,
        [
            slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::Foe(0)),
            idle,
        ],
        [
            slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::None),
            idle,
        ],
    );
    assert_eq!(transform.len(), 1);
    state.apply_instructions(&transform[0].instruction_list);
    assert_eq!(
        state.side_one.pokemon[PokemonIndex::P0].id,
        PokemonName::AEGISLASH
    );

    let attack = run_doubles(
        &mut state,
        [
            slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::Foe(0)),
            idle,
        ],
        [
            slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::None),
            idle,
        ],
    );
    for branch in &attack {
        assert!(!branch
            .instruction_list
            .iter()
            .any(|ins| matches!(ins, Instruction::FormeChange(_))));
    }
}
