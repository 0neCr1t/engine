#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
#[cfg(any(feature = "gen5", feature = "gen6"))]
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
#[cfg(not(feature = "gen4"))]
use poke_engine::instruction::BoostInstruction;
#[cfg(feature = "gen4")]
use poke_engine::instruction::ChangeStatusInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, DamageInstruction, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions, SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
#[cfg(not(feature = "gen4"))]
use poke_engine::state::PokemonBoostableStat;
use poke_engine::state::{
    PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, SideReference, State,
};

fn singles_state(
    attack: Choices,
    attacker_ability: Abilities,
    defender_ability: Abilities,
) -> State {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.id = PokemonName::PIKACHU;
    attacker.types = (PokemonType::TYPELESS, PokemonType::TYPELESS);
    attacker.base_types = attacker.types;
    attacker.hp = 400;
    attacker.maxhp = 400;
    attacker.speed = 200;
    attacker.ability = attacker_ability;
    attacker.base_ability = attacker_ability;
    attacker.replace_move(PokemonMoveIndex::M0, attack);

    let defender = state.side_two.get_active();
    defender.id = PokemonName::MEW;
    defender.types = (PokemonType::TYPELESS, PokemonType::TYPELESS);
    defender.base_types = defender.types;
    defender.hp = 700;
    defender.maxhp = 700;
    defender.speed = 100;
    defender.ability = defender_ability;
    defender.base_ability = defender_ability;
    defender.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

    state
}

fn run_turn(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{:?}", state);
    let choice = MoveChoice::Move(PokemonMoveIndex::M0);
    let branches = generate_instructions_from_move_pair(state, &choice, &choice, false);
    assert_eq!(format!("{:?}", state), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    branches
}

fn certain(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list,
    }]
}

fn hit_foe(damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount,
    })
}

fn hit_self(damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount,
    })
}

#[cfg(not(feature = "gen4"))]
fn boost_foe_spa() -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::SpecialAttack,
        amount: 1,
    })
}

#[test]
fn storm_drain_absorbs_only_from_gen5() {
    let mut state = singles_state(Choices::SURF, Abilities::NONE, Abilities::STORMDRAIN);

    let branches = run_turn(&mut state);

    #[cfg(feature = "gen4")]
    assert_eq!(branches, certain(vec![hit_foe(74)]));
    #[cfg(not(feature = "gen4"))]
    assert_eq!(branches, certain(vec![boost_foe_spa()]));
}

#[test]
fn lightning_rod_absorbs_only_from_gen5() {
    let mut state = singles_state(
        Choices::THUNDERSHOCK,
        Abilities::NONE,
        Abilities::LIGHTNINGROD,
    );

    let branches = run_turn(&mut state);

    #[cfg(feature = "gen4")]
    assert_eq!(
        branches,
        vec![
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![hit_foe(32)],
            },
            StateInstructions {
                percentage: 10.0,
                instruction_list: vec![
                    hit_foe(32),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::PARALYZE,
                    }),
                ],
            },
        ]
    );
    #[cfg(not(feature = "gen4"))]
    assert_eq!(branches, certain(vec![boost_foe_spa()]));
}

#[test]
fn guts_and_toxic_boost_only_boost_physical_moves_and_champions_toxic_boost_doubles() {
    let mut guts_phys = singles_state(Choices::STRENGTH, Abilities::GUTS, Abilities::NONE);
    guts_phys.side_one.get_active().status = PokemonStatus::POISON;
    let mut guts_spec = singles_state(Choices::SHOCKWAVE, Abilities::GUTS, Abilities::NONE);
    guts_spec.side_one.get_active().status = PokemonStatus::POISON;

    let mut toxic_phys = singles_state(Choices::STRENGTH, Abilities::TOXICBOOST, Abilities::NONE);
    toxic_phys.side_one.get_active().status = PokemonStatus::POISON;
    let mut toxic_spec = singles_state(Choices::SHOCKWAVE, Abilities::TOXICBOOST, Abilities::NONE);
    toxic_spec.side_one.get_active().status = PokemonStatus::POISON;

    let poison_tick = hit_self(50);

    assert_eq!(
        run_turn(&mut guts_phys),
        certain(vec![hit_foe(94), poison_tick.clone()])
    );
    assert_eq!(
        run_turn(&mut guts_spec),
        certain(vec![hit_foe(48), poison_tick.clone()])
    );

    #[cfg(feature = "champions")]
    assert_eq!(
        run_turn(&mut toxic_phys),
        certain(vec![hit_foe(125), poison_tick.clone()])
    );
    #[cfg(not(feature = "champions"))]
    assert_eq!(
        run_turn(&mut toxic_phys),
        certain(vec![hit_foe(94), poison_tick.clone()])
    );

    assert_eq!(
        run_turn(&mut toxic_spec),
        certain(vec![hit_foe(48), poison_tick])
    );
}

