#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
#[cfg(feature = "gen4")]
use poke_engine::instruction::ChangeStatusInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeVolatileStatusDurationInstruction,
    DamageInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions, SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType,
    SideReference, State,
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
    let choice = MoveChoice::Move(PokemonMoveIndex::M0);
    run_choices(state, &choice, &choice)
}

fn switch_side_one(state: &mut State) -> Vec<StateInstructions> {
    run_choices(
        state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    )
}

fn run_choices(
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
fn neutralizing_gas_suppresses_abilities_on_either_side() {
    for (attack, defender_ability) in [
        (Choices::TACKLE, Abilities::MULTISCALE),
        (Choices::EARTHQUAKE, Abilities::LEVITATE),
        (Choices::SURF, Abilities::WATERABSORB),
        (Choices::TOXIC, Abilities::IMMUNITY),
        (Choices::TACKLE, Abilities::STATIC),
        (Choices::PERISHSONG, Abilities::SOUNDPROOF),
    ] {
        let mut plain = singles_state(attack, Abilities::NEUTRALIZINGGAS, Abilities::NONE);
        let mut suppressed = singles_state(attack, Abilities::NEUTRALIZINGGAS, defender_ability);
        assert_eq!(
            run_turn(&mut suppressed),
            run_turn(&mut plain),
            "{defender_ability:?}"
        );
    }

    let mut plain = singles_state(Choices::TACKLE, Abilities::NONE, Abilities::NEUTRALIZINGGAS);
    let mut huge_power = singles_state(
        Choices::TACKLE,
        Abilities::HUGEPOWER,
        Abilities::NEUTRALIZINGGAS,
    );
    assert_eq!(run_turn(&mut huge_power), run_turn(&mut plain));
}

#[test]
fn neutralizing_gas_suppresses_priority_grounding_items_and_weather_abilities() {
    let mut prankster = singles_state(
        Choices::TACKLE,
        Abilities::NEUTRALIZINGGAS,
        Abilities::PRANKSTER,
    );
    let defender = prankster.side_two.get_active();
    defender.hp = 20;
    defender.replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    assert_eq!(run_turn(&mut prankster), certain(vec![hit_foe(20)]));

    let mut plain = singles_state(Choices::SPLASH, Abilities::NEUTRALIZINGGAS, Abilities::NONE);
    let mut cloud_nine = singles_state(
        Choices::SPLASH,
        Abilities::NEUTRALIZINGGAS,
        Abilities::CLOUDNINE,
    );
    for state in [&mut plain, &mut cloud_nine] {
        state.weather.weather_type = Weather::SAND;
        state.weather.turns_remaining = 5;
    }
    assert_eq!(run_turn(&mut cloud_nine), run_turn(&mut plain));

    for (switching_ability, spikes, stealth_rock) in
        [(Abilities::MAGICGUARD, 0, 1), (Abilities::LEVITATE, 1, 0)]
    {
        let mut plain = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::NEUTRALIZINGGAS);
        let mut suppressed =
            singles_state(Choices::SPLASH, Abilities::NONE, Abilities::NEUTRALIZINGGAS);
        for state in [&mut plain, &mut suppressed] {
            state.side_one.side_conditions.spikes = spikes;
            state.side_one.side_conditions.stealth_rock = stealth_rock;
        }
        suppressed.side_one.pokemon[PokemonIndex::P1].ability = switching_ability;
        assert_eq!(
            switch_side_one(&mut suppressed),
            switch_side_one(&mut plain),
            "{switching_ability:?}"
        );
    }
}

#[test]
fn neutralizing_gas_holder_still_suppresses_while_its_self_ko_move_hits() {
    let mut state = singles_state(
        Choices::EXPLOSION,
        Abilities::NEUTRALIZINGGAS,
        Abilities::STURDY,
    );
    let defender = state.side_two.get_active();
    defender.hp = 100;
    defender.maxhp = 100;

    assert_eq!(
        run_turn(&mut state),
        certain(vec![hit_self(400), hit_foe(100)])
    );
}

