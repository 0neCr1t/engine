#![cfg(feature = "bss")]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::{
    generate_instructions_for_bss_team_preview, generate_instructions_from_move_pair,
};
use poke_engine::engine::state::{MoveChoice, Weather};
use poke_engine::instruction::{
    BoostInstruction, ChangeWeather, DamageInstruction, Instruction, StateInstructions,
    SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonType, SideReference, State,
};

fn generate_team_preview_instructions_with_state_assertion(
    state: &mut State,
    side_one_move: (PokemonIndex, PokemonIndex, PokemonIndex),
    side_two_move: (PokemonIndex, PokemonIndex, PokemonIndex),
) -> Vec<StateInstructions> {
    let before_state_string = format!("{:?}", state);
    let instructions =
        generate_instructions_for_bss_team_preview(state, side_one_move, side_two_move);
    let after_state_string = format!("{:?}", state);
    assert_eq!(before_state_string, after_state_string);
    instructions
}

#[test]
fn test_bss_team_preview_get_all_options() {
    let state = State::default();
    let result = state.side_one.bss_team_preview_get_all_options();

    assert_eq!(60, result.len());
}

#[test]
fn test_bss_generate_team_preview_instructions() {
    let mut state = State::default();
    state.team_preview = true;

    let result = generate_team_preview_instructions_with_state_assertion(
        &mut state,
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideTwo,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P3,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P4,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P5,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P3,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P4,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P5,
                PokemonName::NONE,
                100,
            ),
            Instruction::ToggleTeamPreview,
        ],
    }];

    assert_eq!(result, expected_instructions);
}

#[test]
fn test_team_preview_with_abilities_active_in_order() {
    let mut state = State::default();
    state.side_one.pokemon.pkmn[0].ability = Abilities::SANDSTREAM;
    state.side_one.pokemon.pkmn[0].speed = 100;
    state.side_two.pokemon.pkmn[0].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon.pkmn[0].speed = 150;
    state.team_preview = true;

    let result = generate_team_preview_instructions_with_state_assertion(
        &mut state,
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideTwo,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: -1,
            }),
            Instruction::ChangeWeather(ChangeWeather {
                new_weather: Weather::SAND,
                new_weather_turns_remaining: 5,
                previous_weather: Weather::NONE,
                previous_weather_turns_remaining: -1,
            }),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P3,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P4,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P5,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P3,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P4,
                PokemonName::NONE,
                100,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P5,
                PokemonName::NONE,
                100,
            ),
            Instruction::ToggleTeamPreview,
        ],
    }];

    assert_eq!(result, expected_instructions);
}

#[test]
fn bss_preview_unselected_do_not_boost_last_respects_or_supreme_overlord() {
    let mut state = State::default();
    let s1_species = [
        PokemonName::BASCULEGION,
        PokemonName::KINGAMBIT,
        PokemonName::SNORLAX,
        PokemonName::PIKACHU,
        PokemonName::GLACEON,
        PokemonName::SYLVEON,
    ];
    let s2_species = [
        PokemonName::HIPPOWDON,
        PokemonName::CLEFABLE,
        PokemonName::AUDINO,
        PokemonName::MEGANIUM,
        PokemonName::VENUSAUR,
        PokemonName::ESPEON,
    ];
    for (i, &id) in s1_species.iter().enumerate() {
        let p = &mut state.side_one.pokemon.pkmn[i];
        p.id = id;
        p.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
        p.base_types = p.types;
        p.hp = 300;
        p.maxhp = 300;
        p.attack = 200;
        p.defense = 100;
        p.speed = 200;
        p.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    for (i, &id) in s2_species.iter().enumerate() {
        let p = &mut state.side_two.pokemon.pkmn[i];
        p.id = id;
        p.types = (PokemonType::GROUND, PokemonType::TYPELESS);
        p.base_types = p.types;
        p.hp = 2000;
        p.maxhp = 2000;
        p.defense = 100;
        p.speed = 50;
        p.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::LASTRESPECTS);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::SUPREMEOVERLORD;
    state.side_one.pokemon[PokemonIndex::P1].base_ability = Abilities::SUPREMEOVERLORD;
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::KOWTOWCLEAVE);
    state.side_one.pokemon[PokemonIndex::P5].hp = 175;
    state.team_preview = true;

    let before = format!("{state:?}");
    let preview_branches = generate_team_preview_instructions_with_state_assertion(
        &mut state,
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
        (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2),
    );
    assert_eq!(preview_branches.len(), 1);
    let preview_ins = &preview_branches[0].instruction_list;
    assert_eq!(
        preview_ins,
        &vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideTwo,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P0,
            }),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P3,
                PokemonName::PIKACHU,
                300,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P4,
                PokemonName::GLACEON,
                300,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideOne,
                PokemonIndex::P5,
                PokemonName::SYLVEON,
                175,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P3,
                PokemonName::MEGANIUM,
                2000,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P4,
                PokemonName::VENUSAUR,
                2000,
            ),
            Instruction::TeamPreviewFaintIndex(
                SideReference::SideTwo,
                PokemonIndex::P5,
                PokemonName::ESPEON,
                2000,
            ),
            Instruction::ToggleTeamPreview,
        ]
    );

    state.apply_instructions(preview_ins);
    assert!(!state.team_preview);
    assert_eq!(state.side_one.num_fainted_pkmn(), 0);
    assert_eq!(state.side_two.num_fainted_pkmn(), 0);
    assert_eq!(state.side_one.visible_alive_pkmn(), 3);
    assert_eq!(state.battle_is_over(), 0.0);
    let (s1_opts, _) = state.get_all_options();
    assert!(s1_opts.contains(&MoveChoice::Switch(PokemonIndex::P1)));
    assert!(s1_opts.contains(&MoveChoice::Switch(PokemonIndex::P2)));
    for unselected in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
        assert!(!s1_opts.contains(&MoveChoice::Switch(unselected)));
        assert_eq!(state.side_one.pokemon[unselected].id, PokemonName::NONE);
        assert_eq!(state.side_one.pokemon[unselected].hp, 0);
    }

    let last_respects_0 = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    assert_eq!(
        last_respects_0,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 79,
            })],
        }]
    );

    state.side_one.active_index = PokemonIndex::P1;
    let overlord_0 = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    assert_eq!(
        overlord_0,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 133,
            })],
        }]
    );

    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    assert_eq!(state.side_one.num_fainted_pkmn(), 1);
    let overlord_1 = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    assert_eq!(
        overlord_1,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 147,
            })],
        }]
    );

    state.side_one.active_index = PokemonIndex::P0;
    let last_respects_1 = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );
    assert_eq!(
        last_respects_1,
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 157,
            })],
        }]
    );

    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    assert_eq!(state.battle_is_over(), -1.0);

    state.side_one.pokemon[PokemonIndex::P0].hp = 300;
    state.side_one.pokemon[PokemonIndex::P1].hp = 300;
    state.side_one.pokemon[PokemonIndex::P2].hp = 300;
    state.reverse_instructions(preview_ins);
    assert_eq!(format!("{state:?}"), before);
}