#[test]
fn flare_boost_and_solar_power_only_boost_special_moves_and_solar_power_uses_harsh_sun() {
    let mut flare_spec = singles_state(Choices::SHOCKWAVE, Abilities::FLAREBOOST, Abilities::NONE);
    flare_spec.side_one.get_active().status = PokemonStatus::BURN;
    let mut flare_phys = singles_state(Choices::STRENGTH, Abilities::FLAREBOOST, Abilities::NONE);
    flare_phys.side_one.get_active().status = PokemonStatus::BURN;

    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    let burn_tick = hit_self(50);
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    let burn_tick = hit_self(25);

    assert_eq!(
        run_turn(&mut flare_spec),
        certain(vec![hit_foe(71), burn_tick.clone()])
    );
    assert_eq!(
        run_turn(&mut flare_phys),
        certain(vec![hit_foe(31), burn_tick])
    );

    for weather in [Weather::SUN, Weather::HARSHSUN] {
        let mut solar_spec =
            singles_state(Choices::SHOCKWAVE, Abilities::SOLARPOWER, Abilities::NONE);
        solar_spec.weather.weather_type = weather;
        solar_spec.weather.turns_remaining = -1;

        let mut solar_phys =
            singles_state(Choices::STRENGTH, Abilities::SOLARPOWER, Abilities::NONE);
        solar_phys.weather.weather_type = weather;
        solar_phys.weather.turns_remaining = -1;

        assert_eq!(
            run_turn(&mut solar_spec),
            certain(vec![hit_foe(71), hit_self(50)])
        );
        assert_eq!(
            run_turn(&mut solar_phys),
            certain(vec![hit_foe(63), hit_self(50)])
        );
    }
}

#[test]
fn battery_does_not_boost_its_holder_in_singles() {
    let mut battery = singles_state(Choices::SHOCKWAVE, Abilities::BATTERY, Abilities::NONE);

    assert_eq!(run_turn(&mut battery), certain(vec![hit_foe(48)]));
}

#[cfg(feature = "gen4")]
#[test]
fn thunder_wave_paralyzes_a_lightning_rod_holder_in_gen4() {
    let mut state = singles_state(
        Choices::THUNDERWAVE,
        Abilities::NONE,
        Abilities::LIGHTNINGROD,
    );

    assert_eq!(
        run_turn(&mut state),
        certain(vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideTwo,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::PARALYZE,
        })])
    );
}

#[cfg(any(feature = "gen5", feature = "gen6"))]
#[test]
fn soul_dew_only_reduces_moves_that_target_special_defense() {
    for (attack, damage_amount) in [
        (Choices::PSYSHOCK, 63),
        (Choices::SECRETSWORD, 67),
        (Choices::SHOCKWAVE, 32),
    ] {
        let mut state = singles_state(attack, Abilities::NONE, Abilities::NONE);
        let holder = state.side_two.get_active();
        holder.id = PokemonName::LATIAS;
        holder.item = Items::SOULDEW;

        assert_eq!(run_turn(&mut state), certain(vec![hit_foe(damage_amount)]));
    }
}

