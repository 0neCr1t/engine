#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MOVES};
use poke_engine::decision::{generate_instructions_from_side_actions, side_action_from_string};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::instruction::{BoostInstruction, Instruction, StateInstructions};
use poke_engine::state::{
    ActiveSlot, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonType, SideReference, State,
};

use PokemonIndex::{P0, P1, P2, P3};
use SideReference::{SideOne, SideTwo};

fn battle() -> State {
    let mut state = State::default();
    for (side_index, side) in
        IntoIterator::into_iter([&mut state.side_one, &mut state.side_two]).enumerate()
    {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..Default::default()
        });
        for (index, pokemon) in side.pokemon.pkmn.iter_mut().enumerate() {
            pokemon.speed = 100 - (side_index * 10 + index) as i16;
            pokemon.hp = if index < 3 { 200 } else { 0 };
            pokemon.maxhp = 200;
            pokemon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            pokemon.ability = Abilities::NONE;
            pokemon.item = Items::NONE;
        }
    }
    state
}

fn set_move(pokemon: &mut Pokemon, id: Choices) {
    pokemon.moves.m0.id = id;
    pokemon.moves.m0.choice = MOVES[&id].clone();
}

fn turn(state: &mut State, one: &str, two: &str, branch_on_damage: bool) -> Vec<StateInstructions> {
    state.validate().unwrap();
    let one = side_action_from_string(one, &state.side_one).unwrap();
    let two = side_action_from_string(two, &state.side_two).unwrap();
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(state, &one, &two, branch_on_damage);
    assert_eq!(format!("{state:?}"), before);
    let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.001);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.validate().unwrap();
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before, "{branch:?}");
    }
    branches
}