#[test]
fn gastro_acid_suppresses_huge_power_flash_fire_and_poison_heal() {
    let mut plain = singles_state(Choices::TACKLE, Abilities::NONE, Abilities::NONE);
    let mut huge_power = singles_state(Choices::TACKLE, Abilities::HUGEPOWER, Abilities::NONE);
    huge_power
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);
    assert_eq!(run_turn(&mut huge_power), run_turn(&mut plain));

    let mut plain = singles_state(Choices::EMBER, Abilities::NONE, Abilities::NONE);
    let mut flash_fire = singles_state(Choices::EMBER, Abilities::NONE, Abilities::FLASHFIRE);
    flash_fire
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);
    assert_eq!(run_turn(&mut flash_fire), run_turn(&mut plain));

    let mut poison_heal = singles_state(Choices::SPLASH, Abilities::POISONHEAL, Abilities::NONE);
    poison_heal.side_one.get_active().status = PokemonStatus::POISON;
    poison_heal
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);
    assert_eq!(run_turn(&mut poison_heal), certain(vec![hit_self(50)]));
}

#[test]
fn gastro_acid_suppresses_sticky_hold_against_magician() {
    let mut plain = singles_state(Choices::TACKLE, Abilities::MAGICIAN, Abilities::NONE);
    let mut sticky_hold =
        singles_state(Choices::TACKLE, Abilities::MAGICIAN, Abilities::STICKYHOLD);
    for state in [&mut plain, &mut sticky_hold] {
        state.side_two.get_active().item = Items::SILKSCARF;
    }
    sticky_hold
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);

    let branches = run_turn(&mut sticky_hold);
    assert_eq!(branches, run_turn(&mut plain));
    assert!(matches!(
        branches[0].instruction_list[1],
        Instruction::ChangeItem(_)
    ));
}

