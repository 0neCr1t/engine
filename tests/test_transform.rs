#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::engine::abilities::transform_focused;
use poke_engine::instruction::StateInstructions;
use poke_engine::state::{Move, SideReference, State};

#[test]
fn transform_restores_and_serializes_original_moves() {
    let mut state = State::default();
    state.side_one.get_active().moves.m0 = Move::deserialize("TACKLE;true;2");
    state.side_two.get_active().moves.m0 = Move::deserialize("THUNDERBOLT;true;0");
    let original = state.serialize();
    let mut instructions = StateInstructions::default();
    transform_focused(&mut state, &SideReference::SideOne, &mut instructions);
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 5);
    assert!(!state.side_one.get_active_immutable().moves.m0.disabled);
    let transformed = state.serialize();
    let resumed = State::deserialize(&transformed);
    assert_eq!(resumed.serialize(), transformed);
    state.reverse_instructions(&instructions.instruction_list);
    assert_eq!(state.serialize(), original);
    state.apply_instructions(&instructions.instruction_list);
    assert_eq!(state.serialize(), transformed);
}
#[test]
fn manual_transform_turn_and_switch_restore() {
    use poke_engine::decision::{
        generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
    };
    use poke_engine::pokemon::PokemonName;
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::DITTO;
    state.side_one.get_active().moves.m0 = Move::deserialize("TRANSFORM;false;16");
    state.side_one.pokemon.pkmn[1].id = PokemonName::PIKACHU;
    state.side_one.pokemon.pkmn[1].hp = 100;
    state.side_two.get_active().id = PokemonName::PIKACHU;
    state.side_two.get_active().attack = 177;
    state.side_two.get_active().moves.m0 = Move::deserialize("SPLASH;false;8");
    let (a, b) = root_get_all_side_options(&state);
    let one = a
        .iter()
        .find(|x| {
            side_action_to_string(x, &state.side_one)
                .to_lowercase()
                .contains("transform")
        })
        .unwrap();
    let two = b
        .iter()
        .find(|x| {
            side_action_to_string(x, &state.side_two)
                .to_lowercase()
                .contains("splash")
        })
        .unwrap();
    let branches = generate_instructions_from_side_actions(&mut state, one, two, false);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(state.side_one.get_active_immutable().attack, 177);
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 5);
    let serialized = state.serialize();
    let mut state = State::deserialize(&serialized);
    state.side_one.get_active().moves.m0.pp = 1;
    let (a, b) = root_get_all_side_options(&state);
    let one = a
        .iter()
        .find(|x| side_action_to_string(x, &state.side_one).eq_ignore_ascii_case("pikachu"))
        .unwrap();
    let two = b
        .iter()
        .find(|x| {
            side_action_to_string(x, &state.side_two)
                .to_lowercase()
                .contains("splash")
        })
        .unwrap();
    let branches = generate_instructions_from_side_actions(&mut state, one, two, false);
    state.apply_instructions(&branches[0].instruction_list);
    let original = &state.side_one.pokemon.pkmn[0];
    assert_eq!(original.id, PokemonName::DITTO);
    assert_eq!(original.moves.m0.pp, 15);
    assert_eq!(original.attack, 100);
}
#[cfg(feature = "doubles")]
#[test]
fn doubles_transform_ally_uses_real_foes_for_copied_ability() {
    use poke_engine::decision::{
        generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
    };
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::pokemon::PokemonName;
    use poke_engine::state::{ActiveSlot, PokemonIndex};
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..Default::default()
        });
        side.pokemon.pkmn[0].id = PokemonName::DITTO;
        side.pokemon.pkmn[1].id = PokemonName::PIKACHU;
        side.pokemon.pkmn[0].moves.m0 = Move::deserialize("SPLASH;false;8");
        side.pokemon.pkmn[1].moves.m0 = Move::deserialize("SPLASH;false;8");
    }
    state.side_one.pokemon.pkmn[0].moves.m0 = Move::deserialize("TRANSFORM;false;8");
    state.side_one.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    let (a, b) = root_get_all_side_options(&state);
    let one = a
        .iter()
        .find(|x| {
            side_action_to_string(x, &state.side_one).eq_ignore_ascii_case("transform,-2;splash")
        })
        .unwrap();
    let two = b
        .iter()
        .find(|x| side_action_to_string(x, &state.side_two).eq_ignore_ascii_case("splash;splash"))
        .unwrap();
    let branches = generate_instructions_from_side_actions(&mut state, one, two, false);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(
        state.side_one.get_active_immutable().ability,
        Abilities::INTIMIDATE
    );
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
}
#[test]
fn imposter_switch_in_copies_moves_and_restores() {
    use poke_engine::decision::{
        generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
    };
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::pokemon::PokemonName;
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PIKACHU;
    state.side_one.get_active().moves.m0 = Move::deserialize("SPLASH;false;8");
    let ditto = &mut state.side_one.pokemon.pkmn[1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
    ditto.moves.m0 = Move::deserialize("TRANSFORM;true;2");
    state.side_two.get_active().id = PokemonName::PIKACHU;
    state.side_two.get_active().attack = 177;
    state.side_two.get_active().moves.m0 = Move::deserialize("SPLASH;true;0");
    let before = state.serialize();
    let (a, b) = root_get_all_side_options(&state);
    let one = a
        .iter()
        .find(|x| side_action_to_string(x, &state.side_one).eq_ignore_ascii_case("ditto"))
        .unwrap();
    let two = b
        .iter()
        .find(|x| side_action_to_string(x, &state.side_two).eq_ignore_ascii_case("none"))
        .or_else(|| {
            b.iter()
                .find(|x| side_action_to_string(x, &state.side_two).eq_ignore_ascii_case("splash"))
        })
        .unwrap();
    let branches = generate_instructions_from_side_actions(&mut state, one, two, false);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(
        state.side_one.get_active_immutable().id,
        PokemonName::PIKACHU
    );
    assert_eq!(state.side_one.get_active_immutable().attack, 177);
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 5);
    assert!(!state.side_one.get_active_immutable().moves.m0.disabled);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(state.serialize(), before);
}