#[test]
fn psyshock_and_secret_sword_use_defense_modifiers_not_special_defense_modifiers() {
    let mut psyshock_base = singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::NONE);
    assert_eq!(run_turn(&mut psyshock_base), certain(vec![hit_foe(63)]));

    let mut fur_coat = singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::FURCOAT);
    assert_eq!(run_turn(&mut fur_coat), certain(vec![hit_foe(32)]));

    let mut fur_coat_secret =
        singles_state(Choices::SECRETSWORD, Abilities::NONE, Abilities::FURCOAT);
    assert_eq!(run_turn(&mut fur_coat_secret), certain(vec![hit_foe(34)]));

    let mut marvel_scale =
        singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::MARVELSCALE);
    marvel_scale.side_two.get_active().status = PokemonStatus::PARALYZE;
    assert_eq!(run_turn(&mut marvel_scale), certain(vec![hit_foe(42)]));

    let mut grass_pelt = singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::GRASSPELT);
    grass_pelt.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    grass_pelt.terrain.turns_remaining = 5;
    assert_eq!(
        run_turn(&mut grass_pelt),
        certain(vec![
            hit_foe(42),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideTwo,
                heal_amount: 42,
            }),
            Instruction::DecrementTerrainTurnsRemaining,
        ])
    );

    let mut sword = singles_state(Choices::PSYSHOCK, Abilities::SWORDOFRUIN, Abilities::NONE);
    assert_eq!(run_turn(&mut sword), certain(vec![hit_foe(84)]));

    let mut sword_secret = singles_state(
        Choices::SECRETSWORD,
        Abilities::SWORDOFRUIN,
        Abilities::NONE,
    );
    assert_eq!(run_turn(&mut sword_secret), certain(vec![hit_foe(88)]));

    let mut beads = singles_state(Choices::PSYSHOCK, Abilities::BEADSOFRUIN, Abilities::NONE);
    assert_eq!(run_turn(&mut beads), certain(vec![hit_foe(63)]));

    let mut beads_secret = singles_state(
        Choices::SECRETSWORD,
        Abilities::BEADSOFRUIN,
        Abilities::NONE,
    );
    assert_eq!(run_turn(&mut beads_secret), certain(vec![hit_foe(67)]));

    for def_volatile in [
        PokemonVolatileStatus::PROTOSYNTHESISDEF,
        PokemonVolatileStatus::QUARKDRIVEDEF,
    ] {
        let mut state = singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::NONE);
        state.side_two.volatile_statuses.insert(def_volatile);
        assert_eq!(run_turn(&mut state), certain(vec![hit_foe(49)]));
    }

    for spd_volatile in [
        PokemonVolatileStatus::PROTOSYNTHESISSPD,
        PokemonVolatileStatus::QUARKDRIVESPD,
    ] {
        let mut state = singles_state(Choices::PSYSHOCK, Abilities::NONE, Abilities::NONE);
        state.side_two.volatile_statuses.insert(spd_volatile);
        assert_eq!(run_turn(&mut state), certain(vec![hit_foe(63)]));
    }

    let mut normal_spec_fur =
        singles_state(Choices::SHOCKWAVE, Abilities::NONE, Abilities::FURCOAT);
    assert_eq!(run_turn(&mut normal_spec_fur), certain(vec![hit_foe(48)]));

    let mut normal_spec_beads =
        singles_state(Choices::SHOCKWAVE, Abilities::BEADSOFRUIN, Abilities::NONE);
    assert_eq!(run_turn(&mut normal_spec_beads), certain(vec![hit_foe(63)]));

    let mut normal_spec_spd = singles_state(Choices::SHOCKWAVE, Abilities::NONE, Abilities::NONE);
    normal_spec_spd
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTOSYNTHESISSPD);
    assert_eq!(run_turn(&mut normal_spec_spd), certain(vec![hit_foe(37)]));
}

#[test]
fn dark_aura_and_fairy_aura_apply_once_from_either_side_and_invert_with_aura_break() {
    for (attack, aura, base, boosted, broken) in [
        (Choices::BRUTALSWING, Abilities::DARKAURA, 48, 63, 36),
        (Choices::DAZZLINGGLEAM, Abilities::FAIRYAURA, 63, 84, 48),
    ] {
        let mut none = singles_state(attack, Abilities::NONE, Abilities::NONE);
        assert_eq!(run_turn(&mut none), certain(vec![hit_foe(base)]));

        let mut atk_only = singles_state(attack, aura, Abilities::NONE);
        assert_eq!(run_turn(&mut atk_only), certain(vec![hit_foe(boosted)]));

        let mut def_only = singles_state(attack, Abilities::NONE, aura);
        assert_eq!(run_turn(&mut def_only), certain(vec![hit_foe(boosted)]));

        let mut both_sides = singles_state(attack, aura, aura);
        assert_eq!(run_turn(&mut both_sides), certain(vec![hit_foe(boosted)]));

        let mut aura_vs_break = singles_state(attack, aura, Abilities::AURABREAK);
        assert_eq!(run_turn(&mut aura_vs_break), certain(vec![hit_foe(broken)]));

        let mut break_vs_aura = singles_state(attack, Abilities::AURABREAK, aura);
        assert_eq!(run_turn(&mut break_vs_aura), certain(vec![hit_foe(broken)]));

        let mut suppressed = singles_state(attack, Abilities::NEUTRALIZINGGAS, aura);
        assert_eq!(run_turn(&mut suppressed), certain(vec![hit_foe(base)]));

        let mut unrelated = singles_state(Choices::SHOCKWAVE, aura, Abilities::AURABREAK);
        assert_eq!(run_turn(&mut unrelated), certain(vec![hit_foe(48)]));
    }
}