#[test]
fn sticky_hold_blocks_theft_while_the_holder_is_alive_and_after_a_gen4_ko() {
    use poke_engine::instruction::ChangeItemInstruction;

    for (attack, ability) in [
        (Choices::THIEF, Abilities::NONE),
        (Choices::TACKLE, Abilities::MAGICIAN),
    ] {
        if ability == Abilities::MAGICIAN && cfg!(any(feature = "gen4", feature = "gen5")) {
            continue;
        }
        for hp in [1, 700] {
            let mut state = singles_state(attack, ability, Abilities::STICKYHOLD);
            state.side_two.get_active().hp = hp;
            state.side_two.get_active().item = Items::CHESTOBERRY;
            let mut control = state.clone();
            control.side_two.get_active().ability = Abilities::NONE;

            let mut expected = run_turn(&mut control);
            assert_eq!(expected.len(), 1);
            let defender = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideTwo,
                current_item: Items::CHESTOBERRY,
                new_item: Items::NONE,
            });
            let attacker = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::NONE,
                new_item: Items::CHESTOBERRY,
            });
            let theft = if attack == Choices::THIEF {
                [defender, attacker]
            } else {
                [attacker, defender]
            };
            assert_eq!(expected[0].instruction_list[1..], theft);
            if hp > 1 || cfg!(feature = "gen4") {
                expected[0].instruction_list.truncate(1);
            }
            assert_eq!(run_turn(&mut state), expected, "{attack:?} at {hp} HP");
        }
    }
}

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn protean_and_libero_use_weather_ball_and_terrain_pulse_types_in_singles() {
    use poke_engine::instruction::ChangeType;

    let winter = if cfg!(any(feature = "gen9", feature = "champions")) {
        Weather::SNOW
    } else {
        Weather::HAIL
    };
    for (attack, ability, weather, terrain, new_type) in [
        (
            Choices::WEATHERBALL,
            Abilities::PROTEAN,
            winter,
            Terrain::NONE,
            PokemonType::ICE,
        ),
        (
            Choices::WEATHERBALL,
            if cfg!(any(feature = "gen6", feature = "gen7")) {
                Abilities::PROTEAN
            } else {
                Abilities::LIBERO
            },
            Weather::RAIN,
            Terrain::NONE,
            PokemonType::WATER,
        ),
        (
            Choices::WEATHERBALL,
            Abilities::PROTEAN,
            Weather::NONE,
            Terrain::NONE,
            PokemonType::NORMAL,
        ),
        (
            Choices::TERRAINPULSE,
            Abilities::LIBERO,
            Weather::NONE,
            Terrain::MISTYTERRAIN,
            PokemonType::FAIRY,
        ),
    ] {
        if attack == Choices::TERRAINPULSE && cfg!(any(feature = "gen6", feature = "gen7")) {
            continue;
        }
        let mut state = singles_state(attack, ability, Abilities::NONE);
        let old_types = (PokemonType::WATER, PokemonType::DARK);
        let new_types = (new_type, PokemonType::TYPELESS);
        state.side_one.get_active().types = old_types;
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = -1;
        let mut control = state.clone();
        control.side_one.get_active().ability = Abilities::NONE;
        control.side_one.get_active().types = new_types;
        let mut expected = run_turn(&mut control);
        assert_eq!(expected.len(), 1);
        assert!(matches!(
            expected[0].instruction_list[0],
            Instruction::Damage(_)
        ));
        expected[0].instruction_list.splice(
            0..0,
            [
                Instruction::ChangeType(ChangeType {
                    side_ref: SideReference::SideOne,
                    new_types,
                    old_types,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::TYPECHANGE,
                }),
            ],
        );
        assert_eq!(run_turn(&mut state), expected, "{attack:?} in {weather:?}");
    }
}

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn protean_and_libero_respect_judgment_plate_and_itemless_multi_attack_in_singles() {
    use poke_engine::instruction::ChangeType;

    let cases = [
        (Choices::JUDGMENT, Items::NONE, false, PokemonType::NORMAL),
        (
            Choices::MULTIATTACK,
            Items::NONE,
            false,
            PokemonType::NORMAL,
        ),
        (
            Choices::JUDGMENT,
            Items::FLAMEPLATE,
            false,
            PokemonType::FIRE,
        ),
        (
            Choices::JUDGMENT,
            Items::FLAMEPLATE,
            true,
            PokemonType::NORMAL,
        ),
    ];

    for ability in [Abilities::PROTEAN, Abilities::LIBERO] {
        if ability == Abilities::LIBERO && cfg!(any(feature = "gen6", feature = "gen7")) {
            continue;
        }
        for (attack, item, embargo, new_type) in cases {
            if attack == Choices::MULTIATTACK && cfg!(feature = "gen6") {
                continue;
            }
            let mut state = singles_state(attack, ability, Abilities::NONE);
            let old_types = (PokemonType::WATER, PokemonType::DARK);
            let new_types = (new_type, PokemonType::TYPELESS);
            state.side_one.get_active().types = old_types;
            state.side_one.get_active().item = item;
            state.side_two.get_active().types = (PokemonType::GRASS, PokemonType::TYPELESS);
            if embargo {
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::EMBARGO);
            }
            let mut control = state.clone();
            let attacker = control.side_one.get_active();
            attacker.ability = Abilities::NONE;
            attacker.types = new_types;
            if embargo {
                attacker.item = Items::NONE;
            }

            let mut expected = run_turn(&mut control);
            assert_eq!(expected.len(), 1);
            assert!(matches!(
                expected[0].instruction_list[0],
                Instruction::Damage(_)
            ));
            expected[0].instruction_list.splice(
                0..0,
                [
                    Instruction::ChangeType(ChangeType {
                        side_ref: SideReference::SideOne,
                        new_types,
                        old_types,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::TYPECHANGE,
                    }),
                ],
            );
            assert_eq!(
                run_turn(&mut state),
                expected,
                "{ability:?}: {attack:?} with {item:?}, Embargo {embargo}"
            );
        }
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn clangorous_soul_uses_thirty_three_percent_in_singles() {
    for (hp, maxhp) in [(50, 150), (49, 150), (1, 1)] {
        let mut state = singles_state(Choices::CLANGOROUSSOUL, Abilities::NONE, Abilities::NONE);
        let attacker = state.side_one.get_active();
        attacker.hp = hp;
        attacker.maxhp = maxhp;

        let branches = run_turn(&mut state);
        let expected = if hp == 50 {
            let mut instructions = vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: -49,
            })];
            instructions.extend(
                [
                    PokemonBoostableStat::Attack,
                    PokemonBoostableStat::Defense,
                    PokemonBoostableStat::SpecialAttack,
                    PokemonBoostableStat::SpecialDefense,
                    PokemonBoostableStat::Speed,
                ]
                .map(|stat| {
                    Instruction::Boost(BoostInstruction {
                        side_ref: SideReference::SideOne,
                        stat,
                        amount: 1,
                    })
                }),
            );
            instructions
        } else {
            Vec::new()
        };
        assert_eq!(branches, certain(expected));
        if hp == 50 {
            state.apply_instructions(&branches[0].instruction_list);
            assert_eq!(state.side_one.get_active().hp, 1);
        }
    }
}

