#![cfg(feature = "doubles")]

use poke_engine::decision::generate_instructions_from_side_actions;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::state::{pokemon_index_iter, ActiveSlot, PokemonIndex, State};

fn battle() -> State {
    let mut state = State::default();
    for (side, speeds) in [
        (&mut state.side_one, [120, 110]),
        (&mut state.side_two, [100, 90]),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            let pokemon = &mut side.pokemon[index];
            pokemon.hp = if matches!(index, PokemonIndex::P0 | PokemonIndex::P1) {
                100
            } else {
                0
            };
        }
        side.pokemon[PokemonIndex::P0].speed = speeds[0];
        side.pokemon[PokemonIndex::P1].speed = speeds[1];
    }
    state
}

// Showdown 7aa073f sim/battle.ts:2497–2547 and data/moves.ts:6045–6070.
#[test]
fn random_foe_targets_redirect_to_one_hit() {
    let mut state = battle();
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::FOLLOWME);
    state.validate().unwrap();
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(
        &mut state,
        &[
            SlotChoice {
                choice: MoveChoice::Struggle,
                target: SlotTarget::None,
            },
            SlotChoice::NONE,
        ],
        &[SlotChoice::NONE; 2],
        false,
    );
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].percentage, 100.0);
    assert_eq!(format!("{state:?}"), before);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(state.side_two.pokemon[PokemonIndex::P0].hp, 100);
    assert!(state.side_two.pokemon[PokemonIndex::P1].hp < 100);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(format!("{state:?}"), before);
}

// Showdown 7aa073f data/abilities.ts:3736–3745 and data/items.ts:5015–5028.
#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn quick_draw_and_quick_claw_share_the_advanced_outcome() {
    use poke_engine::choices::Choices;
    use poke_engine::engine::{abilities::Abilities, items::Items};
    use poke_engine::state::PokemonMoveIndex;

    let mut state = battle();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::AERIALACE);
        side.pokemon[PokemonIndex::P0].hp = 1;
    }
    let user = &mut state.side_one.pokemon[PokemonIndex::P0];
    user.ability = Abilities::QUICKDRAW;
    user.base_ability = Abilities::QUICKDRAW;
    user.item = Items::QUICKCLAW;
    user.speed = 60;
    state.validate().unwrap();
    let before = format!("{state:?}");
    let actions = [
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::Foe(0),
        },
        SlotChoice::NONE,
    ];
    let branches = generate_instructions_from_side_actions(&mut state, &actions, &actions, false);
    assert_eq!(branches.len(), 2);
    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        let attacks_first = state.side_one.pokemon[PokemonIndex::P0].hp == 1;
        let expected = if attacks_first { 44.0 } else { 56.0 };
        assert!((branch.percentage - expected).abs() < 0.001);
        assert_eq!(
            state.side_two.pokemon[PokemonIndex::P0].hp,
            i16::from(!attacks_first)
        );
        assert_eq!(
            state.side_one.pokemon[PokemonIndex::P0].item,
            Items::QUICKCLAW
        );
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
}
