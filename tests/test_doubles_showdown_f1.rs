#![cfg(feature = "doubles")]

use std::io::Write;
use std::process::{Command, Stdio};

use poke_engine::choices::Choices;
#[cfg(feature = "gen4")]
use poke_engine::decision::get_all_side_options;
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::FULLY_PARALYZED_CHANCE;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, DecrementPPInstruction, Instruction, StateInstructions,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, LastUsedMove, PokemonBoostableStat, PokemonIndex::*,
    PokemonMoveIndex::M0, PokemonStatus, PokemonType, SideReference, State,
};

const A: SideReference = SideReference::SideOne;
const B: SideReference = SideReference::SideTwo;
const PASS: SlotChoice = SlotChoice::NONE;

fn battle() -> State {
    let mut state = State::default();
    for (side, names) in [
        (
            &mut state.side_one,
            [PokemonName::SNORLAX, PokemonName::GENGAR],
        ),
        (
            &mut state.side_two,
            [PokemonName::EEVEE, PokemonName::PIKACHU],
        ),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            let mon = &mut side.pokemon[index];
            mon.level = 50;
            mon.hp = if matches!(index, P0 | P1) { 100 } else { 0 };
            mon.speed = match index {
                P0 => 110,
                _ => 90,
            };
            if matches!(index, P0 | P1) {
                mon.id = names[index as usize];
            }
            mon.replace_move(M0, Choices::TACKLE);
            mon.moves[&M0].pp = 5;
        }
    }
    state
}

fn mv(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(M0),
        target,
    }
}

fn switch_to_reserve() -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Switch(P2),
        target: SlotTarget::None,
    }
}

fn run(state: &mut State, a: SideAction, b: SideAction) -> Vec<(StateInstructions, State)> {
    let original = format!("{:?}", state);
    let branches = generate_instructions_from_side_actions(state, &a, &b, false);
    assert_eq!(original, format!("{:?}", state));
    let mass = branches.iter().map(|branch| branch.percentage).sum::<f32>();
    assert!((mass - 100.0).abs() < 1e-3);
    branches
        .into_iter()
        .map(|branch| {
            state.apply_instructions(&branch.instruction_list);
            let after = state.clone();
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(original, format!("{:?}", state));
            (branch, after)
        })
        .collect()
}

fn boost_order(branch: &StateInstructions) -> Vec<(SideReference, PokemonBoostableStat)> {
    branch
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Boost(boost) => Some((boost.side_ref, boost.stat)),
            _ => None,
        })
        .collect()
}

#[test]
fn weather_from_a_switch_only_reorders_pending_moves_in_gen8_and_later() {
    let mut state = battle();
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P2].id = PokemonName::NINETALES;
    state.side_one.pokemon[P2].ability = Abilities::DROUGHT;
    state.side_one.pokemon[P1].id = PokemonName::VENUSAUR;
    state.side_one.pokemon[P1].ability = Abilities::CHLOROPHYLL;
    state.side_one.pokemon[P1].replace_move(M0, Choices::IRONDEFENSE);
    state.side_two.pokemon[P0].speed = 120;
    state.side_two.pokemon[P0].replace_move(M0, Choices::SWORDSDANCE);

    let boost = mv(SlotTarget::None);
    let branches = run(&mut state, [switch_to_reserve(), boost], [boost, PASS]);
    let mut expected = vec![
        (B, PokemonBoostableStat::Attack),
        (A, PokemonBoostableStat::Defense),
    ];
    if cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    )) {
        expected.reverse();
    }
    assert_eq!(expected, boost_order(&branches[0].0));
}