#[test]
fn poison_heal_and_magic_guard_take_poison_damage_under_neutralizing_gas() {
    for ability in [Abilities::POISONHEAL, Abilities::MAGICGUARD] {
        let mut state = singles_state(Choices::SPLASH, ability, Abilities::NEUTRALIZINGGAS);
        state.side_one.get_active().status = PokemonStatus::POISON;
        assert_eq!(
            run_turn(&mut state),
            certain(vec![hit_self(50)]),
            "{ability:?}"
        );
    }
}

#[test]
fn abilities_that_cannot_be_suppressed_stay_active_under_neutralizing_gas() {
    let mut plain = singles_state(Choices::TACKLE, Abilities::NONE, Abilities::DISGUISE);
    let mut gassed = singles_state(
        Choices::TACKLE,
        Abilities::NEUTRALIZINGGAS,
        Abilities::DISGUISE,
    );
    for state in [&mut plain, &mut gassed] {
        state.side_two.get_active().id = PokemonName::MIMIKYU;
    }
    let branches = run_turn(&mut gassed);
    assert_eq!(branches, run_turn(&mut plain));
    assert!(matches!(
        branches[0].instruction_list[0],
        Instruction::FormeChange(_)
    ));

    let mut comatose = singles_state(
        Choices::TOXIC,
        Abilities::NEUTRALIZINGGAS,
        Abilities::COMATOSE,
    );
    assert_eq!(run_turn(&mut comatose), certain(vec![]));

    let mut plain = singles_state(Choices::SPLASH, Abilities::ZEROTOHERO, Abilities::NONE);
    let mut gassed = singles_state(
        Choices::SPLASH,
        Abilities::ZEROTOHERO,
        Abilities::NEUTRALIZINGGAS,
    );
    for state in [&mut plain, &mut gassed] {
        state.side_one.get_active().id = PokemonName::PALAFIN;
    }
    let branches = switch_side_one(&mut gassed);
    assert_eq!(branches, switch_side_one(&mut plain));
    assert!(matches!(
        branches[0].instruction_list[0],
        Instruction::FormeChange(_)
    ));
}

#[test]
fn gastro_acid_fails_against_abilities_that_cannot_be_suppressed() {
    for ability in [
        Abilities::MULTITYPE,
        Abilities::STANCECHANGE,
        Abilities::DISGUISE,
        Abilities::ZEROTOHERO,
    ] {
        let mut state = singles_state(Choices::GASTROACID, Abilities::NONE, ability);
        assert_eq!(run_turn(&mut state), certain(vec![]), "{ability:?}");
    }
}

#[test]
fn neutralizing_gas_switching_out_restarts_the_foes_entry_ability() {
    let mut state = singles_state(
        Choices::SPLASH,
        Abilities::NEUTRALIZINGGAS,
        Abilities::INTIMIDATE,
    );
    let attack_boost = |amount| {
        Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideOne,
            stat: PokemonBoostableStat::Attack,
            amount,
        })
    };

    assert_eq!(
        switch_side_one(&mut state),
        certain(vec![
            attack_boost(-1),
            attack_boost(1),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
        ])
    );
}

