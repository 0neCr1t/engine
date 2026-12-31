#![cfg(any(feature = "champions", feature = "gen9"))]

#[test]
fn wind_and_slicing_moves_match_showdown() {
    use poke_engine::choices::{Flags, MOVES};

    let flagged = |flag: fn(&Flags) -> bool| {
        let mut names: Vec<String> = MOVES
            .iter()
            .filter(|(_, choice)| flag(&choice.flags))
            .map(|(id, _)| format!("{id:?}"))
            .collect();
        names.sort_unstable();
        names
    };
    let wind: Vec<&str> = "AEROBLAST AIRCUTTER BLEAKWINDSTORM BLIZZARD FAIRYWIND GUST HEATWAVE \
        HURRICANE ICYWIND PETALBLIZZARD SANDSEARSTORM SANDSTORM SPRINGTIDESTORM TAILWIND TWISTER \
        WHIRLWIND WILDBOLTSTORM"
        .split_whitespace()
        .collect();
    let champions_claws = if cfg!(feature = "champions") {
        "CRUSHCLAW DIRECLAW DRAGONCLAW METALCLAW SHADOWCLAW"
    } else {
        ""
    };
    let mut slicing: Vec<&str> = "AERIALACE AIRCUTTER AIRSLASH AQUACUTTER BEHEMOTHBLADE \
        BITTERBLADE CEASELESSEDGE CROSSPOISON CUT FURYCUTTER KOWTOWCLEAVE LEAFBLADE MIGHTYCLEAVE \
        NIGHTSLASH POPULATIONBOMB PSYBLADE PSYCHOCUT RAZORLEAF RAZORSHELL SACREDSWORD SECRETSWORD \
        SLASH SOLARBLADE STONEAXE TACHYONCUTTER XSCISSOR"
        .split_whitespace()
        .chain(champions_claws.split_whitespace())
        .collect();
    slicing.sort_unstable();

    assert_eq!(flagged(|flags| flags.wind), wind);
    assert_eq!(flagged(|flags| flags.slicing), slicing);
}

#[cfg(feature = "champions")]
mod champions {
    use poke_engine::choices::{Choices, Effect, MoveTarget, MOVES};
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
    use poke_engine::engine::items::Items;
    use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
    use poke_engine::instruction::{Instruction, StateInstructions};
    use poke_engine::state::{
        PokemonBoostableStat, PokemonMoveIndex, PokemonStatus, PokemonType, SideReference, State,
    };

    fn battle(attack: Choices) -> State {
        let mut state = State::default();
        for (side, move_id) in [
            (&mut state.side_one, attack),
            (&mut state.side_two, Choices::SPLASH),
        ] {
            side.get_active()
                .replace_move(PokemonMoveIndex::M0, move_id);
        }
        state.side_one.get_active().speed = 200;
        state
    }

    fn simulate(state: &mut State) -> Vec<(StateInstructions, State)> {
        let before = format!("{:?}", state);
        let action = MoveChoice::Move(PokemonMoveIndex::M0);
        let branches = generate_instructions_from_move_pair(state, &action, &action, false);
        assert_eq!(format!("{:?}", state), before);
        let mass: f32 = branches.iter().map(|branch| branch.percentage).sum();
        assert!((mass - 100.0).abs() < 0.01, "{}", mass);
        branches
            .into_iter()
            .map(|branch| {
                state.apply_instructions(&branch.instruction_list);
                let after = state.clone();
                state.reverse_instructions(&branch.instruction_list);
                assert_eq!(format!("{:?}", state), before);
                (branch, after)
            })
            .collect()
    }

    fn chance(
        branches: &[(StateInstructions, State)],
        matches: impl Fn(&StateInstructions, &State) -> bool,
    ) -> f32 {
        branches
            .iter()
            .filter(|(branch, after)| matches(branch, after))
            .map(|(branch, _)| branch.percentage)
            .sum()
    }