#[cfg(feature = "gen7")]
#[test]
fn gen7_reinserts_only_the_mega_evolved_move() {
    use poke_engine::engine::items::Items;

    let mut state = battle();
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P2].ability = Abilities::DROUGHT;
    state.side_one.pokemon[P1].ability = Abilities::CHLOROPHYLL;
    state.side_one.pokemon[P1].replace_move(M0, Choices::IRONDEFENSE);
    state.side_two.pokemon[P0].speed = 120;
    state.side_two.pokemon[P0].replace_move(M0, Choices::SWORDSDANCE);
    let lopunny = &mut state.side_two.pokemon[P1];
    lopunny.id = PokemonName::LOPUNNY;
    lopunny.speed = 55;
    lopunny.item = Items::LOPUNNITE;
    lopunny.replace_move(M0, Choices::NASTYPLOT);

    let boost = mv(SlotTarget::None);
    let mega = SlotChoice {
        choice: MoveChoice::MoveMega(M0),
        target: SlotTarget::None,
    };
    let branches = run(&mut state, [switch_to_reserve(), boost], [boost, mega]);
    assert!(branches[0].1.side_two.pokemon[P1].mega_evolved);
    assert_eq!(
        vec![
            (B, PokemonBoostableStat::SpecialAttack),
            (B, PokemonBoostableStat::Attack),
            (A, PokemonBoostableStat::Defense),
        ],
        boost_order(&branches[0].0)
    );
}

#[test]
fn trick_room_uses_the_generation_speed_key() {
    let mut state = battle();
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 3;
    for (side, speed) in [(&mut state.side_one, 400), (&mut state.side_two, 504)] {
        side.speed_boost = 2;
        side.side_conditions.tailwind = 2;
        side.pokemon[P0].speed = speed;
        side.pokemon[P0].replace_move(M0, Choices::SWORDSDANCE);
    }
    let boost = mv(SlotTarget::None);
    let branches = run(&mut state, [boost, PASS], [boost, PASS]);
    let first = if cfg!(any(feature = "gen4", feature = "champions")) {
        A
    } else {
        B
    };
    assert_eq!(
        vec![
            (first, PokemonBoostableStat::Attack),
            (first.get_other_side(), PokemonBoostableStat::Attack)
        ],
        boost_order(&branches[0].0)
    );
}

#[test]
fn move_without_live_foes_spends_pp_and_records_the_attempt() {
    let mut state = battle();
    state.use_last_used_move = true;
    state.side_one.pokemon[P0].speed = 130;
    state.side_one.pokemon[P1].speed = 80;
    state.side_one.pokemon[P1].replace_move(M0, Choices::ICEBEAM);
    state.side_one.pokemon[P1].moves[&M0].pp = 5;
    state.side_two.pokemon[P0].hp = 1;
    state.side_two.pokemon[P1].hp = 1;
    state.side_two.pokemon[P1].speed = 140;
    state.side_two.pokemon[P2].hp = 100;

    let branches = run(
        &mut state,
        [mv(SlotTarget::Foe(1)), mv(SlotTarget::Foe(0))],
        [PASS, mv(SlotTarget::Own(0))],
    );
    for (branch, after) in branches {
        assert_eq!(0, after.side_two.pokemon[P0].hp);
        assert_eq!(0, after.side_two.pokemon[P1].hp);
        assert_eq!(4, after.side_one.pokemon[P1].moves[&M0].pp);
        assert_eq!(
            LastUsedMove::Move(M0),
            after.side_one.slot_b.unwrap().last_used_move
        );
        assert!(branch.instruction_list.contains(&Instruction::DecrementPP(
            DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1
            }
        )));
    }
}

#[test]
fn move_at_a_fainted_ally_spends_pp_without_hitting_a_foe() {
    let mut state = battle();
    state.side_one.pokemon[P0].replace_move(M0, Choices::ICEBEAM);
    state.side_one.pokemon[P0].moves[&M0].pp = 5;
    state.side_one.pokemon[P0].status = PokemonStatus::PARALYZE;
    state.side_one.pokemon[P1].hp = 1;
    state.side_two.pokemon[P0].speed = 160;
    state.side_two.pokemon[P0].ability = Abilities::PRESSURE;
    let branches = run(
        &mut state,
        [mv(SlotTarget::Own(1)), PASS],
        [mv(SlotTarget::Foe(1)), PASS],
    );
    let mut attempted = 0.0;
    for (branch, after) in branches {
        assert_eq!(0, after.side_one.pokemon[P1].hp);
        match after.side_one.pokemon[P0].moves[&M0].pp {
            4 => attempted += branch.percentage,
            5 => {}
            pp => panic!("unexpected remaining PP: {}", pp),
        }
        assert_eq!(100, after.side_two.pokemon[P0].hp);
        assert_eq!(100, after.side_two.pokemon[P1].hp);
    }
    assert!((attempted - 100.0 * (1.0 - FULLY_PARALYZED_CHANCE)).abs() < 1e-3);
}