#[test]
fn ally_drag_entry_uses_real_foes_and_reverses_every_branch() {
    for (move_id, name) in [
        (Choices::ROAR, "roar"),
        (Choices::WHIRLWIND, "whirlwind"),
        (Choices::DRAGONTAIL, "dragontail"),
        (Choices::CIRCLETHROW, "circlethrow"),
    ] {
        for (herb, ability, held_item) in [
            (Items::WHITEHERB, Abilities::INTIMIDATE, Items::CHOICEBAND),
            #[cfg(any(feature = "gen9", feature = "champions"))]
            (Items::MIRRORHERB, Abilities::DOWNLOAD, Items::NONE),
        ] {
            for (actor, target, action) in [
                (P0, P1, format!("{name},-2;none")),
                (P1, P0, format!("none;{name},-1")),
                (P0, P0, format!("{name},0;none")),
                (P1, P1, format!("none;{name},1")),
            ] {
                let mut state = battle();
                let allied = action.contains('-');
                let dragged_side = if allied { SideOne } else { SideTwo };
                set_move(&mut state.side_one.pokemon[actor], move_id);
                let side = state.get_side(&dragged_side);
                side.pokemon[target].item = herb;
                if allied && actor == P1 {
                    side.pokemon[target].ability = Abilities::CLEARBODY;
                }
                side.pokemon[P2].ability = ability;
                side.pokemon[P2].item = held_item;
                side.pokemon[P3].hp = 200;

                let branches = turn(&mut state, &action, "none;none", true);
                let mut entered = false;
                for branch in branches {
                    if !branch.instruction_list.iter().any(|instruction| {
                        matches!(instruction, Instruction::Switch(s) if s.next_index == P2)
                    }) {
                        continue;
                    }
                    entered = true;
                    let mut boosts = vec![];
                    for instruction in &branch.instruction_list {
                        if let Instruction::Boost(boost) = instruction {
                            boosts.push(boost.clone());
                        }
                    }
                    let expected = if ability == Abilities::INTIMIDATE {
                        vec![
                            BoostInstruction {
                                side_ref: dragged_side.get_other_side(),
                                stat: PokemonBoostableStat::Attack,
                                amount: -1,
                            };
                            2
                        ]
                    } else {
                        vec![BoostInstruction {
                            side_ref: dragged_side,
                            stat: PokemonBoostableStat::SpecialAttack,
                            amount: 1,
                        }]
                    };
                    assert_eq!(boosts, expected, "{action} with {ability:?}");
                    state.apply_instructions(&branch.instruction_list);
                    let side = state.get_side_immutable(&dragged_side);
                    assert_eq!(side.pokemon[target].item, herb);
                    assert_eq!(side.pokemon[P2].item, held_item);
                    state.reverse_instructions(&branch.instruction_list);
                }
                assert!(entered, "{} with {:?}", action, ability);
            }
        }
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn ally_drag_screen_cleaner_clears_all_screens_on_both_sides() {
    use poke_engine::instruction::ChangeSideConditionInstruction;
    use poke_engine::state::PokemonSideCondition::{AuroraVeil, LightScreen, Reflect};

    let mut state = battle();
    set_move(&mut state.side_one.pokemon[P1], Choices::ROAR);
    state.side_one.pokemon[P2].ability = Abilities::SCREENCLEANER;
    state.side_two.pokemon[P2].hp = 0;
    let mut expected = Vec::new();
    for (side_ref, turns) in [(SideOne, [1, 2, 3]), (SideTwo, [4, 5, 6])] {
        for (side_condition, amount) in IntoIterator::into_iter([Reflect, LightScreen, AuroraVeil])
            .zip(IntoIterator::into_iter(turns))
        {
            state
                .get_side(&side_ref)
                .update_side_condition(side_condition, amount);
            expected.push(ChangeSideConditionInstruction {
                side_ref,
                side_condition,
                amount: -amount,
            });
        }
    }

    for branch in turn(&mut state, "none;roar,-1", "none;none", false) {
        let actual: Vec<_> = branch
            .instruction_list
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::ChangeSideCondition(change) => Some(change.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(actual.len(), expected.len());
        assert!(expected.iter().all(|change| actual.contains(change)));
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn ally_hazards_use_the_real_foe_side_and_layer_limits() {
    use poke_engine::instruction::ChangeSideConditionInstruction;
    use poke_engine::state::PokemonSideCondition::{Spikes, Stealthrock, ToxicSpikes};

    for (move_id, action, hazard, max_layers, debris) in [
        (Choices::STONEAXE, "stoneaxe,-2;none", Stealthrock, 1, None),
        (
            Choices::CEASELESSEDGE,
            "ceaselessedge,-2;none",
            Spikes,
            3,
            None,
        ),
        (
            Choices::EARTHQUAKE,
            "earthquake;none",
            ToxicSpikes,
            2,
            Some(P1),
        ),
        (
            Choices::DOUBLEKICK,
            "doublekick,-2;none",
            ToxicSpikes,
            2,
            Some(P1),
        ),
    ] {
        for (user_layers, foe_layers) in [(max_layers, max_layers - 1), (0, max_layers)] {
            let mut state = battle();
            set_move(&mut state.side_one.pokemon[P0], move_id);
            if let Some(target) = debris {
                state.side_one.pokemon[target].ability = Abilities::TOXICDEBRIS;
            }
            state.side_one.update_side_condition(hazard, user_layers);
            state.side_two.update_side_condition(hazard, foe_layers);
            let branches = turn(&mut state, action, "none;none", false);
            let hits = branches.iter().filter(|branch| {
                branch
                    .instruction_list
                    .iter()
                    .any(|i| matches!(i, Instruction::Damage(damage) if damage.side_ref == SideOne))
            });
            let mut hit = false;
            for branch in hits {
                hit = true;
                let effects: Vec<_> = branch
                    .instruction_list
                    .iter()
                    .filter_map(|instruction| match instruction {
                        Instruction::ChangeSideCondition(i) if i.side_condition == hazard => {
                            Some(i.clone())
                        }
                        _ => None,
                    })
                    .collect();
                let expected = ChangeSideConditionInstruction {
                    side_ref: SideTwo,
                    side_condition: hazard,
                    amount: 1,
                };
                if foe_layers < max_layers {
                    assert_eq!(effects, vec![expected]);
                } else {
                    assert!(effects.is_empty());
                }
            }
            assert!(hit, "{}", action);
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn ally_resist_berries_check_only_real_foes_for_unnerve() {
    use poke_engine::engine::state::PokemonVolatileStatus;

    for (source, slot, suppressed, consumed) in [
        (SideOne, P0, false, true),
        (SideTwo, P0, false, false),
        (SideTwo, P1, false, false),
        (SideTwo, P1, true, true),
    ] {
        let mut state = battle();
        set_move(&mut state.side_one.pokemon[P0], Choices::EARTHQUAKE);
        state.side_one.pokemon[P1].types = (PokemonType::STEEL, PokemonType::PSYCHIC);
        state.side_one.pokemon[P1].item = Items::SHUCABERRY;
        let side = state.get_side(&source);
        side.pokemon[slot].ability = Abilities::UNNERVE;
        if suppressed {
            side.slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::GASTROACID);
        }

        for branch in turn(&mut state, "earthquake;none", "none;none", false) {
            let changes = branch
                .instruction_list
                .iter()
                .filter(|i| {
                    matches!(i, Instruction::ChangeItem(item)
                    if item.side_ref == SideOne && item.current_item == Items::SHUCABERRY
                        && item.new_item == Items::NONE)
                })
                .count();
            assert_eq!(changes, usize::from(consumed));
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn allied_stat_drops_do_not_trigger_defiant_or_competitive() {
    for (ability, stat) in [
        (Abilities::DEFIANT, PokemonBoostableStat::Attack),
        (Abilities::COMPETITIVE, PokemonBoostableStat::SpecialAttack),
    ] {
        let mut state = battle();
        set_move(&mut state.side_one.pokemon[P1], Choices::BULLDOZE);
        state.side_one.pokemon[P0].ability = ability;
        state.side_two.pokemon[P1].ability = ability;

        for branch in turn(&mut state, "none;bulldoze", "none;none", false) {
            let boosts: Vec<_> = branch
                .instruction_list
                .iter()
                .filter_map(|instruction| match instruction {
                    Instruction::Boost(boost) => Some((boost.side_ref, boost.stat, boost.amount)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                boosts,
                vec![
                    (SideOne, PokemonBoostableStat::Speed, -1),
                    (SideTwo, PokemonBoostableStat::Speed, -1),
                    (SideTwo, PokemonBoostableStat::Speed, -1),
                    (SideTwo, stat, 2),
                ]
            );
        }
    }
}