#[test]
fn gastro_acid_on_the_neutralizing_gas_holder_restarts_the_foes_entry_ability() {
    let mut state = singles_state(
        Choices::GASTROACID,
        Abilities::INTIMIDATE,
        Abilities::NEUTRALIZINGGAS,
    );

    assert_eq!(
        run_turn(&mut state),
        certain(vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::GASTROACID,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Attack,
                amount: -1,
            }),
        ])
    );
}

#[test]
fn trace_does_not_copy_a_suppressed_neutralizing_gas() {
    let mut state = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::NEUTRALIZINGGAS);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::GASTROACID);

    assert_eq!(
        switch_side_one(&mut state),
        certain(vec![Instruction::Switch(SwitchInstruction {
            side_ref: SideReference::SideOne,
            previous_index: PokemonIndex::P0,
            next_index: PokemonIndex::P1,
        })])
    );
}

#[test]
fn neutralizing_gas_holder_fainting_restarts_the_foes_entry_ability() {
    for (attack, holder_status) in [
        (Choices::TACKLE, PokemonStatus::NONE),
        (Choices::SPLASH, PokemonStatus::POISON),
    ] {
        let mut state = singles_state(attack, Abilities::DROUGHT, Abilities::NEUTRALIZINGGAS);
        let holder = state.side_two.get_active();
        holder.hp = 1;
        holder.status = holder_status;

        let branches = run_turn(&mut state);
        assert_eq!(branches.len(), 1);
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.side_two.get_active().hp, 0);
        assert_eq!(state.weather.weather_type, Weather::SUN, "{attack:?}");
    }

    let mut download = singles_state(
        Choices::TACKLE,
        Abilities::DOWNLOAD,
        Abilities::NEUTRALIZINGGAS,
    );
    download.side_two.get_active().hp = 1;
    assert_eq!(run_turn(&mut download), certain(vec![hit_foe(1)]));
}

#[test]
fn neutralizing_gas_holder_knocked_out_by_hazards_restarts_the_foes_entry_ability() {
    let mut state = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::DROUGHT);
    let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
    holder.ability = Abilities::NEUTRALIZINGGAS;
    holder.hp = 1;
    state.side_one.side_conditions.stealth_rock = 1;

    let branches = switch_side_one(&mut state);
    assert_eq!(branches.len(), 1);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(state.side_one.get_active().hp, 0);
    assert_eq!(state.weather.weather_type, Weather::SUN);
}

#[test]
fn neutralizing_gas_leaving_does_not_reapply_an_active_entry_volatile() {
    for (ability, volatile) in [
        (
            Abilities::PROTOSYNTHESIS,
            PokemonVolatileStatus::PROTOSYNTHESISATK,
        ),
        (Abilities::QUARKDRIVE, PokemonVolatileStatus::QUARKDRIVEATK),
    ] {
        let mut state = singles_state(Choices::SPLASH, Abilities::NEUTRALIZINGGAS, ability);
        state.side_two.volatile_statuses.insert(volatile);

        let branches = switch_side_one(&mut state);

        assert!(
            !branches[0]
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::ApplyVolatileStatus(_))),
            "{:?}",
            ability
        );
    }
}

#[test]
fn neutralizing_gas_leaving_restarts_a_running_slow_start_without_reapplying_it() {
    let mut state = singles_state(
        Choices::SPLASH,
        Abilities::NEUTRALIZINGGAS,
        Abilities::SLOWSTART,
    );
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SLOWSTART);
    state.side_two.volatile_status_durations.slowstart = 3;
    let slow_start_turns = |amount| {
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: SideReference::SideTwo,
            volatile_status: PokemonVolatileStatus::SLOWSTART,
            amount,
        })
    };

    assert_eq!(
        switch_side_one(&mut state),
        certain(vec![
            slow_start_turns(3),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
            slow_start_turns(-1),
        ])
    );
}