#[test]
fn curse_uses_the_users_type_and_the_selected_foe() {
    let mut state = battle();
    state.side_one.pokemon[P0].replace_move(M0, Choices::CURSE);
    state.side_one.pokemon[P1].replace_move(M0, Choices::CURSE);
    state.side_one.pokemon[P1].types = (PokemonType::GHOST, PokemonType::POISON);
    state.side_two.pokemon[P0].speed = 60;
    state.side_two.pokemon[P1].speed = 50;
    let branches = run(
        &mut state,
        [mv(SlotTarget::None), mv(SlotTarget::Foe(1))],
        [PASS, PASS],
    );
    assert_eq!(1, branches.len());
    let (branch, after) = &branches[0];
    assert_eq!(
        vec![
            (A, PokemonBoostableStat::Attack),
            (A, PokemonBoostableStat::Defense),
            (A, PokemonBoostableStat::Speed)
        ],
        boost_order(branch),
    );
    assert_eq!(100, after.side_one.pokemon[P0].hp);
    assert_eq!(50, after.side_one.pokemon[P1].hp);
    assert!(!after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE));
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE));
    assert!(!after
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE));
    assert!(after
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE));
    assert!(branch
        .instruction_list
        .contains(&Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::CURSE
            }
        )));
}

#[cfg(feature = "terastallization")]
#[test]
fn curse_uses_the_type_after_terastallizing() {
    let mut state = battle();
    let mon = &mut state.side_one.pokemon[P0];
    mon.replace_move(M0, Choices::CURSE);
    mon.types = (PokemonType::GHOST, PokemonType::TYPELESS);
    mon.tera_type = PokemonType::NORMAL;
    let curse = SlotChoice {
        choice: MoveChoice::MoveTera(M0),
        target: SlotTarget::Foe(1),
    };
    let branches = run(&mut state, [curse, PASS], [PASS, PASS]);
    let after = &branches[0].1;
    assert!(after.side_one.pokemon[P0].terastallized);
    assert_eq!(100, after.side_one.pokemon[P0].hp);
    assert_eq!(1, after.side_one.attack_boost);
    assert!(!after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE));
}