#[test]
fn fainted_self_ko_user_does_not_apply_field_abilities_or_count_for_supreme_overlord() {
    #[cfg(feature = "gen4")]
    let explosion_damage = 390;
    #[cfg(not(feature = "gen4"))]
    let explosion_damage = 196;

    let mut exp_base = singles_state(Choices::EXPLOSION, Abilities::NONE, Abilities::NONE);
    assert_eq!(
        run_turn(&mut exp_base),
        certain(vec![hit_self(400), hit_foe(explosion_damage)])
    );

    let mut exp_sword = singles_state(Choices::EXPLOSION, Abilities::SWORDOFRUIN, Abilities::NONE);
    assert_eq!(
        run_turn(&mut exp_sword),
        certain(vec![hit_self(400), hit_foe(explosion_damage)])
    );

    let mut exp_overlord = singles_state(
        Choices::EXPLOSION,
        Abilities::SUPREMEOVERLORD,
        Abilities::NONE,
    );
    assert_eq!(
        run_turn(&mut exp_overlord),
        certain(vec![hit_self(400), hit_foe(explosion_damage)])
    );

    #[cfg(not(feature = "gen4"))]
    {
        let mut exp_overlord_one_ally = singles_state(
            Choices::EXPLOSION,
            Abilities::SUPREMEOVERLORD,
            Abilities::NONE,
        );
        exp_overlord_one_ally.side_one.pokemon[PokemonIndex::P1].id = PokemonName::MEW;
        exp_overlord_one_ally.side_one.pokemon[PokemonIndex::P1].hp = 0;
        assert_eq!(
            run_turn(&mut exp_overlord_one_ally),
            certain(vec![hit_self(400), hit_foe(215)])
        );
    }

    let mut misty_base = singles_state(Choices::MISTYEXPLOSION, Abilities::NONE, Abilities::NONE);
    assert_eq!(
        run_turn(&mut misty_base),
        certain(vec![hit_self(400), hit_foe(79)])
    );

    let mut misty_own_aura = singles_state(
        Choices::MISTYEXPLOSION,
        Abilities::FAIRYAURA,
        Abilities::NONE,
    );
    assert_eq!(
        run_turn(&mut misty_own_aura),
        certain(vec![hit_self(400), hit_foe(79)])
    );

    let mut misty_own_beads = singles_state(
        Choices::MISTYEXPLOSION,
        Abilities::BEADSOFRUIN,
        Abilities::NONE,
    );
    assert_eq!(
        run_turn(&mut misty_own_beads),
        certain(vec![hit_self(400), hit_foe(79)])
    );

    let mut misty_foe_aura = singles_state(
        Choices::MISTYEXPLOSION,
        Abilities::NONE,
        Abilities::FAIRYAURA,
    );
    assert_eq!(
        run_turn(&mut misty_foe_aura),
        certain(vec![hit_self(400), hit_foe(104)])
    );

    let mut normal_overlord = singles_state(
        Choices::STRENGTH,
        Abilities::SUPREMEOVERLORD,
        Abilities::NONE,
    );
    normal_overlord.side_one.pokemon[PokemonIndex::P1].id = PokemonName::MEW;
    normal_overlord.side_one.pokemon[PokemonIndex::P1].hp = 0;
    assert_eq!(run_turn(&mut normal_overlord), certain(vec![hit_foe(69)]));
}

#[test]
fn supreme_overlord_keeps_the_count_it_had_when_it_switched_in() {
    let mut state = singles_state(Choices::STRENGTH, Abilities::NONE, Abilities::NONE);
    let mut overlord = state.side_one.get_active_immutable().clone();
    overlord.ability = Abilities::SUPREMEOVERLORD;
    overlord.base_ability = Abilities::SUPREMEOVERLORD;
    state.side_one.pokemon[PokemonIndex::P1] = overlord;
    state.side_one.pokemon[PokemonIndex::P2].id = PokemonName::MEW;
    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    let switch = |state: &mut State, index| {
        let before = format!("{state:?}");
        let branches = generate_instructions_from_move_pair(
            state,
            &MoveChoice::Switch(index),
            &MoveChoice::Move(PokemonMoveIndex::M0),
            false,
        );
        let instructions = &branches[0].instruction_list;
        state.apply_instructions(instructions);
        state.reverse_instructions(instructions);
        assert_eq!(format!("{state:?}"), before);
        state.apply_instructions(instructions);
        branches
    };
    let switched = |previous_index, next_index| {
        Instruction::Switch(SwitchInstruction {
            side_ref: SideReference::SideOne,
            previous_index,
            next_index,
        })
    };

    assert_eq!(
        switch(&mut state, PokemonIndex::P1),
        certain(vec![
            switched(PokemonIndex::P0, PokemonIndex::P1),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FALLEN1,
            }),
        ])
    );
    assert_eq!(run_turn(&mut state), certain(vec![hit_foe(69)]));
    state.side_one.pokemon[PokemonIndex::P2].hp = 100;
    assert_eq!(run_turn(&mut state), certain(vec![hit_foe(69)]));
    assert_eq!(
        switch(&mut state, PokemonIndex::P0),
        certain(vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FALLEN1,
            }),
            switched(PokemonIndex::P1, PokemonIndex::P0),
        ])
    );

    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    state.side_two.get_active().ability = Abilities::NEUTRALIZINGGAS;
    assert_eq!(
        switch(&mut state, PokemonIndex::P1),
        certain(vec![
            switched(PokemonIndex::P0, PokemonIndex::P1),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FALLEN0,
            }),
        ])
    );
}