#[test]
fn memento_from_a_neutralizing_gas_holder_ignores_the_targets_ability() {
    for ability in [
        Abilities::CLEARBODY,
        Abilities::DEFIANT,
        Abilities::CONTRARY,
    ] {
        let mut state = singles_state(Choices::MEMENTO, Abilities::NEUTRALIZINGGAS, ability);
        let lower_foe = |stat| {
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat,
                amount: -2,
            })
        };

        assert_eq!(
            run_turn(&mut state),
            certain(vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: -400,
                }),
                lower_foe(PokemonBoostableStat::Attack),
                lower_foe(PokemonBoostableStat::SpecialAttack),
            ]),
            "{:?}",
            ability
        );
    }
}

#[test]
fn neutralizing_gas_holder_knocked_out_by_hazards_in_a_double_replacement_restarts_once() {
    for ability in [Abilities::DROUGHT, Abilities::SLOWSTART] {
        for (foe_speed, holder_speed) in [(300, 100), (100, 300)] {
            let mut state = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::NONE);
            state.side_one.get_active().hp = 0;
            state.side_two.get_active().hp = 0;
            let foe = &mut state.side_one.pokemon[PokemonIndex::P1];
            foe.ability = ability;
            foe.speed = foe_speed;
            let holder = &mut state.side_two.pokemon[PokemonIndex::P1];
            holder.ability = Abilities::NEUTRALIZINGGAS;
            holder.speed = holder_speed;
            holder.hp = 1;
            state.side_two.side_conditions.stealth_rock = 1;
            let replacement = MoveChoice::Switch(PokemonIndex::P1);

            let branches = run_choices(&mut state, &replacement, &replacement);

            assert_eq!(branches.len(), 1);
            let starts = branches[0]
                .instruction_list
                .iter()
                .filter(|instruction| {
                    matches!(
                        instruction,
                        Instruction::ChangeWeather(_)
                            | Instruction::ChangeVolatileStatusDuration(_)
                    )
                })
                .count();
            assert_eq!(starts, 1, "{:?} {}", ability, foe_speed);
            state.apply_instructions(&branches[0].instruction_list);
            assert_eq!(state.side_two.get_active().hp, 0);
        }
    }
}

#[test]
fn neutralizing_gas_holder_fainting_restarts_the_foes_entry_ability_in_every_branch() {
    let mut state = singles_state(
        Choices::CROSSCHOP,
        Abilities::DROUGHT,
        Abilities::NEUTRALIZINGGAS,
    );
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);
    state.side_one.volatile_status_durations.confusion = 2;
    let attacker = state.side_one.get_active();
    attacker.hp = 2000;
    attacker.maxhp = 2000;
    state.side_two.accuracy_boost = -1;
    let holder = state.side_two.get_active();
    holder.hp = 1;
    holder.replace_move(PokemonMoveIndex::M0, Choices::EXPLOSION);

    for branch in run_turn(&mut state) {
        state.apply_instructions(&branch.instruction_list);
        if state.side_two.get_active().hp == 0 {
            assert_eq!(state.weather.weather_type, Weather::SUN, "{:?}", branch);
        }
        state.reverse_instructions(&branch.instruction_list);
    }
}

#[test]
fn neutralizing_gas_entering_ends_slow_start_and_strong_weather() {
    let mut slow_start = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::SLOWSTART);
    slow_start
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SLOWSTART);
    slow_start.side_two.volatile_status_durations.slowstart = 3;

    let mut primordial = singles_state(Choices::SPLASH, Abilities::NONE, Abilities::DESOLATELAND);
    primordial.weather.weather_type = Weather::HARSHSUN;
    primordial.weather.turns_remaining = -1;

    for state in [&mut slow_start, &mut primordial] {
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        let branches = switch_side_one(state);
        assert_eq!(branches.len(), 1);
        state.apply_instructions(&branches[0].instruction_list);
    }

    assert!(!slow_start
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART));
    assert_eq!(slow_start.side_two.volatile_status_durations.slowstart, 0);
    assert_eq!(primordial.weather.weather_type, Weather::NONE);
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