#[test]
fn self_moves_apply_to_the_actor_with_a_live_auxiliary_foe() {
    let mut state = battle();
    state.side_one.pokemon[P0].replace_move(M0, Choices::RECOVER);
    state.side_one.pokemon[P0].hp = 20;
    state.side_one.pokemon[P1].replace_move(M0, Choices::PROTECT);
    state.side_two.pokemon[P0].hp = 0;
    state.side_two.pokemon[P1].hp = 60;
    let branches = run(
        &mut state,
        [mv(SlotTarget::None); 2],
        [PASS, mv(SlotTarget::Foe(1))],
    );
    let after = &branches[0].1;
    assert_eq!(70, after.side_one.pokemon[P0].hp);
    assert_eq!(100, after.side_one.pokemon[P1].hp);
    assert_eq!(60, after.side_two.pokemon[P1].hp);
    assert_eq!(1, after.side_one.slot_b.as_ref().unwrap().protect);
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn self_move_ignores_pressure_even_when_the_legacy_target_is_opponent() {
    let mut state = battle();
    state.side_one.pokemon[P1].replace_move(M0, Choices::BURNINGBULWARK);
    state.side_one.pokemon[P1].moves[&M0].pp = 5;
    state.side_two.pokemon[P1].ability = Abilities::PRESSURE;
    state.side_two.pokemon[P1].replace_move(M0, Choices::WATERGUN);
    let branches = run(
        &mut state,
        [PASS, mv(SlotTarget::None)],
        [PASS, mv(SlotTarget::Foe(1))],
    );
    for (_, after) in branches {
        assert_eq!(4, after.side_one.pokemon[P1].moves[&M0].pp);
        assert_eq!(100, after.side_one.pokemon[P1].hp);
        assert_eq!(1, after.side_one.slot_b.as_ref().unwrap().protect);
    }
}

#[test]
fn text_commands_reject_targets_and_actions_outside_the_legal_options() {
    let mut state = battle();
    state.side_two.pokemon[P0].hp = 0;
    state.side_one.pokemon[P1].replace_move(M0, Choices::PROTECT);
    let serialized = state.serialize();
    let bin = env!("CARGO_BIN_EXE_poke-engine");
    let cli = |serialized: &str, a: &str, b: &str| {
        Command::new(bin)
            .args(["generate-instructions", "-s", serialized, "-o", a, "-t", b])
            .output()
            .unwrap()
    };
    let invalid = cli(&serialized, "tackle,0;protect", "none;tackle,0");
    assert_eq!(Some(1), invalid.status.code());
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Illegal move choice for side one"));
    assert!(cli(&serialized, "tackle,1;protect", "none;tackle,0")
        .status
        .success());

    state.side_one.force_switch = true;
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P2].id = PokemonName::NINETALES;
    let pivot = state.serialize();
    assert_eq!(
        Some(1),
        cli(&pivot, "tackle,1;protect", "none;none").status.code()
    );
    assert!(cli(&pivot, "switch ninetales;none", "none;none")
        .status
        .success());

    let mut repl = Command::new(bin)
        .args(["-s", &serialized])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        repl.stdin.take().unwrap(),
        "g tackle,0;protect none;tackle,0\nq"
    )
    .unwrap();
    let output = repl.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Illegal move choice for side one"));

    state = battle();
    state.side_one.slot_b = None;
    state.side_one.pokemon[P1].hp = 0;
    assert!(cli(&state.serialize(), "tackle", "tackle,0;tackle,0")
        .status
        .success());
}

#[cfg(feature = "gen4")]
#[test]
fn gen4_replaces_the_first_fainted_slot_in_each_request() {
    let mut state = battle();
    state.side_one.pokemon[P0].hp = 0;
    state.side_one.pokemon[P1].hp = 0;
    state.side_one.pokemon[P2].hp = 100;
    let (a, _) = get_all_side_options(&state);
    assert_eq!(vec![[switch_to_reserve(), PASS]], a);
    state.side_one.pokemon[P3].hp = 100;
    let (a, b) = get_all_side_options(&state);
    assert_eq!(2, a.len());
    assert_eq!([switch_to_reserve(), PASS], a[0]);
    assert_eq!([PASS; 2], b[0]);
    let mut next = run(&mut state, a[0], b[0]).pop().unwrap().1;
    assert_eq!(Some(P2), next.side_one.active_index_of(0));
    assert_eq!(Some(P1), next.side_one.active_index_of(1));
    let (a, b) = get_all_side_options(&next);
    assert_eq!(
        vec![[
            PASS,
            SlotChoice {
                choice: MoveChoice::Switch(P3),
                target: SlotTarget::None
            }
        ]],
        a
    );
    let next = run(&mut next, a[0], b[0]).pop().unwrap().1;
    assert_eq!(Some(P3), next.side_one.active_index_of(1));
}