    fn max_damage(state: &mut State) -> i16 {
        let hp = state.side_two.get_active_immutable().hp;
        simulate(state)
            .iter()
            .map(|(_, after)| hp - after.side_two.get_active_immutable().hp)
            .max()
            .unwrap()
    }

    #[test]
    fn champions_move_data_matches_pinned_values() {
        for (id, power, accuracy) in [
            (Choices::CLANGOROUSSOUL, 0.0, f32::INFINITY),
            (Choices::CRABHAMMER, 100.0, 95.0),
            (Choices::DRAGONHAMMER, 100.0, 100.0),
            (Choices::FROSTBREATH, 60.0, 100.0),
            (Choices::MAKEITRAIN, 120.0, 95.0),
            (Choices::METALSOUND, 0.0, 100.0),
            (Choices::METEORASSAULT, 170.0, 100.0),
            (Choices::ROCKSLIDE, 75.0, 95.0),
            (Choices::SCREECH, 0.0, 100.0),
            (Choices::SLASH, 80.0, 100.0),
            (Choices::STEELWING, 70.0, 100.0),
            (Choices::SYRUPBOMB, 60.0, 90.0),
        ] {
            let choice = &MOVES[&id];
            assert_eq!(
                (choice.base_power, choice.accuracy),
                (power, accuracy),
                "{:?}",
                id
            );
        }
        let boost = MOVES[&Choices::MAKEITRAIN].boost.as_ref().unwrap();
        assert_eq!(boost.target, MoveTarget::User);
        assert_eq!(boost.boosts.special_attack, -2);
        for id in [Choices::CRUSHCLAW, Choices::DIRECLAW, Choices::METALCLAW] {
            assert!(MOVES[&id].flags.slicing, "{:?}", id);
        }
        assert!(MOVES[&Choices::DOUBLESHOCK].flags.punch);
        assert!(MOVES[&Choices::DRAGONCHEER].flags.sound);
        assert!(MOVES[&Choices::FREEZEDRY].secondaries.is_none());
        assert_eq!(MOVES[&Choices::GROWTH].move_type, PokemonType::GRASS);
        let secondaries = MOVES[&Choices::ROCKSLIDE].secondaries.as_ref().unwrap();
        assert_eq!(secondaries.len(), 1);
        assert_eq!(secondaries[0].chance, 20.0);
        assert_eq!(secondaries[0].target, MoveTarget::Opponent);
        assert_eq!(
            secondaries[0].effect,
            Effect::VolatileStatus(PokemonVolatileStatus::FLINCH)
        );
    }

    #[test]
    fn make_it_rain_hits_and_drops_special_attack() {
        let branches = simulate(&mut battle(Choices::MAKEITRAIN));
        let hit = chance(&branches, |_, after| {
            let damaged = after.side_two.get_active_immutable().hp < 100;
            assert_eq!(damaged, after.side_one.special_attack_boost == -2);
            damaged
        });
        assert!((hit - 95.0).abs() < 0.01, "{}", hit);
    }

    #[test]
    fn rock_slide_hits_and_flinches_at_champions_rates_in_singles() {
        let branches = simulate(&mut battle(Choices::ROCKSLIDE));
        let hit = chance(&branches, |_, after| {
            after.side_two.get_active_immutable().hp < 100
        });
        let flinch = chance(&branches, |branch, _| {
            branch.instruction_list.iter().any(|instruction| {
                matches!(instruction, Instruction::ApplyVolatileStatus(applied)
                    if applied.side_ref == SideReference::SideTwo
                        && applied.volatile_status == PokemonVolatileStatus::FLINCH)
            })
        });
        assert!((hit - 95.0).abs() < 0.01, "{}", hit);
        assert!((flinch - 19.0).abs() < 0.01, "{}", flinch);
    }

    #[test]
    fn freeze_dry_never_freezes_in_singles() {
        let branches = simulate(&mut battle(Choices::FREEZEDRY));
        let frozen = chance(&branches, |_, after| {
            after.side_two.get_active_immutable().status == PokemonStatus::FREEZE
        });
        assert_eq!(frozen, 0.0);
    }