#[test]
fn terminal_ko_stops_before_burn_residuals() {
    let mut state = battle();
    state.side_one.pokemon[P0].hp = 1;
    state.side_one.pokemon[P0].status = PokemonStatus::BURN;
    state.side_one.pokemon[P1].hp = 0;
    state.side_two.pokemon[P0].hp = 0;
    state.side_two.pokemon[P1].hp = 1;
    let branches = run(&mut state, [mv(SlotTarget::Foe(1)), PASS], [PASS; 2]);
    let (branch, after) = &branches[0];
    assert_eq!(1.0, after.battle_is_over());
    assert_eq!(1, after.side_one.pokemon[P0].hp);
    assert_eq!(0, after.side_two.pokemon[P1].hp);
    assert_eq!(
        1,
        branch
            .instruction_list
            .iter()
            .filter(|inst| matches!(inst, Instruction::Damage(_)))
            .count()
    );
}

#[test]
fn pivot_does_not_save_the_action_of_the_foe_it_kos() {
    let mut state = battle();
    state.side_one.pokemon[P0].speed = 150;
    state.side_one.pokemon[P0].replace_move(M0, Choices::UTURN);
    state.side_one.pokemon[P2].hp = 100;
    state.side_two.pokemon[P1].hp = 1;
    let branches = run(
        &mut state,
        [mv(SlotTarget::Foe(1)), mv(SlotTarget::Foe(0))],
        [mv(SlotTarget::Foe(0)), mv(SlotTarget::Foe(0))],
    );
    let (branch, after) = &branches[0];
    assert!(after.side_one.force_switch);
    assert_eq!(
        Choices::TACKLE,
        after.side_two.switch_out_move_second_saved_move
    );
    assert_eq!(
        Choices::NONE,
        after
            .side_two
            .slot_b
            .as_ref()
            .unwrap()
            .switch_out_move_second_saved_move
    );
    assert_eq!(
        1,
        branch
            .instruction_list
            .iter()
            .filter(|inst| { matches!(inst, Instruction::SetSideTwoMoveSecondSwitchOutMove(_)) })
            .count()
    );
}

#[test]
fn switch_in_uses_live_foe_in_slot_one() {
    let mut state = battle();
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P2].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[P0].hp = 0;
    let branches = run(&mut state, [PASS, switch_to_reserve()], [PASS; 2]);
    let (branch, after) = &branches[0];
    assert_eq!(vec![(B, PokemonBoostableStat::Attack)], boost_order(branch));
    assert_eq!(0, after.side_two.attack_boost);
    assert_eq!(-1, after.side_two.slot_b.as_ref().unwrap().attack_boost);
}

#[test]
fn preview_entry_uses_live_foe_in_slot_one() {
    let mut state = battle();
    state.team_preview = true;
    state.side_one.pokemon[P1].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[P0].hp = 0;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.pokemon[P4].hp = 100;
        side.pokemon[P5].hp = 100;
    }
    let selection = [
        SlotChoice {
            choice: MoveChoice::TeamPreviewDoubles([P0, P1, P2, P3]),
            target: SlotTarget::None,
        },
        PASS,
    ];
    let branches = run(&mut state, selection, selection);
    let (branch, after) = &branches[0];
    assert_eq!(vec![(B, PokemonBoostableStat::Attack)], boost_order(branch));
    assert_eq!(0, after.side_two.attack_boost);
    assert_eq!(-1, after.side_two.slot_b.as_ref().unwrap().attack_boost);
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn mega_entry_uses_live_foe_in_slot_one() {
    use poke_engine::engine::items::Items;

    let mut state = battle();
    state.side_two.pokemon[P0].hp = 0;
    let manectric = &mut state.side_one.pokemon[P1];
    manectric.id = PokemonName::MANECTRIC;
    manectric.item = Items::MANECTITE;
    manectric.replace_move(M0, Choices::SPLASH);
    let mega = SlotChoice {
        choice: MoveChoice::MoveMega(M0),
        target: SlotTarget::None,
    };
    let branches = run(&mut state, [PASS, mega], [PASS; 2]);
    let (branch, after) = &branches[0];
    assert!(after.side_one.pokemon[P1].mega_evolved);
    assert_eq!(vec![(B, PokemonBoostableStat::Attack)], boost_order(branch));
    assert_eq!(0, after.side_two.attack_boost);
    assert_eq!(-1, after.side_two.slot_b.as_ref().unwrap().attack_boost);
}