    #[test]
    fn move_flags_trigger_ability_boosts_in_singles() {
        for (attack, ability) in [
            (Choices::CRUSHCLAW, Abilities::SHARPNESS),
            (Choices::DIRECLAW, Abilities::SHARPNESS),
            (Choices::METALCLAW, Abilities::SHARPNESS),
            (Choices::DOUBLESHOCK, Abilities::IRONFIST),
        ] {
            let mut state = battle(attack);
            state.side_one.get_active().types = (PokemonType::ELECTRIC, PokemonType::TYPELESS);
            state.side_two.get_active().maxhp = 500;
            state.side_two.get_active().hp = 500;
            let plain = max_damage(&mut state);
            state.side_one.get_active().ability = ability;
            let boosted = max_damage(&mut state);
            assert!(boosted > plain, "{:?}: {} {}", attack, plain, boosted);
        }
    }

    #[test]
    fn clangorous_soul_ignores_accuracy_drops_in_singles() {
        let mut state = battle(Choices::CLANGOROUSSOUL);
        state.side_one.accuracy_boost = -6;
        let branches = simulate(&mut state);
        assert_eq!(branches.len(), 1);
        let user = &branches[0].1.side_one;
        assert_eq!(user.get_active_immutable().hp, 67);
        for stat in [
            PokemonBoostableStat::Attack,
            PokemonBoostableStat::Defense,
            PokemonBoostableStat::SpecialAttack,
            PokemonBoostableStat::SpecialDefense,
            PokemonBoostableStat::Speed,
        ] {
            assert_eq!(user.get_boost_from_boost_enum(&stat), 1);
        }
    }

    #[test]
    fn growth_is_grass_for_protean_and_ignores_sap_sipper_in_singles() {
        let mut state = battle(Choices::GROWTH);
        state.side_one.get_active().ability = Abilities::PROTEAN;
        state.side_two.get_active().ability = Abilities::SAPSIPPER;
        let branches = simulate(&mut state);
        assert_eq!(branches.len(), 1);
        let after = &branches[0].1;
        assert_eq!(
            after.side_one.get_active_immutable().types.0,
            PokemonType::GRASS
        );
        assert_eq!(after.side_one.attack_boost, 1);
        assert_eq!(after.side_one.special_attack_boost, 1);
        assert_eq!(after.side_two.attack_boost, 0);
    }

    #[test]
    fn dragon_cheer_fails_without_triggering_throat_spray_in_singles() {
        let mut state = battle(Choices::DRAGONCHEER);
        state.side_one.get_active().item = Items::THROATSPRAY;
        let branches = simulate(&mut state);
        assert_eq!(branches.len(), 1);
        assert!(branches[0].0.instruction_list.is_empty());
    }
}

#[cfg(all(feature = "gen9", not(feature = "champions")))]
#[test]
fn gen9_move_data_is_unchanged() {
    use poke_engine::choices::{Choices, MOVES};

    for (id, power, accuracy) in [
        (Choices::CRABHAMMER, 100.0, 90.0),
        (Choices::DRAGONHAMMER, 90.0, 100.0),
        (Choices::SYRUPBOMB, 60.0, 85.0),
        (Choices::MAKEITRAIN, 120.0, 100.0),
        (Choices::METEORASSAULT, 150.0, 100.0),
        (Choices::ROCKSLIDE, 75.0, 90.0),
        (Choices::SLASH, 70.0, 100.0),
    ] {
        let choice = &MOVES[&id];
        assert_eq!(
            (choice.base_power, choice.accuracy),
            (power, accuracy),
            "{:?}",
            id
        );
    }
    assert_eq!(
        MOVES[&Choices::MAKEITRAIN]
            .boost
            .as_ref()
            .unwrap()
            .boosts
            .special_attack,
        -1
    );
}
