#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MoveCategory, MOVES};
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::choice_effects::{
    beat_up_hit_powers, cure_team_doubles, expanding_force_is_spread, modify_choice,
};
use poke_engine::engine::doubles::ally::generate_instructions_against_ally;
use poke_engine::engine::doubles::targets::{move_target_category, MoveTargetCategory};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Terrain,
};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeStatusInstruction,
    ChangeVolatileStatusDurationInstruction, DamageInstruction, DecrementPPInstruction,
    Instruction, RemoveVolatileStatusInstruction, StateInstructions, SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, BattlePosition, LastUsedMove, PokemonBoostableStat,
    PokemonIndex, PokemonMoveIndex, PokemonNature, PokemonSideCondition, PokemonStatus,
    PokemonType, SideReference, State,
};

use PokemonIndex::{P0, P1, P2, P3};
use PokemonMoveIndex::{M0, M1};
use SideReference::{SideOne as A, SideTwo as B};

const PASS: SlotChoice = SlotChoice::NONE;
const SPREAD: SlotChoice = action(SlotTarget::None);

const fn action(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(M0),
        target,
    }
}

fn battle() -> State {
    let mut state = State::default();
    for (side, speeds) in [
        (&mut state.side_one, [160, 140]),
        (&mut state.side_two, [120, 100]),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            side.pokemon[index].hp = 0;
        }
        for (index, speed) in [(P0, speeds[0]), (P1, speeds[1])] {
            let mon = &mut side.pokemon[index];
            mon.level = 50;
            mon.maxhp = 200;
            mon.hp = 200;
            mon.attack = 100;
            mon.defense = 100;
            mon.special_attack = 100;
            mon.special_defense = 100;
            mon.speed = speed;
            mon.ability = Abilities::NONE;
            mon.item = Items::NONE;
            mon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            mon.base_types = mon.types;
        }
    }
    state
}

fn set_move(state: &mut State, side: SideReference, index: PokemonIndex, attack: Choices) {
    let pokemon = &mut state.get_side(&side).pokemon[index];
    pokemon.replace_move(M0, attack);
    pokemon.moves[&M0].pp = 12;
}

fn set_move_slot(
    state: &mut State,
    side: SideReference,
    index: PokemonIndex,
    slot: PokemonMoveIndex,
    attack: Choices,
) {
    let pokemon = &mut state.get_side(&side).pokemon[index];
    pokemon.replace_move(slot, attack);
    pokemon.moves[&slot].pp = 12;
}

fn simulate(
    state: &mut State,
    a: SideAction,
    b: SideAction,
    damage_rolls: bool,
) -> Vec<StateInstructions> {
    state.validate().unwrap();
    let before = format!("{state:?}");
    let out = generate_instructions_from_side_actions(state, &a, &b, damage_rolls);
    assert_eq!(before, format!("{state:?}"));
    let mass = out.iter().map(|ins| ins.percentage as f64).sum::<f64>();
    assert!((mass - 100.0).abs() < 0.01, "probability mass {}", mass);
    for branch in &out {
        state.apply_instructions(&branch.instruction_list);
        for side in [A, B] {
            let swap_count = branch
                .instruction_list
                .iter()
                .filter(
                    |instruction| matches!(instruction, Instruction::SwapSlots(s) if *s == side),
                )
                .count();
            assert_eq!(swap_count % 2, 0);
        }
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
    out
}

fn apply(state: &State, branch: &StateInstructions) -> State {
    let mut result = state.clone();
    result.apply_instructions(&branch.instruction_list);
    result
}

#[test]
fn destiny_bond_only_faints_an_opposing_attacker() {
    let pp = |side_ref| {
        Instruction::DecrementPP(DecrementPPInstruction {
            side_ref,
            move_index: M0,
            amount: 1,
        })
    };
    let bonded = |side_ref| {
        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref,
            volatile_status: PokemonVolatileStatus::DESTINYBOND,
        })
    };
    let damage = |side_ref, damage_amount| {
        Instruction::Damage(DamageInstruction {
            side_ref,
            damage_amount,
        })
    };
    let bond = action(SlotTarget::None);
    let ally_slot_1 = action(SlotTarget::Own(1));
    let foe_slot_1 = action(SlotTarget::Foe(1));
    let ally_slot_0 = action(SlotTarget::Own(0));
    for (attack, (side, index), (holder, held), (a, b), expected, attacker_hp) in [
        (
            Choices::EARTHQUAKE,
            (A, P0),
            (A, P1),
            ([SPREAD, bond], [PASS, PASS]),
            vec![
                pp(A),
                bonded(A),
                pp(A),
                damage(A, 1),
                damage(B, 1),
                damage(B, 1),
            ],
            200,
        ),
        (
            Choices::DRAGONCLAW,
            (A, P0),
            (A, P1),
            ([ally_slot_1, bond], [PASS, PASS]),
            vec![pp(A), bonded(A), pp(A), damage(A, 1)],
            200,
        ),
        (
            Choices::DRAGONCLAW,
            (A, P0),
            (B, P1),
            ([foe_slot_1, PASS], [PASS, bond]),
            vec![pp(B), bonded(B), pp(A), damage(B, 1), damage(A, 200)],
            0,
        ),
        (
            Choices::DRAGONCLAW,
            (B, P1),
            (B, P0),
            ([PASS, PASS], [bond, ally_slot_0]),
            vec![pp(B), bonded(B), pp(B), damage(B, 1)],
            200,
        ),
    ] {
        let mut state = battle();
        set_move(&mut state, side, index, attack);
        set_move(&mut state, holder, held, Choices::DESTINYBOND);
        let holding = &mut state.get_side(&holder).pokemon[held];
        holding.hp = 1;
        holding.speed = 180;
        if attack == Choices::EARTHQUAKE {
            state.side_two.pokemon[P0].hp = 1;
            state.side_two.pokemon[P1].hp = 1;
        }

        let branches = simulate(&mut state, a, b, true);

        assert_eq!(branches.len(), 1, "{attack:?} {side:?} {index:?}");
        let effects: Vec<_> = branches[0]
            .instruction_list
            .iter()
            .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
            .cloned()
            .collect();
        assert_eq!(effects, expected, "{attack:?} {side:?} {index:?}");
        let mut end = apply(&state, &branches[0]);
        assert_eq!(end.get_side(&holder).pokemon[held].hp, 0);
        assert_eq!(end.get_side(&side).pokemon[index].hp, attacker_hp);
        if attack == Choices::EARTHQUAKE {
            assert_eq!(end.battle_is_over(), 1.0);
        }
    }
}

fn hold_destiny_bond(state: &mut State, side: SideReference, slot: usize) {
    let side = state.get_side(&side);
    let volatiles = if slot == 0 {
        &mut side.volatile_statuses
    } else {
        &mut side.slot_b.as_mut().unwrap().volatile_statuses
    };
    volatiles.insert(PokemonVolatileStatus::DESTINYBOND);
}

fn effects_without_swaps_and_faint_marks(branch: &StateInstructions) -> Vec<Instruction> {
    branch
        .instruction_list
        .iter()
        .filter(|instruction| {
            !matches!(
                instruction,
                Instruction::SwapSlots(_) | Instruction::ChangeSideCondition(_)
            )
        })
        .cloned()
        .collect()
}

fn slot_0_move_pp(side_ref: SideReference) -> Instruction {
    Instruction::DecrementPP(DecrementPPInstruction {
        side_ref,
        move_index: M0,
        amount: 1,
    })
}

fn damaged(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

#[test]
fn destiny_bond_faints_the_attacker_after_a_spread_move_damages_every_foe() {
    for (attacker, holder) in [(P0, 0), (P1, 1)] {
        let mut base = battle();
        set_move(&mut base, A, attacker, Choices::EARTHQUAKE);
        let partner = if attacker == P0 { P1 } else { P0 };
        base.side_one.pokemon[partner].hp = 0;
        base.side_two.pokemon[[P0, P1][holder]].hp = 1;
        hold_destiny_bond(&mut base, B, holder);
        let mut actions = [PASS, PASS];
        actions[usize::from(attacker == P1)] = SPREAD;

        let mut double_ko = base.clone();
        double_ko.side_two.pokemon[[P1, P0][holder]].hp = 1;
        let out = simulate(&mut double_ko, actions, [PASS, PASS], false);

        assert_eq!(out.len(), 1);
        assert_eq!(
            effects_without_swaps_and_faint_marks(&out[0]),
            [
                slot_0_move_pp(A),
                damaged(B, 1),
                damaged(B, 1),
                damaged(A, 200)
            ]
        );
        let end = apply(&double_ko, &out[0]);
        assert!(end.battle_has_ended());
        assert_eq!(
            end.battle_is_over(),
            if cfg!(feature = "gen4") { -1.0 } else { 1.0 }
        );

        let mut survivor = base;
        survivor.side_two.pokemon[[P1, P0][holder]].ability = Abilities::STAMINA;
        let out = simulate(&mut survivor, actions, [PASS, PASS], false);

        let taken = damage_to(&out[0], B);
        let stamina = Instruction::Boost(BoostInstruction {
            side_ref: B,
            stat: PokemonBoostableStat::Defense,
            amount: 1,
        });
        assert_eq!(out.len(), 1);
        assert_eq!(
            effects_without_swaps_and_faint_marks(&out[0]),
            [
                slot_0_move_pp(A),
                damaged(B, taken[0]),
                damaged(B, taken[1]),
                stamina,
                damaged(A, 200)
            ]
        );
    }
}

#[test]
fn destiny_bond_faints_the_attacker_whichever_beat_up_hit_knocks_out() {
    let mut base = battle();
    set_move(&mut base, A, P0, Choices::BEATUP);
    base.side_one.pokemon[P0].item = Items::LIFEORB;
    hold_destiny_bond(&mut base, B, 1);
    let attack = [action(SlotTarget::Foe(1)), PASS];
    let hits = damage_to(&simulate(&mut base, attack, [PASS, PASS], false)[0], B);
    assert_eq!(hits.len(), 2);

    for (hp, taken) in [(1, vec![1]), (hits[0] + 1, vec![hits[0], 1])] {
        let mut state = base.clone();
        state.side_two.pokemon[P1].hp = hp;

        let out = simulate(&mut state, attack, [PASS, PASS], false);

        let mut expected = vec![slot_0_move_pp(A)];
        expected.extend(taken.into_iter().map(|amount| damaged(B, amount)));
        expected.push(damaged(A, 200));
        assert_eq!(out.len(), 1);
        assert_eq!(effects_without_swaps_and_faint_marks(&out[0]), expected);
    }

    let mut ally = base;
    ally.side_one.pokemon[P1].hp = 1;
    hold_destiny_bond(&mut ally, A, 1);
    let out = simulate(
        &mut ally,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(
        effects_without_swaps_and_faint_marks(&out[0]),
        [slot_0_move_pp(A), damaged(A, 1), damaged(A, 20)]
    );
}

#[test]
fn destiny_bond_stops_the_attackers_knockout_boost_and_item_theft() {
    let single = action(SlotTarget::Foe(0));
    for (attack, ability, chosen, second_foe_hp) in [
        (Choices::EARTHQUAKE, Abilities::MOXIE, SPREAD, 1),
        (Choices::DOUBLEKICK, Abilities::MOXIE, single, 200),
        (Choices::TACKLE, Abilities::MAGICIAN, single, 200),
    ] {
        let mut state = battle();
        set_move(&mut state, A, P0, attack);
        state.side_one.pokemon[P0].ability = ability;
        state.side_one.pokemon[P1].hp = 0;
        state.side_two.pokemon[P0].hp = 1;
        state.side_two.pokemon[P0].item = Items::LEFTOVERS;
        state.side_two.pokemon[P1].hp = second_foe_hp;
        hold_destiny_bond(&mut state, B, 0);

        let out = simulate(&mut state, [chosen, PASS], [PASS, PASS], false);

        let mut expected = vec![slot_0_move_pp(A), damaged(B, 1)];
        if second_foe_hp == 1 {
            expected.push(damaged(B, 1));
        }
        expected.push(damaged(A, 200));
        assert_eq!(out.len(), 1);
        assert_eq!(effects_without_swaps_and_faint_marks(&out[0]), expected);
    }
}

#[test]
fn helping_hand_boosts_ally_damage_passes_substitute_and_fails_without_pending_ally() {
    let mut base = battle();
    set_move(&mut base, A, P0, Choices::HELPINGHAND);
    set_move(&mut base, A, P1, Choices::TACKLE);
    base.side_one.slot_b.as_mut().unwrap().substitute_health = 50;
    base.side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);

    let without_hh = simulate(
        &mut base.clone(),
        [PASS, action(SlotTarget::Foe(0))],
        [PASS, PASS],
        false,
    );
    let dmg_normal = 200 - apply(&base, &without_hh[0]).side_two.pokemon[P0].hp;

    let with_hh = simulate(
        &mut base,
        [action(SlotTarget::Own(1)), action(SlotTarget::Foe(0))],
        [PASS, PASS],
        false,
    );
    let after = apply(&base, &with_hh[0]);
    let dmg_boosted = 200 - after.side_two.pokemon[P0].hp;
    let marks = |ins: &StateInstructions| {
        ins.instruction_list
            .iter()
            .filter(|i| {
                matches!(i, Instruction::ApplyVolatileStatus(v)
                    if v.volatile_status == PokemonVolatileStatus::HELPINGHAND)
            })
            .count()
    };
    assert_eq!(
        marks(&with_hh[0]),
        1,
        "Helping Hand must bypass ally Substitute and mark partner"
    );
    assert!(!after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HELPINGHAND));
    assert!(
        dmg_boosted > dmg_normal,
        "{} vs {}",
        dmg_boosted,
        dmg_normal
    );

    let mut rev = battle();
    set_move(&mut rev, A, P0, Choices::TACKLE);
    set_move(&mut rev, A, P1, Choices::HELPINGHAND);
    let rev_out = simulate(
        &mut rev,
        [action(SlotTarget::Foe(0)), action(SlotTarget::Own(0))],
        [PASS, PASS],
        false,
    );
    let rev_after = apply(&rev, &rev_out[0]);
    assert_eq!(marks(&rev_out[0]), 1);
    assert_eq!(200 - rev_after.side_two.pokemon[P0].hp, dmg_boosted);

    let mut already_acted = battle();
    already_acted.side_one.pokemon[P0].speed = 100;
    already_acted.side_one.pokemon[P1].speed = 200;
    set_move(&mut already_acted, A, P0, Choices::HELPINGHAND);
    set_move(&mut already_acted, A, P1, Choices::HELPINGHAND);
    let aa_out = simulate(
        &mut already_acted,
        [action(SlotTarget::Own(1)), action(SlotTarget::Own(0))],
        [PASS, PASS],
        false,
    );
    let aa_after = apply(&already_acted, &aa_out[0]);
    assert_eq!(marks(&aa_out[0]), 1);
    assert!(!aa_after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HELPINGHAND));

    let mut no_ally = battle();
    no_ally.side_one.pokemon[P1].hp = 0;
    set_move(&mut no_ally, A, P0, Choices::HELPINGHAND);
    let na_out = simulate(
        &mut no_ally,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let na_after = apply(&no_ally, &na_out[0]);
    assert!(!na_after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HELPINGHAND));
}

#[test]
fn coaching_aromatic_mist_and_decorate_target_rules_and_slot_orders() {
    for (actor_slot, ally_slot) in [(0usize, 1usize), (1, 0)] {
        let mut state = battle();
        let actor_idx = if actor_slot == 0 { P0 } else { P1 };
        set_move(&mut state, A, actor_idx, Choices::COACHING);
        if ally_slot == 1 {
            let sb = state.side_one.slot_b.as_mut().unwrap();
            sb.substitute_health = 50;
            sb.volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            sb.volatile_statuses.insert(PokemonVolatileStatus::PROTECT);
        } else {
            state.side_one.substitute_health = 50;
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::PROTECT);
        }
        let side_action = if actor_slot == 0 {
            [action(SlotTarget::Own(1)), PASS]
        } else {
            [PASS, action(SlotTarget::Own(0))]
        };
        let out = simulate(&mut state, side_action, [PASS, PASS], false);
        let after = apply(&state, &out[0]);
        if ally_slot == 1 {
            assert_eq!(after.side_one.attack_boost, 0);
            assert_eq!(after.side_one.defense_boost, 0);
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 1);
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 1);
        } else {
            assert_eq!(after.side_one.attack_boost, 1);
            assert_eq!(after.side_one.defense_boost, 1);
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 0);
        }
    }

    let mut am = battle();
    set_move(&mut am, A, P1, Choices::AROMATICMIST);
    am.side_one.substitute_health = 50;
    am.side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let out = simulate(
        &mut am,
        [PASS, action(SlotTarget::Own(0))],
        [PASS, PASS],
        false,
    );
    let after = apply(&am, &out[0]);
    assert_eq!(after.side_one.special_defense_boost, 1);
    assert_eq!(
        after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .special_defense_boost,
        0
    );

    let mut dec = battle();
    set_move(&mut dec, A, P0, Choices::DECORATE);
    dec.side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTECT);
    let out = simulate(
        &mut dec,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&dec, &out[0]);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 2);
    assert_eq!(
        after.side_one.slot_b.as_ref().unwrap().special_attack_boost,
        2
    );

    let mut dec_sub = battle();
    set_move(&mut dec_sub, A, P0, Choices::DECORATE);
    dec_sub.side_two.substitute_health = 50;
    dec_sub
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let out_sub = simulate(
        &mut dec_sub,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after_sub = apply(&dec_sub, &out_sub[0]);
    assert_eq!(after_sub.side_two.attack_boost, 0);
    assert_eq!(after_sub.side_two.special_attack_boost, 0);

    dec_sub.side_one.pokemon[P0].ability = Abilities::INFILTRATOR;
    let out_inf = simulate(
        &mut dec_sub,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after_inf = apply(&dec_sub, &out_inf[0]);
    assert_eq!(after_inf.side_two.attack_boost, 2);
    assert_eq!(after_inf.side_two.special_attack_boost, 2);
}

#[test]
fn pollen_puff_heals_ally_damages_foe_and_respects_protect_bulletproof_and_heal_block() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::POLLENPUFF);
    state.side_one.pokemon[P1].maxhp = 101;
    state.side_one.pokemon[P1].hp = 40;
    state.side_one.slot_b.as_mut().unwrap().substitute_health = 25;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);

    let heal_out = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let healed = apply(&state, &heal_out[0]);
    if cfg!(feature = "gen7") {
        assert_eq!(healed.side_one.pokemon[P1].hp, 40);
    } else {
        assert_eq!(healed.side_one.pokemon[P1].hp, 90);
    }

    let dmg_out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(apply(&state, &dmg_out[0]).side_two.pokemon[P0].hp < 200);

    let mut prot = battle();
    set_move(&mut prot, A, P0, Choices::POLLENPUFF);
    set_move(&mut prot, A, P1, Choices::PROTECT);
    prot.side_one.pokemon[P1].maxhp = 101;
    prot.side_one.pokemon[P1].hp = 40;
    let prot_out = simulate(
        &mut prot,
        [action(SlotTarget::Own(1)), SPREAD],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&prot, &prot_out[0]).side_one.pokemon[P1].hp, 40);

    let mut bp = battle();
    set_move(&mut bp, A, P0, Choices::POLLENPUFF);
    bp.side_one.pokemon[P1].maxhp = 101;
    bp.side_one.pokemon[P1].hp = 40;
    bp.side_one.pokemon[P1].ability = Abilities::BULLETPROOF;
    let bp_out = simulate(
        &mut bp,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&bp, &bp_out[0]).side_one.pokemon[P1].hp, 40);

    let mut hb_actor = battle();
    set_move(&mut hb_actor, A, P0, Choices::POLLENPUFF);
    hb_actor.side_one.pokemon[P1].maxhp = 101;
    hb_actor.side_one.pokemon[P1].hp = 40;
    hb_actor
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::HEALBLOCK);
    let hba_out = simulate(
        &mut hb_actor,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&hb_actor, &hba_out[0]).side_one.pokemon[P1].hp, 40);

    let mut hb_target = battle();
    set_move(&mut hb_target, A, P0, Choices::POLLENPUFF);
    hb_target.side_one.pokemon[P1].maxhp = 101;
    hb_target.side_one.pokemon[P1].hp = 40;
    hb_target
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::HEALBLOCK);
    let hbt_out = simulate(
        &mut hb_target,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&hb_target, &hbt_out[0]).side_one.pokemon[P1].hp, 40);
}

#[test]
fn floral_healing_and_heal_pulse_exact_amounts_terrain_mega_launcher_and_heal_block() {
    let mut hp = battle();
    set_move(&mut hp, A, P0, Choices::HEALPULSE);
    hp.side_one.pokemon[P1].maxhp = 101;
    hp.side_one.pokemon[P1].hp = 10;
    let out = simulate(
        &mut hp,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&hp, &out[0]).side_one.pokemon[P1].hp, 61);

    hp.side_one.pokemon[P0].ability = Abilities::MEGALAUNCHER;
    let ml_out = simulate(
        &mut hp,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let expected_ml = if cfg!(feature = "gen5") { 61 } else { 86 };
    assert_eq!(apply(&hp, &ml_out[0]).side_one.pokemon[P1].hp, expected_ml);

    hp.side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::HEALBLOCK);
    let hb_out = simulate(
        &mut hp,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&hp, &hb_out[0]).side_one.pokemon[P1].hp, 10);

    let mut fh = battle();
    set_move(&mut fh, A, P0, Choices::FLORALHEALING);
    fh.side_one.pokemon[P1].types = (PokemonType::FLYING, PokemonType::TYPELESS);
    fh.side_one.pokemon[P1].maxhp = 120;
    fh.side_one.pokemon[P1].hp = 20;
    let fh_out = simulate(
        &mut fh,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&fh, &fh_out[0]).side_one.pokemon[P1].hp, 80);

    fh.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    fh.terrain.turns_remaining = 5;
    let fh_gt = simulate(
        &mut fh,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&fh, &fh_gt[0]).side_one.pokemon[P1].hp, 100);
}

#[test]
fn life_dew_jungle_healing_and_howl_group_scopes_and_generations() {
    let mut ld = battle();
    set_move(&mut ld, A, P0, Choices::LIFEDEW);
    ld.side_one.pokemon[P0].maxhp = 100;
    ld.side_one.pokemon[P0].hp = 40;
    ld.side_one.pokemon[P1].maxhp = 102;
    ld.side_one.pokemon[P1].hp = 40;
    let out = simulate(&mut ld, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&ld, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].hp, 65);
    assert_eq!(after.side_one.pokemon[P1].hp, 66);

    let mut jh = battle();
    set_move(&mut jh, A, P0, Choices::JUNGLEHEALING);
    jh.side_one.pokemon[P0].maxhp = 103;
    jh.side_one.pokemon[P0].hp = 50;
    jh.side_one.pokemon[P1].maxhp = 200;
    jh.side_one.pokemon[P1].hp = 200;
    jh.side_one.pokemon[P1].status = PokemonStatus::BURN;
    let jh_out = simulate(&mut jh, [SPREAD, PASS], [PASS, PASS], false);
    let jh_after = apply(&jh, &jh_out[0]);
    assert_eq!(jh_after.side_one.pokemon[P0].hp, 76);
    assert_eq!(jh_after.side_one.pokemon[P1].status, PokemonStatus::NONE);

    let mut howl = battle();
    set_move(&mut howl, A, P0, Choices::HOWL);
    let h_out = simulate(&mut howl, [SPREAD, PASS], [PASS, PASS], false);
    let h_after = apply(&howl, &h_out[0]);
    assert_eq!(h_after.side_one.attack_boost, 1);
    let ally_boost = h_after.side_one.slot_b.as_ref().unwrap().attack_boost;
    if cfg!(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7"
    )) {
        assert_eq!(ally_boost, 0);
    } else {
        assert_eq!(ally_boost, 1);
        let mut with_substitute = howl.clone();
        with_substitute
            .side_one
            .volatile_statuses
            .insert(poke_engine::engine::state::PokemonVolatileStatus::SUBSTITUTE);
        with_substitute.side_one.substitute_health = 20;
        with_substitute.side_one.swap_slots();
        with_substitute
            .side_one
            .volatile_statuses
            .insert(poke_engine::engine::state::PokemonVolatileStatus::SUBSTITUTE);
        with_substitute.side_one.substitute_health = 20;
        with_substitute.side_one.swap_slots();
        let branches = simulate(&mut with_substitute, [SPREAD, PASS], [PASS, PASS], false);
        assert!(!branches.is_empty());
        for branch in branches {
            let after = apply(&with_substitute, &branch);
            assert_eq!(after.side_one.attack_boost, 1);
            assert_eq!(
                after.side_one.slot_b.as_ref().unwrap().attack_boost,
                i8::from(cfg!(feature = "champions")),
            );
        }

        let mut from_slot_one = battle();
        set_move(&mut from_slot_one, A, P1, Choices::HOWL);
        from_slot_one
            .side_one
            .volatile_statuses
            .insert(poke_engine::engine::state::PokemonVolatileStatus::SUBSTITUTE);
        from_slot_one.side_one.substitute_health = 20;
        let branches = simulate(&mut from_slot_one, [PASS, SPREAD], [PASS, PASS], false);
        assert!(!branches.is_empty());
        for branch in branches {
            let after = apply(&from_slot_one, &branch);
            assert_eq!(
                after.side_one.attack_boost,
                i8::from(cfg!(feature = "champions")),
            );
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 1);
        }
        howl.side_one.pokemon[P1].ability = Abilities::SOUNDPROOF;
        let sp_out = simulate(&mut howl, [SPREAD, PASS], [PASS, PASS], false);
        let sp_after = apply(&howl, &sp_out[0]);
        assert_eq!(sp_after.side_one.attack_boost, 1);
        assert_eq!(sp_after.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
    }
}

#[test]
fn gear_up_and_magnetic_flux_boost_only_plus_minus_actives_not_bench() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::PLUS;
    state.side_one.pokemon[P1].ability = Abilities::MINUS;
    state.side_one.pokemon[P2].hp = 200;
    state.side_one.pokemon[P2].maxhp = 200;
    state.side_one.pokemon[P2].ability = Abilities::PLUS;
    set_move(&mut state, A, P0, Choices::GEARUP);
    set_move(&mut state, A, P1, Choices::MAGNETICFLUX);

    let out = simulate(&mut state, [SPREAD, SPREAD], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_one.attack_boost, 1);
    assert_eq!(after.side_one.special_attack_boost, 1);
    assert_eq!(after.side_one.defense_boost, 1);
    assert_eq!(after.side_one.special_defense_boost, 1);
    let sb = after.side_one.slot_b.as_ref().unwrap();
    assert_eq!(sb.attack_boost, 1);
    assert_eq!(sb.special_attack_boost, 1);
    assert_eq!(sb.defense_boost, 1);
    assert_eq!(sb.special_defense_boost, 1);

    let mut mixed = battle();
    mixed.side_one.pokemon[P0].ability = Abilities::NONE;
    mixed.side_one.pokemon[P1].ability = Abilities::PLUS;
    set_move(&mut mixed, A, P0, Choices::GEARUP);
    let m_out = simulate(&mut mixed, [SPREAD, PASS], [PASS, PASS], false);
    let m_after = apply(&mixed, &m_out[0]);
    assert_eq!(m_after.side_one.attack_boost, 0);
    assert_eq!(m_after.side_one.slot_b.as_ref().unwrap().attack_boost, 1);
    assert_eq!(
        m_after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .special_attack_boost,
        1
    );

    mixed.side_two.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
    let gas_out = simulate(&mut mixed, [SPREAD, PASS], [PASS, PASS], false);
    let gas_after = apply(&mixed, &gas_out[0]);
    assert_eq!(gas_after.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
}

#[test]
fn aromatherapy_and_heal_bell_team_cure_toxic_reset_and_gen_immunities() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::HEALBELL);
    state.side_one.pokemon[P0].status = PokemonStatus::BURN;
    state.side_one.pokemon[P1].status = PokemonStatus::TOXIC;
    state.side_one.slot_b.as_mut().unwrap().toxic_count = 3;
    state.side_one.pokemon[P2].hp = 150;
    state.side_one.pokemon[P2].maxhp = 200;
    state.side_one.pokemon[P2].status = PokemonStatus::PARALYZE;

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].status, PokemonStatus::NONE);
    assert_eq!(after.side_one.pokemon[P1].status, PokemonStatus::NONE);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().toxic_count, 0);
    assert_eq!(after.side_one.pokemon[P2].status, PokemonStatus::NONE);

    let mut hb = battle();
    hb.side_one.pokemon[P0].ability = Abilities::SOUNDPROOF;
    hb.side_one.pokemon[P0].status = PokemonStatus::BURN;
    hb.side_one.pokemon[P1].ability = Abilities::SOUNDPROOF;
    hb.side_one.pokemon[P1].status = PokemonStatus::PARALYZE;
    let before = format!("{hb:?}");
    let mut ins = StateInstructions::default();
    cure_team_doubles(
        &mut hb,
        BattlePosition { side: A, slot: 0 },
        Choices::HEALBELL,
        &mut ins,
    );
    if cfg!(feature = "gen5") {
        assert_eq!(hb.side_one.pokemon[P0].status, PokemonStatus::NONE);
        assert_eq!(hb.side_one.pokemon[P1].status, PokemonStatus::NONE);
    } else if cfg!(any(feature = "gen4", feature = "gen6", feature = "gen7")) {
        assert_eq!(hb.side_one.pokemon[P0].status, PokemonStatus::BURN);
        assert_eq!(hb.side_one.pokemon[P1].status, PokemonStatus::PARALYZE);
    } else {
        assert_eq!(hb.side_one.pokemon[P0].status, PokemonStatus::NONE);
        assert_eq!(hb.side_one.pokemon[P1].status, PokemonStatus::PARALYZE);
    }
    hb.reverse_instructions(&ins.instruction_list);
    assert_eq!(before, format!("{hb:?}"));

    let mut aroma = battle();
    aroma.side_one.pokemon[P1].ability = Abilities::SAPSIPPER;
    aroma.side_one.pokemon[P1].status = PokemonStatus::BURN;
    let before_a = format!("{aroma:?}");
    let mut ins_a = StateInstructions::default();
    cure_team_doubles(
        &mut aroma,
        BattlePosition { side: A, slot: 0 },
        Choices::AROMATHERAPY,
        &mut ins_a,
    );
    if cfg!(any(feature = "gen4", feature = "gen5")) {
        assert_eq!(aroma.side_one.pokemon[P1].status, PokemonStatus::NONE);
    } else {
        assert_eq!(aroma.side_one.pokemon[P1].status, PokemonStatus::BURN);
    }
    aroma.reverse_instructions(&ins_a.instruction_list);
    assert_eq!(before_a, format!("{aroma:?}"));
}

#[test]
fn beat_up_hits_per_healthy_teammate_including_ally_and_triggers_justified() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::BEATUP);
    state.side_one.pokemon[P0].status = PokemonStatus::PARALYZE;
    state.side_one.pokemon[P1].ability = Abilities::JUSTIFIED;
    state.side_one.pokemon[P2].hp = 200;
    state.side_one.pokemon[P2].maxhp = 200;
    state.side_one.pokemon[P2].attack = 120;
    state.side_one.pokemon[P2].level = 50;
    state.side_one.pokemon[P3].hp = 200;
    state.side_one.pokemon[P3].maxhp = 200;
    state.side_one.pokemon[P3].status = PokemonStatus::BURN;

    let out = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let hit_branch = out
        .iter()
        .find(|b| {
            b.instruction_list
                .iter()
                .any(|i| matches!(i, Instruction::Damage(_)))
        })
        .expect("non-paralyzed Beat Up branch");
    let after = apply(&state, hit_branch);
    let dmg_events = hit_branch
        .instruction_list
        .iter()
        .filter(|i| matches!(i, Instruction::Damage(_)))
        .count();
    if cfg!(feature = "gen4") {
        assert_eq!(dmg_events, 2);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
    } else {
        assert_eq!(dmg_events, 3);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 3);
    }
}

#[test]
fn beat_up_species_stats_do_not_depend_on_iv_nature_or_investment() {
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::INCINEROAR;
    state.side_one.pokemon[P0].attack = 90;
    state.side_one.pokemon[P0].nature = PokemonNature::TIMID;
    state.side_one.pokemon[P0].evs.1 = 0;
    state.side_one.pokemon[P1].id = PokemonName::BEEDRILL;
    state.side_one.pokemon[P1].attack = 1;
    let powers = beat_up_hit_powers(&state.side_one);
    assert_eq!(
        powers,
        if cfg!(feature = "gen4") {
            vec![10.0, 10.0]
        } else if cfg!(feature = "gen5") {
            vec![16.0, 13.0]
        } else {
            vec![16.0, 14.0]
        }
    );
    state.side_one.pokemon[P0].id = PokemonName::GARCHOMP;
    assert_eq!(
        beat_up_hit_powers(&state.side_one)[0],
        if cfg!(feature = "gen4") { 10.0 } else { 18.0 }
    );
    state.side_one.pokemon[P0].id = PokemonName::PALAFINHERO;
    assert_eq!(
        beat_up_hit_powers(&state.side_one)[0],
        if cfg!(feature = "gen4") { 10.0 } else { 12.0 }
    );
    state.side_one.pokemon[P0].id = PokemonName::ROCKRUFFDUSK;
    assert_eq!(
        beat_up_hit_powers(&state.side_one)[0],
        if cfg!(feature = "gen4") { 10.0 } else { 11.0 }
    );
    state.side_one.pokemon[P0].id = PokemonName::GARCHOMP;
    state.side_one.pokemon[P0].base_ability = Abilities::IMPOSTER;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRANSFORMED);
    assert_eq!(
        beat_up_hit_powers(&state.side_one)[0],
        if cfg!(feature = "gen4") { 10.0 } else { 9.0 }
    );
}

fn transform_ditto(state: &mut State, side: SideReference, slot: usize, copied: PokemonName) {
    let side = state.get_side(&side);
    let index = side.active_index_of(slot).unwrap();
    side.pokemon[index].id = copied;
    side.pokemon[index].base_ability = Abilities::IMPOSTER;
    let volatiles = if slot == 0 {
        &mut side.volatile_statuses
    } else {
        &mut side.slot_b.as_mut().unwrap().volatile_statuses
    };
    volatiles.insert(PokemonVolatileStatus::TRANSFORMED);
}

fn beat_up_damage(
    state: &mut State,
    user: BattlePosition,
    target: SlotTarget,
    damaged: SideReference,
) -> Vec<i16> {
    let mut actions = [PASS, PASS];
    actions[user.slot] = action(target);
    let index = state
        .get_side(&user.side)
        .active_index_of(user.slot)
        .unwrap();
    set_move(state, user.side, index, Choices::BEATUP);
    let out = match user.side {
        A => simulate(state, actions, [PASS, PASS], false),
        B => simulate(state, [PASS, PASS], actions, false),
    };
    damage_to(&out[0], damaged)
}

fn damage_to(branch: &StateInstructions, damaged: SideReference) -> Vec<i16> {
    branch
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Damage(d) if d.side_ref == damaged => Some(d.damage_amount),
            _ => None,
        })
        .collect()
}

#[test]
fn beat_up_transformed_ditto_uses_its_own_species_in_either_slot() {
    for side in [A, B] {
        for transformed in [vec![0], vec![1], vec![0, 1]] {
            let mut state = battle();
            state.get_side(&side).pokemon[P0].id = PokemonName::INCINEROAR;
            state.get_side(&side).pokemon[P1].id = PokemonName::SNORLAX;
            let mut reference = state.clone();
            for &slot in &transformed {
                transform_ditto(&mut state, side, slot, PokemonName::GARCHOMP);
                let index = [P0, P1][slot];
                reference.get_side(&side).pokemon[index].id = PokemonName::DITTO;
            }
            let expected = if cfg!(feature = "gen4") {
                vec![10.0, 10.0]
            } else {
                [0, 1]
                    .map(|slot| {
                        if transformed.contains(&slot) {
                            9.0
                        } else {
                            16.0
                        }
                    })
                    .to_vec()
            };
            assert_eq!(beat_up_hit_powers(state.get_side(&side)), expected);
            let mut swapped = state.get_side(&side).clone();
            swapped.swap_slots();
            assert_eq!(beat_up_hit_powers(&swapped), expected);
            for slot in [0, 1] {
                let user = BattlePosition { side, slot };
                let foe = side.get_other_side();
                let damage = beat_up_damage(&mut state, user, SlotTarget::Foe(0), foe);
                assert_eq!(damage.len(), 2);
                assert_eq!(
                    damage,
                    beat_up_damage(&mut reference, user, SlotTarget::Foe(0), foe)
                );
            }
        }
    }
}

const fn switch_to(index: PokemonIndex) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Switch(index),
        target: SlotTarget::None,
    }
}

fn add_bench_ditto(state: &mut State, side: SideReference) {
    let ditto = &mut state.get_side(&side).pokemon[P2];
    ditto.id = PokemonName::DITTO;
    ditto.level = 50;
    ditto.hp = 200;
    ditto.maxhp = 200;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
}

#[test]
fn beat_up_benched_ditto_uses_its_own_species_after_transforming() {
    for side in [A, B] {
        for user in [0, 1] {
            let foe = side.get_other_side();
            let mut state = battle();
            state.get_side(&side).pokemon[P0].id = PokemonName::INCINEROAR;
            state.get_side(&side).pokemon[P1].id = PokemonName::SNORLAX;
            state.get_side(&foe).pokemon[P0].id = PokemonName::GARCHOMP;
            state.get_side(&foe).pokemon[P1].id = PokemonName::GARCHOMP;
            add_bench_ditto(&mut state, side);
            set_move(&mut state, side, [P0, P1][user], Choices::BEATUP);
            let play = |state: &mut State, entering: PokemonIndex| {
                let mut actions = [switch_to(entering); 2];
                actions[user] = action(SlotTarget::Foe(0));
                let out = match side {
                    A => simulate(state, actions, [PASS, PASS], false),
                    B => simulate(state, [PASS, PASS], actions, false),
                };
                out[0].clone()
            };
            let entry = play(&mut state, P2);
            let mut state = apply(&state, &entry);
            assert_eq!(state.get_side(&side).pokemon[P2].id, PokemonName::GARCHOMP);
            let mut reference = state.clone();
            reference.get_side(&side).pokemon[P2].id = PokemonName::DITTO;
            let exit = play(&mut state, [P1, P0][user]);
            let expected = play(&mut reference, [P1, P0][user]);
            let damage = damage_to(&exit, foe);
            assert_eq!(damage.len(), 3);
            assert_eq!(damage, damage_to(&expected, foe));
            assert_eq!(
                beat_up_hit_powers(apply(&state, &exit).get_side(&side)),
                if cfg!(feature = "gen4") {
                    vec![10.0, 10.0, 10.0]
                } else {
                    vec![16.0, 16.0, 9.0]
                }
            );
        }
    }
}

#[cfg(feature = "gen4")]
#[test]
fn beat_up_gen4_target_defense_uses_ditto_when_it_returns_without_transforming() {
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::STEELIX;
    state.side_one.pokemon[P1].hp = 0;
    set_move(&mut state, A, P0, Choices::BEATUP);
    add_bench_ditto(&mut state, B);
    for actions in [[PASS, switch_to(P2)], [PASS, switch_to(P1)]] {
        let out = simulate(&mut state, [PASS, PASS], actions, false);
        state = apply(&state, &out[0]);
    }
    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [switch_to(P2), PASS],
        false,
    );
    assert!(!apply(&state, &out[0])
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORMED));
    assert_eq!(damage_to(&out[0], B), vec![8]);
}

#[test]
fn beat_up_uses_the_original_species_after_a_manual_transform() {
    for side in [A, B] {
        for slot in [0, 1] {
            let foe = side.get_other_side();
            let index = [P0, P1][slot];
            let mut state = battle();
            for own in [P0, P1] {
                state.get_side(&side).pokemon[own].id = PokemonName::MEW;
            }
            state.get_side(&foe).pokemon[P0].id = PokemonName::STEELIX;
            set_move(&mut state, side, index, Choices::TRANSFORM);
            let mut actions = [PASS, PASS];
            actions[slot] = action(SlotTarget::Foe(0));
            let out = match side {
                A => simulate(&mut state, actions, [PASS, PASS], false),
                B => simulate(&mut state, [PASS, PASS], actions, false),
            };
            let mut state = apply(&state, &out[0]);
            let mew = &state.get_side(&side).pokemon[index];
            assert_eq!(mew.id, PokemonName::STEELIX);
            let mut reference = state.clone();
            reference.get_side(&side).pokemon[index].id = PokemonName::MEW;
            let expected = if cfg!(feature = "gen4") { 10.0 } else { 15.0 };
            assert_eq!(
                beat_up_hit_powers(state.get_side(&side)),
                [expected, expected]
            );
            let mut benched = state.get_side(&side).clone();
            benched.pokemon[P2] = benched.pokemon[index].clone();
            assert_eq!(beat_up_hit_powers(&benched), [expected; 3]);
            let user = BattlePosition { side, slot };
            let target = SlotTarget::Foe(0);
            assert_eq!(
                beat_up_damage(&mut state, user, target, foe),
                beat_up_damage(&mut reference, user, target, foe)
            );
            let user = BattlePosition { side: foe, slot: 0 };
            let target = SlotTarget::Foe(slot);
            assert_eq!(
                beat_up_damage(&mut state, user, target, side),
                beat_up_damage(&mut reference, user, target, side)
            );
        }
    }
}

#[test]
fn beat_up_mega_zygarde_uses_its_original_base_attack() {
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::ZYGARDEMEGA;
    assert_eq!(
        beat_up_hit_powers(&state.side_one)[0],
        if cfg!(feature = "gen4") { 10.0 } else { 15.0 }
    );
}

#[test]
fn beat_up_primal_forms_use_their_original_base_attack() {
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::KYOGREPRIMAL;
    state.side_one.pokemon[P1].id = PokemonName::GROUDONPRIMAL;
    assert_eq!(
        beat_up_hit_powers(&state.side_one),
        if cfg!(feature = "gen4") {
            vec![10.0, 10.0]
        } else {
            vec![15.0, 20.0]
        }
    );
}

#[cfg(feature = "gen4")]
#[test]
fn beat_up_gen4_target_defense_uses_the_original_species_of_a_foe() {
    let user = BattlePosition { side: A, slot: 0 };
    for slot in [0, 1] {
        let mut transformed = battle();
        transform_ditto(&mut transformed, B, slot, PokemonName::STEELIX);
        let mut ditto = battle();
        ditto.side_two.pokemon[[P0, P1][slot]].id = PokemonName::DITTO;
        let target = SlotTarget::Foe(slot);
        assert_eq!(
            beat_up_damage(&mut transformed, user, target, B),
            beat_up_damage(&mut ditto, user, target, B)
        );
    }
}

#[cfg(feature = "gen4")]
#[test]
fn beat_up_gen4_uses_the_defense_stat_of_an_ally() {
    let user = BattlePosition { side: A, slot: 0 };
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::BEEDRILL;
    state.side_one.pokemon[P1].id = PokemonName::SNORLAX;
    state.side_one.pokemon[P1].defense = 10;
    assert_eq!(
        beat_up_damage(&mut state, user, SlotTarget::Own(1), A),
        vec![33, 46]
    );
}

#[cfg(feature = "gen4")]
#[test]
fn beat_up_gen4_uses_species_attack_and_defense_for_all_rolls() {
    use poke_engine::engine::damage_calc::calculate_damage_16_rolls;
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::BEEDRILL;
    state.side_two.pokemon[P0].id = PokemonName::PIKACHU;
    let mut choice = MOVES[&Choices::BEATUP].clone();
    choice.move_type = PokemonType::TYPELESS;
    choice.base_power = 10.0;
    choice.beat_up_base_attack = Some(80);
    let rolls = calculate_damage_16_rolls(&state, &A, &choice).unwrap();
    assert_eq!(
        (rolls.0[0], rolls.0[15], rolls.1[0], rolls.1[15]),
        (11, 13, 22, 26)
    );
    state.side_one.pokemon[P0].attack = 999;
    state.side_two.pokemon[P0].defense = 999;
    state.side_one.attack_boost = 6;
    state.side_two.defense_boost = 6;
    assert_eq!(
        calculate_damage_16_rolls(&state, &A, &choice).unwrap(),
        rolls
    );
    state.side_one.pokemon[P1].hp = 0;
    set_move(&mut state, A, P0, Choices::BEATUP);
    let branches = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let damage: Vec<_> = branches[0]
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Damage(d) if d.side_ref == B => Some(d.damage_amount),
            _ => None,
        })
        .collect();
    assert_eq!(damage, vec![12]);
}

#[cfg(feature = "gen4")]
#[test]
fn beat_up_gen4_typeless_bypasses_wonder_guard() {
    let mut state = battle();
    state.side_one.pokemon[P0].id = PokemonName::BEEDRILL;
    state.side_two.pokemon[P0].id = PokemonName::SHEDINJA;
    state.side_two.pokemon[P0].ability = Abilities::WONDERGUARD;
    set_move(&mut state, A, P0, Choices::BEATUP);
    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(out.iter().any(|b| b
        .instruction_list
        .iter()
        .any(|i| matches!(i, Instruction::Damage(d) if d.side_ref == B))));
}

#[test]
fn focus_sash_protects_shedinja_in_the_second_foe_or_ally_slot_once() {
    for (side, target) in [(B, SlotTarget::Foe(1)), (A, SlotTarget::Own(1))] {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::KNOCKOFF);
        let shedinja = &mut state.get_side(&side).pokemon[P1];
        shedinja.id = PokemonName::SHEDINJA;
        shedinja.ability = Abilities::WONDERGUARD;
        shedinja.types = (PokemonType::BUG, PokemonType::GHOST);
        shedinja.hp = 1;
        shedinja.maxhp = 1;
        shedinja.item = Items::FOCUSSASH;

        let used_sash = Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: side,
            current_item: Items::FOCUSSASH,
            new_item: Items::NONE,
        });
        let damage = |damage_amount| {
            Instruction::Damage(DamageInstruction {
                side_ref: side,
                damage_amount,
            })
        };
        let hit_effects = |branch: &StateInstructions| {
            branch
                .instruction_list
                .iter()
                .filter(|i| matches!(i, Instruction::Damage(_) | Instruction::ChangeItem(_)))
                .cloned()
                .collect::<Vec<_>>()
        };
        let out = simulate(&mut state, [action(target), PASS], [PASS, PASS], false);
        assert_eq!(out.len(), 1);
        let expected = if cfg!(feature = "gen4") {
            [damage(0), used_sash]
        } else {
            [used_sash, damage(0)]
        };
        assert_eq!(hit_effects(&out[0]), expected);
        let mut after = apply(&state, &out[0]);
        let shedinja = &after.get_side_immutable(&side).pokemon[P1];
        assert_eq!(shedinja.hp, 1);
        assert_eq!(shedinja.item, Items::NONE);

        let out = simulate(&mut after, [action(target), PASS], [PASS, PASS], false);
        assert_eq!(out.len(), 1);
        assert_eq!(hit_effects(&out[0]), [damage(1)]);
        assert_eq!(
            apply(&after, &out[0]).get_side_immutable(&side).pokemon[P1].hp,
            0
        );
    }
}

#[cfg(any(feature = "gen9", feature = "terastallization", feature = "champions"))]
#[test]
fn ability_shield_keeps_sturdy_against_mold_breaker() {
    for (item, damage) in [(Items::NONE, 100), (Items::ABILITYSHIELD, 99)] {
        let mut state = battle();
        set_move(&mut state, A, P0, Choices::SEISMICTOSS);
        state.side_one.pokemon[P0].ability = Abilities::MOLDBREAKER;
        state.side_one.pokemon[P0].level = 100;
        let target = &mut state.side_two.pokemon[P0];
        target.ability = Abilities::STURDY;
        target.item = item;
        target.hp = 100;
        target.maxhp = 100;
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(apply(&state, &out[0]).side_two.pokemon[P0].hp, 100 - damage);
    }
}

#[test]
fn beat_up_hit_power_from_base_attack_and_focus_sash_and_sturdy_per_hit() {
    let mut state = battle();
    let incineroar = &mut state.side_one.pokemon[P0];
    incineroar.nature = PokemonNature::ADAMANT;
    incineroar.evs.1 = if cfg!(feature = "champions") { 32 } else { 252 };
    incineroar.attack = 183;
    state.side_one.pokemon[P1].evs.1 = 0;
    state.side_one.pokemon[P1].attack = 120;
    let powers = beat_up_hit_powers(&state.side_one);
    if cfg!(feature = "gen4") {
        assert_eq!(powers, vec![10.0, 10.0]);
    } else {
        assert_eq!(powers, vec![16.0, 15.0]);
    }

    let mut sash = battle();
    set_move(&mut sash, A, P0, Choices::BEATUP);
    sash.side_one.pokemon[P2].hp = 200;
    sash.side_one.pokemon[P2].maxhp = 200;
    sash.side_two.pokemon[P0].hp = 3;
    sash.side_two.pokemon[P0].maxhp = 3;
    sash.side_two.pokemon[P0].item = Items::FOCUSSASH;
    let foe_damage = |branch: &StateInstructions| {
        branch
            .instruction_list
            .iter()
            .filter(|i| matches!(i, Instruction::Damage(d) if d.side_ref == B))
            .count()
    };
    let out = simulate(
        &mut sash,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&sash, &out[0]);
    assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
    assert_eq!(
        after.side_two.pokemon[P0].hp,
        i16::from(cfg!(feature = "gen4"))
    );
    assert_eq!(foe_damage(&out[0]), 2);

    let mut sturdy = sash.clone();
    sturdy.side_two.pokemon[P0].item = Items::NONE;
    sturdy.side_two.pokemon[P0].ability = Abilities::STURDY;
    let out = simulate(
        &mut sturdy,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&sturdy, &out[0]).side_two.pokemon[P0].hp, 0);
    assert_eq!(
        foe_damage(&out[0]),
        if cfg!(feature = "gen4") { 1 } else { 2 }
    );
    sturdy.side_one.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
    let out = simulate(
        &mut sturdy,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&sturdy, &out[0]).side_two.pokemon[P0].hp, 0);
    assert_eq!(foe_damage(&out[0]), 1);
}

#[test]
fn fling_berry_ignores_unnerve_and_ability_changes_start_costar_hospitality_and_end_gas() {
    let mut fling = battle();
    fling.side_one.pokemon[P0].item = Items::SITRUSBERRY;
    fling.side_one.pokemon[P1].ability = Abilities::UNNERVE;
    fling.side_two.pokemon[P0].hp = 100;
    set_move(&mut fling, A, P0, Choices::FLING);
    let out = simulate(
        &mut fling,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&fling, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    let fling_damage = out[0]
        .instruction_list
        .iter()
        .find_map(|i| match i {
            Instruction::Damage(d) if d.side_ref == B => Some(d.damage_amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(after.side_two.pokemon[P0].hp, 100 - fling_damage + 50);

    let mut rp = battle();
    rp.side_two.pokemon[P0].ability = Abilities::HOSPITALITY;
    rp.side_one.pokemon[P1].hp = 100;
    set_move(&mut rp, A, P0, Choices::ROLEPLAY);
    let out = simulate(
        &mut rp,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&rp, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].ability, Abilities::HOSPITALITY);
    assert_eq!(after.side_one.pokemon[P1].hp, 150);

    let mut costar = battle();
    costar.side_one.pokemon[P0].ability = Abilities::COSTAR;
    costar.side_two.slot_b.as_mut().unwrap().attack_boost = 2;
    set_move(&mut costar, A, P0, Choices::ENTRAINMENT);
    let out = simulate(
        &mut costar,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&costar, &out[0]);
    assert_eq!(after.side_two.pokemon[P0].ability, Abilities::COSTAR);
    assert_eq!(after.side_two.attack_boost, 2);

    let mut gas = battle();
    gas.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    gas.side_one.pokemon[P1].ability = Abilities::NEUTRALIZINGGAS;
    gas.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut gas, A, P0, Choices::ENTRAINMENT);
    let before = format!("{gas:?}");
    let mut choice = MOVES[&Choices::ENTRAINMENT].clone();
    let out = generate_instructions_against_ally(
        &mut gas,
        &BattlePosition { side: A, slot: 0 },
        &mut choice,
        false,
    );
    assert_eq!(before, format!("{gas:?}"));
    let after = apply(&gas, &out[0]);
    assert_eq!(after.side_one.pokemon[P1].ability, Abilities::LEVITATE);
    assert_eq!(after.side_one.attack_boost, -1);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, -1);
}

#[test]
fn skill_swap_role_play_entrainment_and_doodle_flags_and_on_start() {
    let mut ss_ally = battle();
    ss_ally.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    ss_ally.side_one.pokemon[P1].ability = Abilities::LEVITATE;
    set_move(&mut ss_ally, A, P0, Choices::SKILLSWAP);
    let mut choice = MOVES[&Choices::SKILLSWAP].clone();
    let before = format!("{ss_ally:?}");
    let out = generate_instructions_against_ally(
        &mut ss_ally,
        &BattlePosition { side: A, slot: 0 },
        &mut choice,
        false,
    );
    let after = apply(&ss_ally, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].ability, Abilities::LEVITATE);
    assert_eq!(after.side_one.pokemon[P1].ability, Abilities::INTIMIDATE);
    assert_eq!(after.side_two.attack_boost, -1);
    assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    let mut rt = ss_ally.clone();
    rt.apply_instructions(&out[0].instruction_list);
    rt.reverse_instructions(&out[0].instruction_list);
    assert_eq!(before, format!("{rt:?}"));

    let mut ss_foe = battle();
    ss_foe.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    ss_foe.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut ss_foe, A, P0, Choices::SKILLSWAP);
    let out = simulate(
        &mut ss_foe,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&ss_foe, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].ability, Abilities::INTIMIDATE);
    assert_eq!(after.side_two.pokemon[P0].ability, Abilities::LEVITATE);
    assert_eq!(after.side_two.attack_boost, -1);
    assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, -1);

    let mut ss_wg = battle();
    ss_wg.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    ss_wg.side_two.pokemon[P0].ability = Abilities::WONDERGUARD;
    set_move(&mut ss_wg, A, P0, Choices::SKILLSWAP);
    let wg_out = simulate(
        &mut ss_wg,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let wg_after = apply(&ss_wg, &wg_out[0]);
    assert_eq!(wg_after.side_one.pokemon[P0].ability, Abilities::LEVITATE);
    assert_eq!(
        wg_after.side_two.pokemon[P0].ability,
        Abilities::WONDERGUARD
    );

    let mut ss_same = battle();
    ss_same.side_one.pokemon[P0].ability = Abilities::INTIMIDATE;
    ss_same.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut ss_same, A, P0, Choices::SKILLSWAP);
    let same_out = simulate(
        &mut ss_same,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let same_after = apply(&ss_same, &same_out[0]);
    if cfg!(any(feature = "gen4", feature = "gen5")) {
        assert_eq!(same_after.side_two.attack_boost, 0);
    } else {
        assert_eq!(same_after.side_two.attack_boost, -1);
        assert_eq!(same_after.side_one.attack_boost, -1);
    }

    let mut rp = battle();
    rp.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    rp.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut rp, A, P0, Choices::ROLEPLAY);
    let rp_out = simulate(
        &mut rp,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let rp_after = apply(&rp, &rp_out[0]);
    assert_eq!(rp_after.side_one.pokemon[P0].ability, Abilities::INTIMIDATE);
    assert_eq!(rp_after.side_two.attack_boost, -1);

    let mut ent = battle();
    ent.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    ent.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut ent, A, P0, Choices::ENTRAINMENT);
    let ent_out = simulate(
        &mut ent,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(
        apply(&ent, &ent_out[0]).side_two.pokemon[P0].ability,
        Abilities::LEVITATE
    );

    ent.side_two.pokemon[P0].ability = Abilities::TRUANT;
    let tru_out = simulate(
        &mut ent,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(
        apply(&ent, &tru_out[0]).side_two.pokemon[P0].ability,
        Abilities::TRUANT
    );

    let mut doodle = battle();
    doodle.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    doodle.side_one.pokemon[P1].ability = Abilities::STATIC;
    doodle.side_two.pokemon[P0].ability = Abilities::INTIMIDATE;
    set_move(&mut doodle, A, P0, Choices::DOODLE);
    let d_out = simulate(
        &mut doodle,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let d_after = apply(&doodle, &d_out[0]);
    assert_eq!(d_after.side_one.pokemon[P0].ability, Abilities::INTIMIDATE);
    assert_eq!(d_after.side_one.pokemon[P1].ability, Abilities::INTIMIDATE);
    assert_eq!(d_after.side_two.attack_boost, -2);
    assert_eq!(d_after.side_two.slot_b.as_ref().unwrap().attack_boost, -2);

    doodle.side_one.pokemon[P1].ability = Abilities::MULTITYPE;
    let d2_out = simulate(
        &mut doodle,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let d2_after = apply(&doodle, &d2_out[0]);
    assert_eq!(d2_after.side_one.pokemon[P0].ability, Abilities::INTIMIDATE);
    assert_eq!(d2_after.side_one.pokemon[P1].ability, Abilities::MULTITYPE);
}

#[test]
fn tailwind_duration_by_gen_wind_rider_wind_power_and_same_turn_speed() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::WINDRIDER;
    state.side_one.pokemon[P1].ability = Abilities::WINDPOWER;
    set_move(&mut state, A, P0, Choices::TAILWIND);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    let expected_tw = if cfg!(feature = "gen4") { 2 } else { 3 };
    assert_eq!(after.side_one.side_conditions.tailwind, expected_tw);
    assert_eq!(after.side_one.attack_boost, 1);
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CHARGE));

    let mut again = after.clone();
    let out2 = simulate(&mut again, [SPREAD, PASS], [PASS, PASS], false);
    let after2 = apply(&again, &out2[0]);
    assert_eq!(after2.side_one.attack_boost, 1);
}

#[test]
fn trick_room_toggles_activates_for_five_turns_and_inverts_order() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::TRICKROOM);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert!(after.trick_room.active);
    assert_eq!(after.trick_room.turns_remaining, 4);

    let mut cancel = after.clone();
    let out2 = simulate(&mut cancel, [SPREAD, PASS], [PASS, PASS], false);
    let after2 = apply(&cancel, &out2[0]);
    assert!(!after2.trick_room.active);
    assert_eq!(after2.trick_room.turns_remaining, 0);
}

#[test]
fn court_change_swaps_all_modeled_side_conditions_and_leaves_guards() {
    let mut state = battle();
    state.side_one.side_conditions.spikes = 2;
    state.side_one.side_conditions.tailwind = 3;
    state.side_one.side_conditions.mist = 4;
    state.side_one.side_conditions.wide_guard = 1;
    state.side_two.side_conditions.spikes = 1;
    state.side_two.side_conditions.safeguard = 2;
    state.side_two.side_conditions.stealth_rock = 1;
    state.side_two.side_conditions.lucky_chant = 3;
    state.side_two.side_conditions.quick_guard = 1;
    set_move(&mut state, A, P0, Choices::COURTCHANGE);

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_one.side_conditions.spikes, 1);
    assert_eq!(after.side_one.side_conditions.stealth_rock, 1);
    assert_eq!(after.side_one.side_conditions.safeguard, 1);
    assert_eq!(after.side_one.side_conditions.lucky_chant, 2);
    assert!(!out[0].instruction_list.iter().any(|ins| matches!(
        ins,
        Instruction::ChangeSideCondition(c)
            if c.amount > 0
                && matches!(
                    (c.side_ref, c.side_condition),
                    (B, PokemonSideCondition::WideGuard) | (A, PokemonSideCondition::QuickGuard)
                )
    )));

    assert_eq!(after.side_two.side_conditions.spikes, 2);
    assert_eq!(after.side_two.side_conditions.tailwind, 2);
    assert_eq!(after.side_two.side_conditions.mist, 3);
}

#[test]
fn perish_song_hits_all_actives_respects_soundproof_and_does_not_reset() {
    let mut state = battle();
    state.side_two.pokemon[P1].ability = Abilities::SOUNDPROOF;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PERISH3);
    set_move(&mut state, A, P0, Choices::PERISHSONG);

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert!(after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH3));
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH2));
    assert!(after
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH3));
    assert!(!after
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH3));
    assert!(!after
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH4));
}

#[test]
fn sleep_clause_is_off_in_doubles() {
    let mut two_spores = battle();
    set_move(&mut two_spores, A, P0, Choices::SPORE);
    set_move(&mut two_spores, A, P1, Choices::SPORE);
    let out = simulate(
        &mut two_spores,
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
        [PASS, PASS],
        false,
    );
    let spend_pp = Instruction::DecrementPP(DecrementPPInstruction {
        side_ref: A,
        move_index: M0,
        amount: 1,
    });
    let sleep = |pokemon_index| {
        Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: B,
            pokemon_index,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::SLEEP,
        })
    };
    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            spend_pp.clone(),
            sleep(P0),
            Instruction::SwapSlots(A),
            spend_pp.clone(),
            Instruction::SwapSlots(B),
            sleep(P1),
            Instruction::SwapSlots(B),
            Instruction::SwapSlots(A),
        ],
    }];
    assert_eq!(expected_instructions, out);

    let mut yawn = battle();
    yawn.side_two.pokemon[P1].status = PokemonStatus::SLEEP;
    set_move(&mut yawn, A, P0, Choices::YAWN);
    let applied = simulate(
        &mut yawn,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let yawn_timer = |amount| {
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: B,
            volatile_status: PokemonVolatileStatus::YAWN,
            amount,
        })
    };
    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            spend_pp,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::YAWN,
            }),
            yawn_timer(1),
        ],
    }];
    assert_eq!(expected_instructions, applied);

    let mut drowsy = apply(&yawn, &applied[0]);
    let ended = simulate(&mut drowsy, [PASS, PASS], [PASS, PASS], false);
    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::YAWN,
            }),
            yawn_timer(-1),
            sleep(P0),
        ],
    }];
    assert_eq!(expected_instructions, ended);
}

#[test]
fn haze_resets_all_actives_and_clear_smog_resets_only_hit_recipient() {
    let mut state = battle();
    state.side_one.attack_boost = 2;
    state.side_one.slot_b.as_mut().unwrap().defense_boost = 3;
    state.side_two.special_attack_boost = 2;
    state.side_two.slot_b.as_mut().unwrap().speed_boost = -2;
    set_move(&mut state, A, P0, Choices::HAZE);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_one.attack_boost, 0);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().defense_boost, 0);
    assert_eq!(after.side_two.special_attack_boost, 0);
    assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, 0);

    let mut cs = battle();
    cs.side_one.accuracy_boost = -6;
    cs.side_two.attack_boost = 2;
    cs.side_two.slot_b.as_mut().unwrap().attack_boost = 2;
    set_move(&mut cs, A, P0, Choices::CLEARSMOG);
    let cs_out = simulate(
        &mut cs,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(cs_out.len(), 1);
    let cs_after = apply(&cs, &cs_out[0]);
    assert_eq!(cs_after.side_two.attack_boost, 0);
    assert_eq!(cs_after.side_two.slot_b.as_ref().unwrap().attack_boost, 2);

    cs.side_two.substitute_health = 100;
    cs.side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    let cs_sub = simulate(
        &mut cs,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&cs, &cs_sub[0]).side_two.attack_boost, 2);
}

#[test]
fn foe_side_hazards_pressure_and_magic_bounce_from_slot_1() {
    let mut state = battle();
    state.side_two.pokemon[P0].ability = Abilities::PRESSURE;
    state.side_two.pokemon[P1].ability = Abilities::PRESSURE;
    set_move(&mut state, A, P0, Choices::STEALTHROCK);
    set_move(&mut state, A, P1, Choices::STICKYWEB);
    let out = simulate(&mut state, [SPREAD, SPREAD], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_two.side_conditions.stealth_rock, 1);
    assert_eq!(after.side_two.side_conditions.sticky_web, 1);
    assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, 9);
    assert_eq!(after.side_one.pokemon[P1].moves[&M0].pp, 11);

    let mut mb = battle();
    mb.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
    set_move(&mut mb, A, P0, Choices::SPIKES);
    set_move(&mut mb, A, P1, Choices::TOXICSPIKES);
    let mb_out = simulate(&mut mb, [SPREAD, SPREAD], [PASS, PASS], false);
    let mb_after = apply(&mb, &mb_out[0]);
    assert_eq!(mb_after.side_one.side_conditions.spikes, 1);
    assert_eq!(mb_after.side_one.side_conditions.toxic_spikes, 1);
    assert_eq!(mb_after.side_two.side_conditions.spikes, 0);
    assert_eq!(mb_after.side_two.side_conditions.toxic_spikes, 0);
}

#[test]
fn fake_out_per_slot_first_turn_and_switch_reset() {
    let mut state = battle();
    state.use_last_used_move = true;
    state.side_one.last_used_move = LastUsedMove::Move(M0);
    set_move(&mut state, A, P0, Choices::FAKEOUT);
    set_move(&mut state, A, P1, Choices::FAKEOUT);
    set_move(&mut state, B, P0, Choices::TACKLE);
    set_move(&mut state, B, P1, Choices::TACKLE);

    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
        false,
    );
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_two.pokemon[P0].hp, 200);
    assert!(after.side_one.pokemon[P0].hp < 200);
    assert!(after.side_two.pokemon[P1].hp < 200);
    assert_eq!(after.side_one.pokemon[P1].hp, 200);

    let mut turn2 = after.clone();
    let out2 = simulate(
        &mut turn2,
        [PASS, action(SlotTarget::Foe(1))],
        [PASS, PASS],
        false,
    );
    assert_eq!(
        apply(&turn2, &out2[0]).side_two.pokemon[P1].hp,
        turn2.side_two.pokemon[P1].hp
    );

    let mut turn3 = after.clone();
    turn3.side_one.pokemon[P2].hp = 200;
    turn3.side_one.pokemon[P2].maxhp = 200;
    set_move(&mut turn3, A, P2, Choices::FAKEOUT);
    let switch = SlotChoice {
        choice: MoveChoice::Switch(P2),
        target: SlotTarget::None,
    };
    let out3 = simulate(&mut turn3, [switch, PASS], [PASS, PASS], false);
    let mut turn4 = apply(&turn3, &out3[0]);
    assert_eq!(turn4.side_one.active_index, P2);
    let foe_hp = turn4.side_two.pokemon[P0].hp;
    let out4 = simulate(
        &mut turn4,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(apply(&turn4, &out4[0]).side_two.pokemon[P0].hp < foe_hp);
}

#[test]
fn aroma_veil_blocks_mental_volatiles_and_psychic_noise_unless_mold_breaker() {
    for (mv, vs) in [
        (Choices::TAUNT, PokemonVolatileStatus::TAUNT),
        (Choices::ENCORE, PokemonVolatileStatus::ENCORE),
        (Choices::DISABLE, PokemonVolatileStatus::DISABLE),
        (Choices::TORMENT, PokemonVolatileStatus::TORMENT),
        (Choices::HEALBLOCK, PokemonVolatileStatus::HEALBLOCK),
    ] {
        let mut state = battle();
        state.side_two.pokemon[P1].ability = Abilities::AROMAVEIL;
        state.side_two.last_used_move = LastUsedMove::Move(M0);
        set_move(&mut state, B, P0, Choices::TACKLE);
        set_move(&mut state, A, P0, mv);
        let slot_choice = if mv == Choices::HEALBLOCK {
            SPREAD
        } else {
            action(SlotTarget::Foe(0))
        };
        let out = simulate(&mut state, [slot_choice, PASS], [PASS, PASS], false);
        for branch in &out {
            let after = apply(&state, branch);
            assert!(
                !after.side_two.volatile_statuses.contains(&vs),
                "{:?} should be blocked by partner Aroma Veil",
                mv
            );
        }

        state.side_one.pokemon[P0].ability = Abilities::MOLDBREAKER;
        let mb_out = simulate(&mut state, [slot_choice, PASS], [PASS, PASS], false);
        let applied = mb_out
            .iter()
            .any(|b| apply(&state, b).side_two.volatile_statuses.contains(&vs));
        assert!(
            applied,
            "{:?} with Mold Breaker should bypass Aroma Veil",
            mv
        );
    }

    let mut pn = battle();
    pn.side_two.pokemon[P1].ability = Abilities::AROMAVEIL;
    set_move(&mut pn, A, P0, Choices::PSYCHICNOISE);
    let pn_out = simulate(
        &mut pn,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let pn_after = apply(&pn, &pn_out[0]);
    assert!(pn_after.side_two.pokemon[P0].hp < 200);
    assert!(!pn_after
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK));
}

#[test]
fn spread_stat_drop_moves_apply_per_recipient_with_immunities() {
    let mut snarl = battle();
    snarl.side_two.pokemon[P1].ability = Abilities::SOUNDPROOF;
    set_move(&mut snarl, A, P0, Choices::SNARL);
    let s_out = simulate(&mut snarl, [SPREAD, PASS], [PASS, PASS], false);
    let hit = s_out
        .iter()
        .find(|b| apply(&snarl, b).side_two.special_attack_boost == -1)
        .expect("Snarl hit branch");
    let s_after = apply(&snarl, hit);
    assert!(s_after.side_two.pokemon[P0].hp < 200);
    assert_eq!(s_after.side_two.pokemon[P1].hp, 200);
    assert_eq!(
        s_after
            .side_two
            .slot_b
            .as_ref()
            .unwrap()
            .special_attack_boost,
        0
    );

    let mut iw = battle();
    iw.side_two.pokemon[P1].ability = Abilities::WINDRIDER;
    set_move(&mut iw, A, P0, Choices::ICYWIND);
    let iw_out = simulate(&mut iw, [SPREAD, PASS], [PASS, PASS], false);
    let mut wind_rider_chance = 0.0;
    let mut other_foe_hit = false;
    for branch in &iw_out {
        let after = apply(&iw, branch);
        assert_eq!(after.side_two.pokemon[P1].hp, 200);
        other_foe_hit |= after.side_two.speed_boost == -1;
        if after.side_two.slot_b.as_ref().unwrap().attack_boost == 1 {
            wind_rider_chance += branch.percentage;
        }
    }
    assert!(other_foe_hit);
    let expected_chance = if cfg!(feature = "gen4") {
        MOVES[&Choices::ICYWIND].accuracy
    } else {
        100.0
    };
    assert!((wind_rider_chance - expected_chance).abs() < 0.0001);

    let mut ew = battle();
    ew.side_two.pokemon[P1].types = (PokemonType::GROUND, PokemonType::TYPELESS);
    set_move(&mut ew, A, P0, Choices::ELECTROWEB);
    let ew_out = simulate(&mut ew, [SPREAD, PASS], [PASS, PASS], false);
    let ew_hit = ew_out
        .iter()
        .find(|b| apply(&ew, b).side_two.speed_boost == -1)
        .expect("Electroweb hit branch");
    assert_eq!(apply(&ew, ew_hit).side_two.pokemon[P1].hp, 200);

    let mut sb = battle();
    sb.side_two.pokemon[P1].ability = Abilities::CLEARBODY;
    set_move(&mut sb, A, P0, Choices::STRUGGLEBUG);
    let sb_out = simulate(&mut sb, [SPREAD, PASS], [PASS, PASS], false);
    let sb_after = apply(&sb, &sb_out[0]);
    assert!(sb_after.side_two.pokemon[P0].hp < 200);
    assert!(sb_after.side_two.pokemon[P1].hp < 200);
    assert_eq!(sb_after.side_two.special_attack_boost, -1);
    assert_eq!(
        sb_after
            .side_two
            .slot_b
            .as_ref()
            .unwrap()
            .special_attack_boost,
        0
    );

    let mut bs = battle();
    bs.side_two.pokemon[P1].types = (PokemonType::FAIRY, PokemonType::TYPELESS);
    set_move(&mut bs, A, P0, Choices::BREAKINGSWIPE);
    let bs_out = simulate(&mut bs, [SPREAD, PASS], [PASS, PASS], false);
    let bs_after = apply(&bs, &bs_out[0]);
    assert!(bs_after.side_two.pokemon[P0].hp < 200);
    assert_eq!(bs_after.side_two.attack_boost, -1);
    assert_eq!(bs_after.side_two.pokemon[P1].hp, 200);
    assert_eq!(bs_after.side_two.slot_b.as_ref().unwrap().attack_boost, 0);
}

#[test]
fn expanding_force_and_rising_voltage_terrain_and_grounded_rules() {
    let mut ef = battle();
    ef.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    ef.terrain.turns_remaining = 5;
    let mut grounded_choice = MOVES[&Choices::EXPANDINGFORCE].clone();
    modify_choice(&ef, &mut grounded_choice, &MOVES[&Choices::NONE], &A);
    assert_eq!(grounded_choice.base_power, 120.0);
    assert!(expanding_force_is_spread(
        &mut ef,
        &BattlePosition { side: A, slot: 0 }
    ));

    ef.side_one.pokemon[P0].ability = Abilities::LEVITATE;
    let mut floating_choice = MOVES[&Choices::EXPANDINGFORCE].clone();
    modify_choice(&ef, &mut floating_choice, &MOVES[&Choices::NONE], &A);
    assert_eq!(floating_choice.base_power, 80.0);
    assert!(!expanding_force_is_spread(
        &mut ef,
        &BattlePosition { side: A, slot: 0 }
    ));

    ef.side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::ROOST);
    let mut roost_choice = MOVES[&Choices::EXPANDINGFORCE].clone();
    modify_choice(&ef, &mut roost_choice, &MOVES[&Choices::NONE], &A);
    assert_eq!(roost_choice.base_power, 80.0);
    ef.side_one.pokemon[P0].ability = Abilities::NONE;
    ef.side_one.pokemon[P0].types = (PokemonType::FLYING, PokemonType::TYPELESS);
    let mut roost_flying_choice = MOVES[&Choices::EXPANDINGFORCE].clone();
    modify_choice(&ef, &mut roost_flying_choice, &MOVES[&Choices::NONE], &A);
    assert_eq!(roost_flying_choice.base_power, 120.0);

    let mut rv = battle();
    rv.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    rv.terrain.turns_remaining = 5;
    let mut rv_grounded = MOVES[&Choices::RISINGVOLTAGE].clone();
    modify_choice(&rv, &mut rv_grounded, &MOVES[&Choices::NONE], &A);
    assert_eq!(rv_grounded.base_power, 140.0);

    rv.side_two.pokemon[P0].types = (PokemonType::FLYING, PokemonType::TYPELESS);
    let mut rv_flying = MOVES[&Choices::RISINGVOLTAGE].clone();
    modify_choice(&rv, &mut rv_flying, &MOVES[&Choices::NONE], &A);
    assert_eq!(rv_flying.base_power, 70.0);
}

#[test]
fn steel_roller_and_ice_spinner_terrain_clearing_and_failure_without_terrain() {
    let mut sr_none = battle();
    set_move(&mut sr_none, A, P0, Choices::STEELROLLER);
    let out_none = simulate(
        &mut sr_none,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&sr_none, &out_none[0]).side_two.pokemon[P0].hp, 200);

    let mut sr = battle();
    sr.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    sr.terrain.turns_remaining = 5;
    set_move(&mut sr, A, P0, Choices::STEELROLLER);
    let out_sr = simulate(
        &mut sr,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after_sr = apply(&sr, &out_sr[0]);
    assert!(after_sr.side_two.pokemon[P0].hp < 200);
    assert_eq!(after_sr.terrain.terrain_type, Terrain::NONE);

    let mut is = battle();
    is.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    is.terrain.turns_remaining = 5;
    set_move(&mut is, A, P0, Choices::ICESPINNER);
    let out_is = simulate(
        &mut is,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let after_is = apply(&is, &out_is[0]);
    assert!(after_is.side_two.pokemon[P0].hp < 200);
    assert_eq!(after_is.terrain.terrain_type, Terrain::NONE);
}

#[test]
fn make_it_rain_drops_spa_once_across_two_targets() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::MAKEITRAIN);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let both_hit = out
        .iter()
        .find(|b| {
            let a = apply(&state, b);
            a.side_two.pokemon[P0].hp < 200 && a.side_two.pokemon[P1].hp < 200
        })
        .expect("both targets hit");
    let after = apply(&state, both_hit);
    let expected_drop = if cfg!(feature = "champions") { -2 } else { -1 };
    assert_eq!(after.side_one.special_attack_boost, expected_drop);
}

#[test]
fn round_and_echoed_voice_sound_mechanics_in_doubles() {
    for mv in [Choices::ROUND, Choices::ECHOEDVOICE] {
        let mut state = battle();
        state.side_two.substitute_health = 50;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_two.pokemon[P1].ability = Abilities::SOUNDPROOF;
        set_move(&mut state, A, P0, mv);
        set_move(&mut state, A, P1, mv);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
            [PASS, PASS],
            false,
        );
        let after = apply(&state, &out[0]);
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_two.substitute_health, 50);
        assert_eq!(after.side_two.pokemon[P1].hp, 200);
    }
}

#[test]
fn fling_uses_the_items_available_in_each_generation() {
    let gen5_or_later = !cfg!(feature = "gen4");
    let gen6_or_later = !cfg!(any(feature = "gen4", feature = "gen5"));
    let gen8_or_later = cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    ));
    let gen9_or_champions = cfg!(any(feature = "gen9", feature = "champions"));
    let stones = cfg!(any(
        feature = "gen6",
        feature = "gen7",
        feature = "champions"
    ));
    for (item, species, succeeds) in [
        (Items::MENTALHERB, PokemonName::SNORLAX, true),
        (Items::QUICKCLAW, PokemonName::SNORLAX, true),
        (Items::EJECTBUTTON, PokemonName::SNORLAX, gen5_or_later),
        (Items::REDCARD, PokemonName::SNORLAX, gen5_or_later),
        (Items::SAFETYGOGGLES, PokemonName::SNORLAX, gen6_or_later),
        (Items::EJECTPACK, PokemonName::SNORLAX, gen8_or_later),
        (Items::ROOMSERVICE, PokemonName::SNORLAX, gen8_or_later),
        (
            Items::ABILITYSHIELD,
            PokemonName::SNORLAX,
            gen9_or_champions,
        ),
        (Items::MIRRORHERB, PokemonName::SNORLAX, gen9_or_champions),
        (Items::CHARIZARDITEX, PokemonName::SNORLAX, stones),
        (Items::CHARIZARDITEX, PokemonName::CHARIZARD, false),
        (Items::CHARIZARDITEX, PokemonName::CHARIZARDMEGAX, false),
        (Items::RAICHUNITEX, PokemonName::RAICHUALOLA, false),
        (Items::SLOWBRONITE, PokemonName::SLOWBROGALAR, false),
        (Items::GRENINJITE, PokemonName::GRENINJABOND, false),
        (Items::ZYGARDITE, PokemonName::SNORLAX, stones),
        (Items::ZYGARDITE, PokemonName::ZYGARDE, false),
        (Items::ZYGARDITE, PokemonName::ZYGARDE10, false),
        (Items::ZYGARDITE, PokemonName::ZYGARDECOMPLETE, false),
        (Items::ZYGARDITE, PokemonName::ZYGARDEMEGA, false),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P0].item = item;
        state.side_one.pokemon[P0].id = species;
        set_move(&mut state, A, P0, Choices::FLING);
        let branches = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS; 2],
            false,
        );
        assert!(!branches.is_empty());
        for branch in branches {
            let after = apply(&state, &branch);
            assert_eq!(
                after.side_one.pokemon[P0].item == Items::NONE,
                succeeds,
                "{:?}",
                item
            );
            assert_eq!(after.side_two.pokemon[P0].hp < 200, succeeds, "{:?}", item);
        }
    }
}

#[test]
fn klutz_blocks_fling_from_gen5_and_embargo_in_every_generation() {
    let klutz_succeeds = cfg!(feature = "gen4");
    for (ability, volatile, succeeds) in [
        (Abilities::NONE, None, true),
        (Abilities::KLUTZ, None, klutz_succeeds),
        (Abilities::NONE, Some(PokemonVolatileStatus::EMBARGO), false),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P0].ability = ability;
        state.side_one.pokemon[P0].item = Items::IRONBALL;
        if let Some(volatile) = volatile {
            state.side_one.volatile_statuses.insert(volatile);
        }
        set_move(&mut state, A, P0, Choices::FLING);

        let branches = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );

        for branch in &branches {
            let after = apply(&state, branch);
            assert_eq!(after.side_two.pokemon[P0].hp < 200, succeeds);
            assert_eq!(
                after.side_one.pokemon[P0].item,
                if succeeds {
                    Items::NONE
                } else {
                    Items::IRONBALL
                }
            );
        }
    }
}

#[test]
fn flung_mental_herb_cures_the_target() {
    for target in [SlotTarget::Own(1), SlotTarget::Foe(1)] {
        let mut state = battle();
        state.side_one.pokemon[P0].item = Items::MENTALHERB;
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b
                .as_mut()
                .unwrap()
                .volatile_statuses
                .insert(PokemonVolatileStatus::ATTRACT);
        }
        set_move(&mut state, A, P0, Choices::FLING);

        let branches = simulate(&mut state, [action(target), PASS], [PASS, PASS], false);

        for branch in &branches {
            let after = apply(&state, branch);
            let attracted = [&after.side_one, &after.side_two].map(|side| {
                side.slot_b
                    .as_ref()
                    .unwrap()
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::ATTRACT)
            });
            assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
            assert_eq!(
                attracted,
                [target == SlotTarget::Foe(1), target == SlotTarget::Own(1)]
            );
        }
    }
}

#[test]
fn fling_bestow_and_trick_on_ally_and_foe() {
    let mut fl_ally = battle();
    fl_ally.side_one.pokemon[P0].item = Items::SITRUSBERRY;
    fl_ally.side_one.pokemon[P1].hp = 100;
    set_move(&mut fl_ally, A, P0, Choices::FLING);
    let out = simulate(
        &mut fl_ally,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let after = apply(&fl_ally, &out[0]);
    assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    assert!(after.side_one.pokemon[P1].hp > 100);

    let mut fl_prot = battle();
    fl_prot.side_one.pokemon[P0].item = Items::SITRUSBERRY;
    fl_prot.side_one.pokemon[P1].hp = 100;
    set_move(&mut fl_prot, A, P0, Choices::FLING);
    set_move(&mut fl_prot, A, P1, Choices::PROTECT);
    let out_p = simulate(
        &mut fl_prot,
        [action(SlotTarget::Own(1)), SPREAD],
        [PASS, PASS],
        false,
    );
    let after_p = apply(&fl_prot, &out_p[0]);
    assert_eq!(after_p.side_one.pokemon[P0].item, Items::NONE);
    assert_eq!(after_p.side_one.pokemon[P1].hp, 100);

    let mut fl_orb = battle();
    fl_orb.side_one.pokemon[P0].item = Items::FLAMEORB;
    set_move(&mut fl_orb, A, P0, Choices::FLING);
    let orb_out = simulate(
        &mut fl_orb,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    let orb_after = apply(&fl_orb, &orb_out[0]);
    assert_eq!(orb_after.side_one.pokemon[P0].item, Items::NONE);
    assert_eq!(orb_after.side_two.pokemon[P0].status, PokemonStatus::BURN);

    let mut fl_lum = battle();
    fl_lum.side_one.pokemon[P0].item = Items::LUMBERRY;
    fl_lum.side_one.pokemon[P1].status = PokemonStatus::BURN;
    set_move(&mut fl_lum, A, P0, Choices::FLING);
    let lum_out = simulate(
        &mut fl_lum,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let lum_after = apply(&fl_lum, &lum_out[0]);
    assert_eq!(lum_after.side_one.pokemon[P0].item, Items::NONE);
    assert_eq!(lum_after.side_one.pokemon[P1].status, PokemonStatus::NONE);

    let mut bes = battle();
    bes.side_one.pokemon[P0].item = Items::LEFTOVERS;
    set_move(&mut bes, A, P0, Choices::BESTOW);
    let b_out = simulate(
        &mut bes,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let b_after = apply(&bes, &b_out[0]);
    assert_eq!(b_after.side_one.pokemon[P0].item, Items::NONE);
    assert_eq!(b_after.side_one.pokemon[P1].item, Items::LEFTOVERS);

    bes.side_one.pokemon[P1].item = Items::CHOICEBAND;
    let b_fail = simulate(
        &mut bes,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let b_fail_after = apply(&bes, &b_fail[0]);
    assert_eq!(b_fail_after.side_one.pokemon[P0].item, Items::LEFTOVERS);
    assert_eq!(b_fail_after.side_one.pokemon[P1].item, Items::CHOICEBAND);

    let mut tr = battle();
    tr.side_one.pokemon[P0].item = Items::CHOICESCARF;
    tr.side_one.pokemon[P1].item = Items::LEFTOVERS;
    set_move(&mut tr, A, P0, Choices::TRICK);
    let tr_out = simulate(
        &mut tr,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    let tr_after = apply(&tr, &tr_out[0]);
    assert_eq!(tr_after.side_one.pokemon[P0].item, Items::LEFTOVERS);
    assert_eq!(tr_after.side_one.pokemon[P1].item, Items::CHOICESCARF);

    let mut tr_perm = battle();
    tr_perm.side_one.pokemon[P0].item = Items::CHARIZARDITEX;
    tr_perm.side_one.pokemon[P1].item = Items::LEFTOVERS;
    set_move(&mut tr_perm, A, P0, Choices::TRICK);
    let perm_out = simulate(
        &mut tr_perm,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(
        apply(&tr_perm, &perm_out[0]).side_one.pokemon[P0].item,
        Items::CHARIZARDITEX
    );
}

#[cfg(feature = "champions")]
#[test]
fn champions_make_it_rain_and_rock_slide_exact_bp_accuracy_and_secondaries() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::MAKEITRAIN);
    let mut mir = MOVES[&Choices::MAKEITRAIN].clone();
    modify_choice(&state, &mut mir, &MOVES[&Choices::NONE], &A);
    assert_eq!(mir.base_power, 120.0);
    assert_eq!(mir.accuracy, 95.0);

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let both_hit_pct: f32 = out
        .iter()
        .filter(|b| {
            let a = apply(&state, b);
            a.side_two.pokemon[P0].hp < 200 && a.side_two.pokemon[P1].hp < 200
        })
        .map(|b| b.percentage)
        .sum();
    let both_miss_pct: f32 = out
        .iter()
        .filter(|b| {
            let a = apply(&state, b);
            a.side_two.pokemon[P0].hp == 200 && a.side_two.pokemon[P1].hp == 200
        })
        .map(|b| b.percentage)
        .sum();
    assert!((both_hit_pct - 90.25).abs() < 0.05, "{}", both_hit_pct);
    assert!((both_miss_pct - 0.25).abs() < 0.05, "{}", both_miss_pct);

    let mut rs = battle();
    set_move(&mut rs, A, P0, Choices::ROCKSLIDE);
    set_move(&mut rs, B, P0, Choices::SPLASH);
    set_move(&mut rs, B, P1, Choices::SPLASH);
    let rs_out = simulate(&mut rs, [SPREAD, PASS], [SPREAD, SPREAD], false);
    let rs_both_hit: f32 = rs_out
        .iter()
        .filter(|b| {
            let a = apply(&rs, b);
            a.side_two.pokemon[P0].hp < 200 && a.side_two.pokemon[P1].hp < 200
        })
        .map(|b| b.percentage)
        .sum();
    assert!((rs_both_hit - 90.25).abs() < 0.05, "{}", rs_both_hit);
}

#[cfg(feature = "champions")]
#[test]
fn champions_milk_drink_ally_dragon_cheer_sound_and_order_up_live_tatsugiri() {
    let mut md = battle();
    md.side_one.pokemon[P1].hp = 60;
    set_move(&mut md, A, P0, Choices::MILKDRINK);
    let md_out = simulate(
        &mut md,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&md, &md_out[0]).side_one.pokemon[P1].hp, 160);

    let mut dc = battle();
    set_move(&mut dc, A, P0, Choices::DRAGONCHEER);
    let dc_ok = simulate(
        &mut dc,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(apply(&dc, &dc_ok[0])
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DRAGONCHEER1));

    dc.side_one.pokemon[P1].ability = Abilities::SOUNDPROOF;
    let dc_sp = simulate(
        &mut dc,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(!apply(&dc, &dc_sp[0])
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DRAGONCHEER1));

    let mut ou = battle();
    ou.side_one.pokemon[P0].id = PokemonName::DONDOZO;
    ou.side_one.pokemon[P1].id = PokemonName::TATSUGIRIDROOPY;
    ou.side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::COMMANDED);
    set_move(&mut ou, A, P0, Choices::ORDERUP);
    let ou_live = simulate(
        &mut ou,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&ou, &ou_live[0]).side_one.defense_boost, 1);

    ou.side_one.pokemon[P1].hp = 0;
    let ou_dead = simulate(
        &mut ou,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(apply(&ou, &ou_dead[0]).side_one.defense_boost, 0);
}

#[cfg(feature = "champions")]
#[test]
fn champions_move_data_overrides_bp_accuracy_flags_and_secondaries() {
    let mut state = battle();
    state.side_one.pokemon[P0].types = (PokemonType::ELECTRIC, PokemonType::TYPELESS);
    let check = |mv: Choices| {
        let mut c = MOVES[&mv].clone();
        modify_choice(&state, &mut c, &MOVES[&Choices::NONE], &A);
        c
    };

    let crab = check(Choices::CRABHAMMER);
    assert_eq!(crab.base_power, 100.0);
    assert_eq!(crab.accuracy, 95.0);

    let syrup = check(Choices::SYRUPBOMB);
    assert_eq!(syrup.base_power, 60.0);
    assert_eq!(syrup.accuracy, 90.0);

    assert!(check(Choices::CLANGOROUSSOUL).accuracy.is_infinite());
    assert!(check(Choices::CRUSHCLAW).flags.slicing);
    assert!(check(Choices::DIRECLAW).flags.slicing);
    assert!(check(Choices::METALCLAW).flags.slicing);
    assert!(check(Choices::DOUBLESHOCK).flags.punch);
    assert_eq!(check(Choices::DRAGONHAMMER).base_power, 100.0);
    assert!(check(Choices::FREEZEDRY).secondaries.is_none());
    assert_eq!(check(Choices::FROSTBREATH).accuracy, 100.0);
    assert_eq!(check(Choices::GROWTH).move_type, PokemonType::GRASS);
    assert_eq!(check(Choices::METALSOUND).accuracy, 100.0);
    assert_eq!(check(Choices::METEORASSAULT).base_power, 170.0);
    assert_eq!(check(Choices::SCREECH).accuracy, 100.0);
    assert_eq!(check(Choices::SLASH).base_power, 80.0);
    assert_eq!(check(Choices::STEELWING).accuracy, 100.0);

    let mut fd = battle();
    set_move(&mut fd, A, P0, Choices::FREEZEDRY);
    set_move_slot(&mut fd, A, P0, M1, Choices::SPLASH);
    let fd_out = simulate(
        &mut fd,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(fd_out.len(), 1);
    assert_eq!(
        apply(&fd, &fd_out[0]).side_two.pokemon[P0].status,
        PokemonStatus::NONE
    );
}

#[cfg(feature = "champions")]
#[test]
fn sheer_force_does_not_boost_freeze_dry_in_champions_doubles() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::FREEZEDRY);
    let hp_after = |state: &mut State| {
        let out = simulate(
            state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert_eq!(out.len(), 1);
        apply(state, &out[0]).side_two.pokemon[P0].hp
    };
    let plain = hp_after(&mut state);
    state.side_one.pokemon[P0].ability = Abilities::SHEERFORCE;
    assert_eq!(hp_after(&mut state), plain);
}

#[cfg(feature = "champions")]
#[test]
fn protean_growth_turns_grass_in_champions_doubles() {
    let mut state = battle();
    state.side_one.pokemon[P0].types = (PokemonType::WATER, PokemonType::TYPELESS);
    state.side_one.pokemon[P0].ability = Abilities::PROTEAN;
    set_move(&mut state, A, P0, Choices::GROWTH);
    for branch in simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false) {
        assert_eq!(
            apply(&state, &branch).side_one.pokemon[P0].types.0,
            PokemonType::GRASS
        );
    }
}

#[test]
fn sticky_hold_blocks_thief_and_magician_until_the_holder_faints() {
    for (attack, ability) in [
        (Choices::THIEF, Abilities::NONE),
        (Choices::TACKLE, Abilities::MAGICIAN),
    ] {
        if ability == Abilities::MAGICIAN && cfg!(any(feature = "gen4", feature = "gen5")) {
            continue;
        }
        for hp in [1, 200] {
            let mut state = battle();
            state.side_one.pokemon[P0].ability = ability;
            state.side_two.pokemon[P0].hp = hp;
            state.side_two.pokemon[P0].ability = Abilities::STICKYHOLD;
            state.side_two.pokemon[P0].item = Items::CHESTOBERRY;
            set_move(&mut state, A, P0, attack);

            let branches = simulate(
                &mut state,
                [action(SlotTarget::Foe(0)), PASS],
                [PASS, PASS],
                false,
            );
            assert_eq!(branches.len(), 1);
            let defender = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: B,
                current_item: Items::CHESTOBERRY,
                new_item: Items::NONE,
            });
            let attacker = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: A,
                current_item: Items::NONE,
                new_item: Items::CHESTOBERRY,
            });
            let expected = if hp != 1 || cfg!(feature = "gen4") {
                Vec::new()
            } else if attack == Choices::THIEF {
                vec![defender, attacker]
            } else {
                vec![attacker, defender]
            };
            let items = branches[0]
                .instruction_list
                .iter()
                .filter(|i| matches!(i, Instruction::ChangeItem(_)))
                .cloned()
                .collect::<Vec<_>>();
            assert_eq!(items, expected, "{attack:?} at {hp} HP");
            let result = apply(&state, &branches[0]);
            assert_eq!(result.side_two.pokemon[P0].hp == 0, hp == 1);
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
fn protean_weather_ball_uses_weather_type_and_stab_in_doubles() {
    use poke_engine::engine::state::Weather;
    use poke_engine::instruction::ChangeType;

    let winter = if cfg!(any(feature = "gen9", feature = "champions")) {
        Weather::SNOW
    } else {
        Weather::HAIL
    };
    for (weather, new_type) in [
        (winter, PokemonType::ICE),
        (Weather::RAIN, PokemonType::WATER),
        (Weather::NONE, PokemonType::NORMAL),
    ] {
        let mut state = battle();
        let old_types = (PokemonType::WATER, PokemonType::DARK);
        let new_types = (new_type, PokemonType::TYPELESS);
        state.side_one.pokemon[P0].id = PokemonName::GRENINJA;
        state.side_one.pokemon[P0].types = old_types;
        state.side_one.pokemon[P0].ability = Abilities::PROTEAN;
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;
        set_move(&mut state, A, P0, Choices::WEATHERBALL);
        let mut control = state.clone();
        control.side_one.pokemon[P0].ability = Abilities::NONE;
        control.side_one.pokemon[P0].types = new_types;
        let action = [action(SlotTarget::Foe(0)), PASS];

        let expected = simulate(&mut control, action, [PASS, PASS], false);
        let branches = simulate(&mut state, action, [PASS, PASS], false);
        assert_eq!(expected.len(), 1);
        assert_eq!(branches.len(), 1);
        assert_eq!(damage_to(&branches[0], B), damage_to(&expected[0], B));
        assert!(branches[0]
            .instruction_list
            .contains(&Instruction::ChangeType(ChangeType {
                side_ref: A,
                new_types,
                old_types
            })));
        assert_eq!(
            apply(&state, &branches[0]).side_one.pokemon[P0].types,
            new_types
        );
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
fn protean_and_libero_respect_judgment_plate_and_itemless_multi_attack_in_doubles() {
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
            let mut state = battle();
            let old_types = (PokemonType::WATER, PokemonType::DARK);
            let new_types = (new_type, PokemonType::TYPELESS);
            state.side_one.pokemon[P1].types = old_types;
            state.side_one.pokemon[P1].ability = ability;
            state.side_one.pokemon[P1].item = item;
            state.side_two.pokemon[P0].types = (PokemonType::GRASS, PokemonType::TYPELESS);
            if embargo {
                state
                    .side_one
                    .slot_b
                    .as_mut()
                    .unwrap()
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::EMBARGO);
            }
            set_move(&mut state, A, P1, attack);
            let mut control = state.clone();
            let attacker = &mut control.side_one.pokemon[P1];
            attacker.ability = Abilities::NONE;
            attacker.types = new_types;
            if embargo {
                attacker.item = Items::NONE;
            }
            let action = [PASS, action(SlotTarget::Foe(0))];

            let expected = simulate(&mut control, action, [PASS, PASS], false);
            let branches = simulate(&mut state, action, [PASS, PASS], false);
            assert_eq!(expected.len(), 1);
            assert_eq!(branches.len(), 1);
            assert!(!damage_to(&expected[0], B).is_empty());
            let mut effects = effects_without_swaps_and_faint_marks(&expected[0]);
            assert_eq!(effects[0], slot_0_move_pp(A));
            effects.splice(
                0..0,
                [
                    Instruction::ChangeType(ChangeType {
                        side_ref: A,
                        new_types,
                        old_types,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: PokemonVolatileStatus::TYPECHANGE,
                    }),
                ],
            );
            assert_eq!(
                effects_without_swaps_and_faint_marks(&branches[0]),
                effects,
                "{ability:?}: {attack:?} with {item:?}, Embargo {embargo}"
            );
            assert_eq!(
                apply(&state, &branches[0]).side_one.pokemon[P1].types,
                new_types
            );
        }
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn clangorous_soul_uses_thirty_three_percent_in_doubles() {
    use poke_engine::instruction::HealInstruction;

    for (hp, maxhp) in [(50, 150), (49, 150), (1, 1)] {
        let mut state = battle();
        state.side_one.pokemon[P0].hp = hp;
        state.side_one.pokemon[P0].maxhp = maxhp;
        set_move(&mut state, A, P0, Choices::CLANGOROUSSOUL);

        let branches = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
        assert_eq!(branches.len(), 1);
        let mut expected = vec![slot_0_move_pp(A)];
        if hp == 50 {
            expected.push(Instruction::Heal(HealInstruction {
                side_ref: A,
                heal_amount: -49,
            }));
            expected.extend(
                [
                    PokemonBoostableStat::Attack,
                    PokemonBoostableStat::Defense,
                    PokemonBoostableStat::SpecialAttack,
                    PokemonBoostableStat::SpecialDefense,
                    PokemonBoostableStat::Speed,
                ]
                .map(|stat| {
                    Instruction::Boost(BoostInstruction {
                        side_ref: A,
                        stat,
                        amount: 1,
                    })
                }),
            );
        }
        assert_eq!(
            effects_without_swaps_and_faint_marks(&branches[0]),
            expected
        );
        assert_eq!(
            apply(&state, &branches[0]).side_one.pokemon[P0].hp,
            if hp == 50 { 1 } else { hp }
        );
    }
}

#[cfg(feature = "champions")]
#[test]
fn partner_victory_star_raises_rock_slide_accuracy_in_champions_doubles() {
    let mut state = battle();
    state.side_one.pokemon[P1].ability = Abilities::VICTORYSTAR;
    set_move(&mut state, A, P0, Choices::ROCKSLIDE);
    for branch in simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false) {
        let foes = apply(&state, &branch).side_two;
        assert!(foes.pokemon[P0].hp < 200 && foes.pokemon[P1].hp < 200);
    }
}

#[test]
fn dragon_cheer_snapshots_type_and_passes_substitute() {
    use PokemonVolatileStatus as V;
    for (types, expected) in [
        (
            (PokemonType::NORMAL, PokemonType::TYPELESS),
            V::DRAGONCHEER1,
        ),
        ((PokemonType::FLYING, PokemonType::DRAGON), V::DRAGONCHEER2),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P1].types = types;
        state.side_one.slot_b.as_mut().unwrap().substitute_health = 50;
        state
            .side_one
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(V::SUBSTITUTE);
        set_move(&mut state, A, P0, Choices::DRAGONCHEER);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), PASS],
            [PASS, PASS],
            false,
        );
        let mut result = apply(&state, &out[0]);
        assert!(out[0].instruction_list.iter().any(|i| matches!(i,
            Instruction::ApplyVolatileStatus(v) if v.volatile_status == expected)));
        assert!(result
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&expected));
        result.side_one.pokemon[P1].types = (PokemonType::FIRE, PokemonType::TYPELESS);
        let encoded = result.serialize();
        let decoded = State::try_deserialize(&encoded).unwrap();
        assert_eq!(decoded.serialize(), encoded);
        assert!(decoded
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&expected));
        let again = simulate(
            &mut result,
            [action(SlotTarget::Own(1)), PASS],
            [PASS, PASS],
            false,
        );
        assert!(!again[0].instruction_list.iter().any(|i| matches!(i,
            Instruction::ApplyVolatileStatus(v) if matches!(v.volatile_status, V::DRAGONCHEER1 | V::DRAGONCHEER2))));
    }
}

#[test]
fn dragon_cheer_excludes_focus_energy() {
    use PokemonVolatileStatus as V;
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::DRAGONCHEER);
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(V::FOCUSENERGY);
    let out = simulate(
        &mut state,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    assert!(!out[0].instruction_list.iter().any(|i| matches!(i,
        Instruction::ApplyVolatileStatus(v) if matches!(v.volatile_status, V::DRAGONCHEER1 | V::DRAGONCHEER2))));
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .remove(&V::FOCUSENERGY);
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(V::DRAGONCHEER2);
    set_move(&mut state, A, P1, Choices::FOCUSENERGY);
    let out = simulate(
        &mut state,
        [PASS, action(SlotTarget::None)],
        [PASS, PASS],
        false,
    );
    assert!(!out[0].instruction_list.iter().any(|i| matches!(i,
        Instruction::ApplyVolatileStatus(v) if v.volatile_status == V::FOCUSENERGY)));
}

#[test]
fn dragon_cheer_crit_stages_affect_damage_branches() {
    use PokemonVolatileStatus as V;
    for (status, move_id, expected) in [
        (V::DRAGONCHEER1, Choices::TACKLE, 12.5),
        (V::DRAGONCHEER2, Choices::TACKLE, 50.0),
        (V::DRAGONCHEER1, Choices::SLASH, 50.0),
        (V::DRAGONCHEER2, Choices::SLASH, 100.0),
    ] {
        let mut state = battle();
        state.side_one.volatile_statuses.insert(status);
        set_move(&mut state, A, P0, move_id);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            true,
        );
        let mut hp: Vec<_> = out
            .iter()
            .map(|b| (apply(&state, b).side_two.pokemon[P0].hp, b.percentage))
            .collect();
        hp.sort_by_key(|v| v.0);
        let (critical_hp, chance) = hp[0];
        assert!(
            (chance - expected).abs() < 0.001,
            "{:?} {:?}: {:?}",
            status,
            move_id,
            out
        );
        if expected < 100.0 {
            assert!(hp.len() >= 2 && critical_hp < hp[1].0);
        } else {
            assert_eq!(hp.len(), 1);
            let mut ordinary = battle();
            set_move(&mut ordinary, A, P0, move_id);
            let normal = simulate(
                &mut ordinary,
                [action(SlotTarget::Foe(0)), PASS],
                [PASS, PASS],
                true,
            );
            assert!(normal
                .iter()
                .any(|b| apply(&ordinary, b).side_two.pokemon[P0].hp > critical_hp));
        }
    }
}

#[test]
fn dragon_cheer_baton_pass_retains_snapshot_only() {
    use PokemonVolatileStatus as V;
    for (baton, shed, retained) in [
        (true, false, true),
        (false, true, false),
        (false, false, false),
    ] {
        let mut state = battle();
        state.side_one.volatile_statuses.insert(V::DRAGONCHEER2);
        let before = format!("{state:?}");
        let mut instructions = Vec::new();
        state.remove_volatile_statuses_on_switch(&A, &mut instructions, baton, shed);
        assert_eq!(
            state.side_one.volatile_statuses.contains(&V::DRAGONCHEER2),
            retained
        );
        state.reverse_instructions(&instructions);
        assert_eq!(format!("{state:?}"), before);
    }
}

#[test]
fn dragon_cheer_and_focus_energy_in_the_same_turn_keep_the_first() {
    use PokemonVolatileStatus as V;
    for (cheer_speed, expected) in [(160, V::DRAGONCHEER1), (100, V::FOCUSENERGY)] {
        let mut state = battle();
        state.side_one.pokemon[P0].speed = cheer_speed;
        set_move(&mut state, A, P0, Choices::DRAGONCHEER);
        set_move(&mut state, A, P1, Choices::FOCUSENERGY);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), action(SlotTarget::None)],
            [PASS, PASS],
            false,
        );
        let result = apply(&state, &out[0]);
        result.validate().unwrap();
        let ally = result.side_one.slot_b.as_ref().unwrap();
        for status in [V::FOCUSENERGY, V::DRAGONCHEER1, V::DRAGONCHEER2] {
            assert_eq!(
                ally.volatile_statuses.contains(&status),
                status == expected,
                "{status:?} with speed {cheer_speed}"
            );
        }
    }
}

#[test]
fn dragon_cheer_uses_the_effective_type_of_a_terastallized_ally() {
    use PokemonType::{DRAGON, FIRE, NORMAL, STELLAR};
    use PokemonVolatileStatus as V;
    for (base_type, tera_type, expected) in [
        (NORMAL, DRAGON, V::DRAGONCHEER2),
        (DRAGON, DRAGON, V::DRAGONCHEER2),
        (DRAGON, FIRE, V::DRAGONCHEER1),
        (DRAGON, STELLAR, V::DRAGONCHEER2),
        (NORMAL, STELLAR, V::DRAGONCHEER1),
    ] {
        let mut state = battle();
        let ally = &mut state.side_one.pokemon[P1];
        ally.types = (base_type, PokemonType::TYPELESS);
        ally.base_types = ally.types;
        ally.tera_type = tera_type;
        ally.terastallized = true;
        set_move(&mut state, A, P0, Choices::DRAGONCHEER);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), PASS],
            [PASS, PASS],
            false,
        );
        let result = apply(&state, &out[0]);
        assert!(
            result
                .side_one
                .slot_b
                .as_ref()
                .unwrap()
                .volatile_statuses
                .contains(&expected),
            "{:?} with Tera {:?}",
            base_type,
            tera_type
        );
    }
}

#[cfg(feature = "terastallization")]
#[test]
fn dragon_cheer_reads_the_type_when_applied_and_keeps_it_after_terastallizing() {
    use PokemonVolatileStatus as V;
    for (held, expected) in [
        (None, V::DRAGONCHEER2),
        (Some(V::DRAGONCHEER1), V::DRAGONCHEER1),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P1].tera_type = PokemonType::DRAGON;
        if let Some(status) = held {
            let ally = state.side_one.slot_b.as_mut().unwrap();
            ally.volatile_statuses.insert(status);
        }
        set_move(&mut state, A, P0, Choices::DRAGONCHEER);
        set_move(&mut state, A, P1, Choices::SPLASH);
        let tera = SlotChoice {
            choice: MoveChoice::MoveTera(M0),
            target: SlotTarget::None,
        };
        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), tera],
            [PASS, PASS],
            false,
        );
        let result = apply(&state, &out[0]);
        assert!(result.side_one.pokemon[P1].terastallized);
        let ally = result.side_one.slot_b.as_ref().unwrap();
        for status in [V::DRAGONCHEER1, V::DRAGONCHEER2] {
            assert_eq!(
                ally.volatile_statuses.contains(&status),
                status == expected,
                "{status:?} holding {held:?}"
            );
        }
    }
}

#[test]
fn dragon_cheer_validation_rejects_overlapping_crit_volatiles() {
    use PokemonVolatileStatus as V;
    let crit_volatiles = [V::FOCUSENERGY, V::DRAGONCHEER1, V::DRAGONCHEER2];
    for slot in 0..2 {
        for first in crit_volatiles {
            for second in crit_volatiles {
                let mut state = battle();
                let side = &mut state.side_one;
                let statuses = if slot == 0 {
                    &mut side.volatile_statuses
                } else {
                    &mut side.slot_b.as_mut().unwrap().volatile_statuses
                };
                statuses.insert(first);
                statuses.insert(second);
                let text = state.serialize();
                let parsed = State::try_deserialize(&text);
                if first == second {
                    state.validate().unwrap();
                    assert_eq!(parsed.unwrap().serialize(), text);
                } else {
                    for error in [state.validate().unwrap_err(), parsed.unwrap_err()] {
                        assert!(
                            error.contains("Focus Energy and Dragon Cheer"),
                            "{:?} {:?}: {}",
                            first,
                            second,
                            error
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn dragon_cheer_crit_stages_follow_effective_abilities() {
    use Abilities::{
        BATTLEARMOR, MERCILESS, MOLDBREAKER, NEUTRALIZINGGAS, NONE, SHELLARMOR, SUPERLUCK,
    };
    use Choices::{FLOWERTRICK, TACKLE};
    use PokemonStatus::{NONE as HEALTHY, POISON, TOXIC};
    use PokemonVolatileStatus::{DRAGONCHEER1 as ONE, DRAGONCHEER2 as TWO};
    for (user, ally, target, target_status, cheer, move_id, expected) in [
        (NONE, NONE, SHELLARMOR, HEALTHY, TWO, TACKLE, 0.0),
        (NONE, NONE, BATTLEARMOR, HEALTHY, TWO, TACKLE, 0.0),
        (NONE, NONE, SHELLARMOR, HEALTHY, TWO, FLOWERTRICK, 0.0),
        (MOLDBREAKER, NONE, SHELLARMOR, HEALTHY, TWO, TACKLE, 50.0),
        (MOLDBREAKER, NONE, BATTLEARMOR, HEALTHY, TWO, TACKLE, 50.0),
        (
            NONE,
            NEUTRALIZINGGAS,
            BATTLEARMOR,
            HEALTHY,
            ONE,
            TACKLE,
            12.5,
        ),
        (SUPERLUCK, NONE, NONE, HEALTHY, ONE, TACKLE, 50.0),
        (SUPERLUCK, NONE, NONE, HEALTHY, TWO, TACKLE, 100.0),
        (SUPERLUCK, NEUTRALIZINGGAS, NONE, HEALTHY, ONE, TACKLE, 12.5),
        (MERCILESS, NONE, NONE, POISON, ONE, TACKLE, 100.0),
        (MERCILESS, NONE, NONE, TOXIC, ONE, TACKLE, 100.0),
        (MERCILESS, NONE, NONE, HEALTHY, ONE, TACKLE, 12.5),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P0].ability = user;
        state.side_one.pokemon[P1].ability = ally;
        state.side_two.pokemon[P0].ability = target;
        state.side_two.pokemon[P0].status = target_status;
        set_move(&mut state, A, P0, move_id);
        let outcomes = |state: &mut State| -> Vec<(i16, f32)> {
            simulate(
                state,
                [action(SlotTarget::Foe(0)), PASS],
                [PASS, PASS],
                true,
            )
            .iter()
            .map(|b| (apply(state, b).side_two.pokemon[P0].hp, b.percentage))
            .collect()
        };
        let ordinary_hp = outcomes(&mut state).iter().map(|(hp, _)| *hp).max();
        state.side_one.volatile_statuses.insert(cheer);
        let chance: f32 = outcomes(&mut state)
            .iter()
            .filter(|(hp, _)| Some(*hp) < ordinary_hp)
            .map(|(_, percentage)| percentage)
            .sum();
        assert!(
            (chance - expected).abs() < 0.001,
            "{:?} with {:?} against {:?} {:?}, {:?} {:?}: {}",
            user,
            ally,
            target,
            target_status,
            cheer,
            move_id,
            chance
        );
    }
}

#[test]
fn take_down_recoil_is_a_quarter_of_the_damage_in_doubles() {
    let mut state = battle();
    state.side_one.pokemon[P0].attack = 314;
    set_move(&mut state, A, P0, Choices::TAKEDOWN);

    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );

    assert_eq!(out.len(), 2);
    assert_eq!(out[1].percentage, 85.0);
    assert_eq!(
        out[1].instruction_list,
        vec![
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: B,
                damage_amount: 174,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: A,
                damage_amount: if cfg!(feature = "gen4") { 43 } else { 44 },
            }),
        ]
    );
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn blizzard_and_air_cutter_are_wind_moves_in_doubles() {
    for (attack, hit_chance, damage_amount) in [
        (Choices::BLIZZARD, 63.0, 34),
        (Choices::AIRCUTTER, 95.0, 19),
    ] {
        let mut state = battle();
        state.side_two.pokemon[P0].ability = Abilities::WINDRIDER;
        state.side_two.pokemon[P1].ability = Abilities::WINDPOWER;
        set_move(&mut state, A, P0, attack);

        let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);

        assert_eq!(out[1].percentage, hit_chance);
        assert_eq!(
            out[1].instruction_list,
            vec![
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref: A,
                    move_index: M0,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: B,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::SwapSlots(B),
                Instruction::Damage(DamageInstruction {
                    side_ref: B,
                    damage_amount,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: B,
                    volatile_status: PokemonVolatileStatus::CHARGE,
                }),
                Instruction::SwapSlots(B),
            ]
        );
    }
}

#[test]
fn fling_uses_the_held_item_damage_modifier_before_removal() {
    let damage = [Items::MAGNET, Items::BLACKGLASSES, Items::LIFEORB].map(|item| {
        let mut state = battle();
        state.side_one.pokemon[P0].item = item;
        set_move(&mut state, A, P0, Choices::FLING);
        let branches = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert_eq!(branches.len(), 1);
        let branch = &branches[0];
        let hit = branch.instruction_list.iter().position(|instruction| {
            matches!(instruction, Instruction::Damage(damage) if damage.side_ref == B)
        }).unwrap();
        let removal = branch.instruction_list.iter().position(|instruction| {
            matches!(instruction, Instruction::ChangeItem(change)
                if change.side_ref == A && change.current_item == item && change.new_item == Items::NONE)
        }).unwrap();
        assert!(hit < removal);
        let after = apply(&state, branch);
        let recoil = if cfg!(feature = "gen4") && item == Items::LIFEORB {
            20
        } else {
            0
        };
        assert_eq!(after.side_one.pokemon[P0].hp, 200 - recoil);
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
        200 - after.side_two.pokemon[P0].hp
    });
    assert!(
        damage[0] < damage[1] && damage[1] < damage[2],
        "{:?}",
        damage
    );
}

#[test]
fn fling_starts_unburden_after_the_hit() {
    let mut state = battle();
    state.side_one.pokemon[P0].ability = Abilities::UNBURDEN;
    state.side_one.pokemon[P0].item = Items::BLACKGLASSES;
    set_move(&mut state, A, P0, Choices::FLING);
    let branches = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(branches.len(), 1);
    let loss = Instruction::ChangeItem(ChangeItemInstruction {
        side_ref: A,
        current_item: Items::BLACKGLASSES,
        new_item: Items::NONE,
    });
    let unburden = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: A,
        volatile_status: PokemonVolatileStatus::UNBURDEN,
    });
    assert!(branches[0]
        .instruction_list
        .windows(2)
        .any(|pair| pair == [loss.clone(), unburden.clone()]));
    let after = apply(&state, &branches[0]);
    assert!(after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::UNBURDEN));
}

#[test]
fn fling_keeps_the_item_only_when_it_has_no_target() {
    for (ally_hp, ally_choice, item) in [
        (0, PASS, Items::LIFEORB),
        (200, SPREAD, Items::NONE),
        (200, PASS, Items::NONE),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P0].item = Items::LIFEORB;
        state.side_one.pokemon[P1].hp = ally_hp;
        set_move(&mut state, A, P0, Choices::FLING);
        set_move(&mut state, A, P1, Choices::PROTECT);

        let branches = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), ally_choice],
            [PASS, PASS],
            false,
        );

        for branch in &branches {
            assert_eq!(apply(&state, branch).side_one.pokemon[P0].item, item);
        }
    }
}

fn fling_results(state: &mut State, target: SlotTarget) -> Vec<State> {
    set_move(state, A, P0, Choices::FLING);
    simulate(state, [action(target), PASS], [PASS, PASS], false)
        .iter()
        .map(|branch| apply(state, branch))
        .collect()
}

#[test]
fn flung_shell_bell_does_not_heal_the_user() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::SHELLBELL;
    state.side_one.pokemon[P0].hp = 100;

    for after in fling_results(&mut state, SlotTarget::Foe(0)) {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_one.pokemon[P0].hp, 100);
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    }
}

#[test]
fn flung_life_orb_does_not_recoil_against_a_substitute() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::LIFEORB;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 100;

    for after in fling_results(&mut state, SlotTarget::Foe(0)) {
        assert!(after.side_two.substitute_health < 100);
        assert_eq!(after.side_one.pokemon[P0].hp, 200);
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    }
}

#[test]
fn fling_consumes_the_item_when_accuracy_misses() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::IRONBALL;
    state.side_one.accuracy_boost = -6;

    let results = fling_results(&mut state, SlotTarget::Foe(0));
    assert!(results
        .iter()
        .any(|after| after.side_two.pokemon[P0].hp == 200));
    for after in results {
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    }
}

#[test]
fn fling_consumes_the_item_when_destiny_bond_faints_the_user() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::IRONBALL;
    state.side_two.pokemon[P0].hp = 20;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DESTINYBOND);

    for after in fling_results(&mut state, SlotTarget::Foe(0)) {
        assert_eq!(after.side_one.pokemon[P0].hp, 0);
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn fling_keeps_the_item_when_gulp_missile_faints_the_user() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::IRONBALL;
    state.side_one.pokemon[P0].hp = 5;
    state.side_two.pokemon[P0].id = PokemonName::CRAMORANTGULPING;
    state.side_two.pokemon[P0].ability = Abilities::GULPMISSILE;

    for after in fling_results(&mut state, SlotTarget::Foe(0)) {
        assert_eq!(after.side_one.pokemon[P0].hp, 0);
        assert_eq!(after.side_one.pokemon[P0].item, Items::IRONBALL);
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn fling_at_a_commanding_ally_keeps_the_item_only_in_champions() {
    let mut state = battle();
    state.side_one.pokemon[P0].item = Items::IRONBALL;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::COMMANDING);
    let item = if cfg!(feature = "champions") {
        Items::IRONBALL
    } else {
        Items::NONE
    };

    for after in fling_results(&mut state, SlotTarget::Own(1)) {
        assert_eq!(after.side_one.pokemon[P1].hp, 200);
        assert_eq!(after.side_one.pokemon[P0].item, item);
    }
}

#[test]
fn stench_and_toxic_chain_ignore_status_moves() {
    for ability in [Abilities::STENCH, Abilities::TOXICCHAIN] {
        for move_id in [
            Choices::GROWL,
            Choices::SPLASH,
            Choices::SWORDSDANCE,
            Choices::SUNNYDAY,
            Choices::PROTECT,
        ] {
            let mut without_ability = battle();
            set_move(&mut without_ability, A, P0, move_id);
            let mut state = without_ability.clone();
            state.side_one.pokemon[P0].ability = ability;

            let expected = simulate(&mut without_ability, [SPREAD, PASS], [PASS, PASS], false);

            assert_eq!(
                simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false),
                expected,
                "{:?}",
                move_id
            );
        }
    }
}

#[test]
fn status_and_absorbed_moves_do_not_activate_damage_reactions_in_doubles() {
    for (move_id, target, ability, item) in [
        (
            Choices::GROWL,
            SlotTarget::None,
            Abilities::SPICYSPRAY,
            Items::NONE,
        ),
        (
            Choices::TAUNT,
            SlotTarget::Foe(1),
            Abilities::JUSTIFIED,
            Items::NONE,
        ),
        (
            Choices::RAINDANCE,
            SlotTarget::None,
            Abilities::WATERCOMPACTION,
            Items::NONE,
        ),
        (
            Choices::THUNDERWAVE,
            SlotTarget::Foe(1),
            Abilities::NONE,
            Items::CELLBATTERY,
        ),
        (
            Choices::THUNDERBOLT,
            SlotTarget::Foe(1),
            Abilities::VOLTABSORB,
            Items::CELLBATTERY,
        ),
    ] {
        let mut without_reaction = battle();
        set_move(&mut without_reaction, A, P0, move_id);
        let mut state = without_reaction.clone();
        state.side_two.pokemon[P1].ability = ability;
        state.side_two.pokemon[P1].item = item;
        let ability_without_reaction = if item == Items::NONE {
            Abilities::NONE
        } else {
            ability
        };
        without_reaction.side_two.pokemon[P1].ability = ability_without_reaction;
        let actions = [action(target), PASS];

        let expected = simulate(&mut without_reaction, actions, [PASS, PASS], false);

        assert_eq!(
            simulate(&mut state, actions, [PASS, PASS], false),
            expected,
            "{:?}",
            move_id
        );
    }
}

#[test]
fn stench_ignores_status_moves_aimed_at_the_ally() {
    for move_id in [Choices::HEALPULSE, Choices::AFTERYOU] {
        let mut without_ability = battle();
        set_move(&mut without_ability, A, P0, move_id);
        set_move(&mut without_ability, A, P1, Choices::TACKLE);
        without_ability.side_one.pokemon[P1].hp = 100;
        let mut state = without_ability.clone();
        state.side_one.pokemon[P0].ability = Abilities::STENCH;
        let actions = [action(SlotTarget::Own(1)), action(SlotTarget::Foe(0))];

        let expected = simulate(&mut without_ability, actions, [PASS, PASS], false);

        assert_eq!(simulate(&mut state, actions, [PASS, PASS], false), expected);
    }
}

#[test]
fn stench_and_toxic_chain_ignore_failed_first_turn_moves() {
    for move_id in [Choices::FAKEOUT, Choices::FIRSTIMPRESSION] {
        for ability in [Abilities::STENCH, Abilities::TOXICCHAIN] {
            let mut without_ability = battle();
            set_move(&mut without_ability, A, P0, move_id);
            set_move(&mut without_ability, B, P0, Choices::TACKLE);
            without_ability.side_one.last_used_move = LastUsedMove::Move(M0);
            let mut state = without_ability.clone();
            state.side_one.pokemon[P0].ability = ability;
            let actions = [action(SlotTarget::Foe(0)), PASS];

            let expected = simulate(&mut without_ability, actions, actions, false);

            assert_eq!(simulate(&mut state, actions, actions, false), expected);
        }
    }
}

#[test]
fn damaging_spread_hits_still_activate_damage_reactions() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SURF);
    state.side_two.pokemon[P0].ability = Abilities::WATERCOMPACTION;
    state.side_two.pokemon[P1].item = Items::ABSORBBULB;

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);

    assert_eq!(out.len(), 1);
    let after = apply(&state, &out[0]);
    assert_eq!(after.side_two.defense_boost, 2);
    let holder = after.side_two.slot_b.as_ref().unwrap();
    assert_eq!(holder.special_attack_boost, 1);
    assert_eq!(after.side_two.pokemon[P1].item, Items::NONE);
}

#[test]
fn sheer_force_leaves_status_moves_unchanged_in_doubles() {
    let instructions = |ability: Abilities, move_id: Choices| {
        let mut state = battle();
        set_move(&mut state, A, P0, move_id);
        set_move(&mut state, A, P1, Choices::SPLASH);
        state.use_last_used_move = true;
        state.side_two.last_used_move = LastUsedMove::Move(M0);
        state.side_one.pokemon[P0].ability = ability;
        state.side_one.pokemon[P0].types.0 = PokemonType::GHOST;
        state.side_one.pokemon[P0].hp = 120;
        let target = match move_target_category(move_id) {
            MoveTargetCategory::Normal
            | MoveTargetCategory::AdjacentFoe
            | MoveTargetCategory::Any => SlotTarget::Foe(0),
            MoveTargetCategory::AdjacentAlly | MoveTargetCategory::AdjacentAllyOrSelf => {
                SlotTarget::Own(1)
            }
            _ => SlotTarget::None,
        };
        generate_instructions_from_side_actions(
            &mut state,
            &[action(target), SPREAD],
            &[PASS, PASS],
            false,
        )
    };

    let mut changed = Vec::new();
    for (&move_id, choice) in MOVES.iter() {
        let copies_user_ability = matches!(
            move_id,
            Choices::TRANSFORM
                | Choices::ENTRAINMENT
                | Choices::SKILLSWAP
                | Choices::ROLEPLAY
                | Choices::DOODLE
        );
        if choice.category != MoveCategory::Status || copies_user_ability {
            continue;
        }
        if instructions(Abilities::NONE, move_id) != instructions(Abilities::SHEERFORCE, move_id) {
            changed.push(move_id);
        }
    }
    assert_eq!(changed, Vec::<Choices>::new());
    assert!(instructions(Abilities::SHEERFORCE, Choices::HELPINGHAND)[0]
        .instruction_list
        .iter()
        .any(|instruction| matches!(
            instruction,
            Instruction::ApplyVolatileStatus(effect)
                if effect.volatile_status == PokemonVolatileStatus::HELPINGHAND
        )));
}

#[test]
fn sheer_force_attacks_with_secondaries_pay_no_life_orb_recoil_in_doubles() {
    for move_id in [Choices::DIRECLAW, Choices::THROATCHOP] {
        let mut state = battle();
        set_move(&mut state, A, P0, move_id);
        state.side_one.pokemon[P0].ability = Abilities::SHEERFORCE;
        state.side_one.pokemon[P0].item = Items::LIFEORB;

        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );

        assert_eq!(out.len(), 1, "{move_id:?}");
        let after = apply(&state, &out[0]);
        assert_eq!(after.side_one.pokemon[P0].hp, 200, "{move_id:?}");
        assert!(after.side_two.pokemon[P0].hp < 200, "{:?}", move_id);
        assert_eq!(after.side_two.pokemon[P0].status, PokemonStatus::NONE);
        assert!(!after
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::THROATCHOP));
    }
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn glaive_rush_exposes_only_its_slot_to_both_foes_and_the_ally() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::GLAIVERUSH);
    set_move(&mut state, A, P1, Choices::MEGAHORN);
    set_move(&mut state, B, P0, Choices::PRECIPICEBLADES);
    set_move(&mut state, B, P1, Choices::MEGAHORN);
    state.side_one.pokemon[P0].maxhp = 999;
    state.side_one.pokemon[P0].hp = 999;

    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), action(SlotTarget::Own(0))],
        [SPREAD, action(SlotTarget::Foe(0))],
        false,
    );

    assert_eq!(out.len(), 2);
    for branch in out {
        let after = apply(&state, &branch);
        let ally_hp = after.side_one.pokemon[P1].hp;
        assert_eq!(after.side_one.pokemon[P0].hp, 999 - 99 - 74 - 99);
        assert_eq!(after.side_two.pokemon[P0].hp, 151);
        assert!(after
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH));
        let chance = if ally_hp == 200 { 15.0 } else { 85.0 };
        assert!((branch.percentage - chance).abs() < 0.001, "{}", ally_hp);
        assert!(ally_hp == 200 || ally_hp == 163, "{}", ally_hp);
    }
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn glaive_rush_exposure_lasts_until_its_slot_acts() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SPLASH);
    set_move(&mut state, B, P0, Choices::MEGAHORN);
    set_move(&mut state, B, P1, Choices::MEGAHORN);
    state.side_two.pokemon[P0].speed = 180;
    state.side_one.pokemon[P0].maxhp = 999;
    state.side_one.pokemon[P0].hp = 999;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GLAIVERUSH);

    let out = simulate(
        &mut state,
        [action(SlotTarget::None), PASS],
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(0))],
        false,
    );

    assert_eq!(out.len(), 2);
    for branch in out {
        let pp = |side_ref| {
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref,
                move_index: M0,
                amount: 1,
            })
        };
        let damage = |damage_amount| {
            Instruction::Damage(DamageInstruction {
                side_ref: A,
                damage_amount,
            })
        };
        let mut expected = vec![
            pp(B),
            damage(99),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: A,
                volatile_status: PokemonVolatileStatus::GLAIVERUSH,
            }),
            pp(A),
            pp(B),
        ];
        if branch.percentage > 50.0 {
            expected.push(damage(49));
        }
        let effects: Vec<_> = branch
            .instruction_list
            .into_iter()
            .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
            .collect();
        assert_eq!(effects, expected, "{}", branch.percentage);
    }
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn glaive_rush_exposure_needs_a_hit_and_ends_on_a_lost_action_but_not_on_a_pass() {
    let mut protected = battle();
    set_move(&mut protected, A, P0, Choices::GLAIVERUSH);
    set_move(&mut protected, B, P0, Choices::PROTECT);
    let out = simulate(
        &mut protected,
        [action(SlotTarget::Foe(0)), PASS],
        [SPREAD, PASS],
        false,
    );
    for branch in &out {
        assert!(!apply(&protected, branch)
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH));
    }

    let mut ally = battle();
    set_move(&mut ally, A, P0, Choices::GLAIVERUSH);
    let out = simulate(
        &mut ally,
        [action(SlotTarget::Own(1)), PASS],
        [PASS, PASS],
        false,
    );
    for branch in &out {
        assert!(apply(&ally, branch)
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH));
    }

    let remove = |volatile_status| {
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: A,
            volatile_status,
        })
    };
    let mut exposed = battle();
    set_move(&mut exposed, A, P0, Choices::TACKLE);
    exposed
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GLAIVERUSH);
    let tackle = action(SlotTarget::Foe(0));
    for (volatile_status, choice, expected) in [
        (
            PokemonVolatileStatus::TRUANT,
            tackle,
            vec![
                remove(PokemonVolatileStatus::GLAIVERUSH),
                remove(PokemonVolatileStatus::TRUANT),
            ],
        ),
        (
            PokemonVolatileStatus::MUSTRECHARGE,
            PASS,
            vec![
                remove(PokemonVolatileStatus::GLAIVERUSH),
                remove(PokemonVolatileStatus::MUSTRECHARGE),
            ],
        ),
        (PokemonVolatileStatus::FOCUSENERGY, PASS, Vec::new()),
    ] {
        let mut state = exposed.clone();
        state.side_one.volatile_statuses.insert(volatile_status);

        let out = simulate(&mut state, [choice, PASS], [PASS, PASS], false);

        assert_eq!(out.len(), 1, "{volatile_status:?}");
        assert_eq!(out[0].instruction_list, expected, "{volatile_status:?}");
    }
}

fn disguised_foe(state: &mut State, id: PokemonName, ability: Abilities) {
    let foe = &mut state.side_two.pokemon[P0];
    foe.id = id;
    foe.ability = ability;
}

fn disguise_cost() -> i16 {
    if cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    )) {
        25
    } else {
        0
    }
}

fn foe_hit_by(state: &mut State, attack: Choices) -> Vec<StateInstructions> {
    set_move(state, A, P0, attack);
    simulate(
        state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    )
}

fn likeliest(branches: &[StateInstructions]) -> &StateInstructions {
    branches
        .iter()
        .max_by(|a, b| a.percentage.total_cmp(&b.percentage))
        .unwrap()
}

#[test]
fn spread_move_applies_its_effect_to_a_disguised_mimikyu() {
    let mut state = battle();
    disguised_foe(&mut state, PokemonName::MIMIKYU, Abilities::DISGUISE);
    set_move(&mut state, A, P0, Choices::ICYWIND);

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, likeliest(&out));

    assert_eq!(after.side_two.pokemon[P0].id, PokemonName::MIMIKYUBUSTED);
    assert_eq!(after.side_two.pokemon[P0].hp, 200 - disguise_cost());
    assert_eq!(after.side_two.speed_boost, -1);
    assert!(after.side_two.pokemon[P1].hp < 200);
    assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, -1);
}

#[test]
fn blocked_hit_pops_the_balloon_removes_items_and_pivots_in_doubles() {
    for (id, ability) in [
        (PokemonName::MIMIKYU, Abilities::DISGUISE),
        (PokemonName::EISCUE, Abilities::ICEFACE),
    ] {
        let broken = if id == PokemonName::EISCUE {
            PokemonName::EISCUENOICE
        } else {
            PokemonName::MIMIKYUBUSTED
        };
        let cost = if id == PokemonName::EISCUE {
            0
        } else {
            disguise_cost()
        };
        for (attack, item) in [
            (Choices::TACKLE, Items::AIRBALLOON),
            (Choices::KNOCKOFF, Items::LEFTOVERS),
        ] {
            let mut state = battle();
            disguised_foe(&mut state, id, ability);
            state.side_two.pokemon[P0].item = item;

            let out = foe_hit_by(&mut state, attack);
            let after = apply(&state, &out[0]);

            assert_eq!(out.len(), 1, "{attack:?} {ability:?}");
            let foe = &after.side_two.pokemon[P0];
            assert_eq!(foe.id, broken, "{attack:?} {ability:?}");
            assert_eq!(foe.hp, 200 - cost, "{attack:?} {ability:?}");
            assert_eq!(foe.item, Items::NONE, "{attack:?} {ability:?}");
        }

        if id == PokemonName::MIMIKYU {
            let mut state = battle();
            disguised_foe(&mut state, id, ability);
            state.side_two.pokemon[P0].item = Items::AIRBALLOON;

            for branch in &foe_hit_by(&mut state, Choices::WATERPULSE) {
                let after = apply(&state, branch);
                assert_eq!(after.side_two.pokemon[P0].id, broken);
                assert_eq!(after.side_two.pokemon[P0].item, Items::NONE);
            }
        }

        let mut state = battle();
        disguised_foe(&mut state, id, ability);
        state.side_one.pokemon[P2].hp = 200;
        state.side_one.pokemon[P2].maxhp = 200;

        let out = foe_hit_by(&mut state, Choices::UTURN);
        let after = apply(&state, &out[0]);

        assert_eq!(after.side_two.pokemon[P0].id, broken, "{ability:?}");
        assert_eq!(after.side_two.pokemon[P0].hp, 200 - cost, "{ability:?}");
        assert!(after.side_one.force_switch, "{:?}", ability);
    }
}

#[test]
fn fixed_damage_and_counter_are_blocked_by_disguise_in_doubles() {
    let mut state = battle();
    disguised_foe(&mut state, PokemonName::MIMIKYU, Abilities::DISGUISE);
    state.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::FAIRY);

    let out = foe_hit_by(&mut state, Choices::NIGHTSHADE);
    let after = apply(&state, &out[0]);

    assert_eq!(after.side_two.pokemon[P0].id, PokemonName::MIMIKYUBUSTED);
    assert_eq!(after.side_two.pokemon[P0].hp, 200 - disguise_cost());

    let mut state = battle();
    disguised_foe(&mut state, PokemonName::MIMIKYU, Abilities::DISGUISE);
    state.side_two.pokemon[P0].speed = 200;
    set_move(&mut state, A, P0, Choices::COUNTER);
    set_move(&mut state, B, P0, Choices::TACKLE);

    let out = simulate(
        &mut state,
        [action(SlotTarget::None), PASS],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    let after = apply(&state, &out[0]);

    assert!(after.side_one.pokemon[P0].hp < 200);
    assert_eq!(after.side_two.pokemon[P0].id, PokemonName::MIMIKYUBUSTED);
    assert_eq!(after.side_two.pokemon[P0].hp, 200 - disguise_cost());
}

#[test]
fn immune_moves_leave_disguise_intact_in_doubles() {
    for attack in [Choices::BODYSLAM, Choices::CLOSECOMBAT, Choices::DRAGONCLAW] {
        let mut state = battle();
        disguised_foe(&mut state, PokemonName::MIMIKYU, Abilities::DISGUISE);
        state.side_two.pokemon[P0].types = (PokemonType::GHOST, PokemonType::FAIRY);

        let out = foe_hit_by(&mut state, attack);
        let after = apply(&state, &out[0]);

        assert_eq!(out.len(), 1, "{attack:?}");
        assert_eq!(
            after.side_two.pokemon[P0].id,
            PokemonName::MIMIKYU,
            "{attack:?}"
        );
        assert_eq!(after.side_two.pokemon[P0].hp, 200, "{attack:?}");
    }
}

#[test]
fn ally_damage_is_blocked_by_disguise() {
    let mut state = battle();
    let partner = &mut state.side_one.pokemon[P1];
    partner.id = PokemonName::MIMIKYU;
    partner.ability = Abilities::DISGUISE;
    set_move(&mut state, A, P0, Choices::EARTHQUAKE);

    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, likeliest(&out));

    assert_eq!(after.side_one.pokemon[P1].id, PokemonName::MIMIKYUBUSTED);
    assert_eq!(after.side_one.pokemon[P1].hp, 200 - disguise_cost());
    assert!(after.side_two.pokemon[P0].hp < 200);
}

#[test]
fn substitute_takes_the_hit_for_disguise_and_ice_face_in_doubles() {
    for (id, ability) in [
        (PokemonName::MIMIKYU, Abilities::DISGUISE),
        (PokemonName::EISCUE, Abilities::ICEFACE),
    ] {
        let mut state = battle();
        disguised_foe(&mut state, id, ability);
        state.side_two.substitute_health = 100;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);

        let out = foe_hit_by(&mut state, Choices::TACKLE);
        let after = apply(&state, &out[0]);

        assert_eq!(after.side_two.pokemon[P0].id, id, "{ability:?}");
        assert_eq!(after.side_two.pokemon[P0].hp, 200, "{ability:?}");
        assert!(after.side_two.substitute_health < 100, "{:?}", ability);
    }
}

#[test]
fn later_hits_damage_the_broken_forme_in_doubles() {
    let mut state = battle();
    disguised_foe(&mut state, PokemonName::EISCUE, Abilities::ICEFACE);

    let out = foe_hit_by(&mut state, Choices::DUALWINGBEAT);
    let blocked = apply(&state, likeliest(&out));
    let second_hit = 200 - blocked.side_two.pokemon[P0].hp;
    assert_eq!(blocked.side_two.pokemon[P0].id, PokemonName::EISCUENOICE);

    let mut noice = state.clone();
    noice.side_two.pokemon[P0] = blocked.side_two.pokemon[P0].clone();
    noice.side_two.pokemon[P0].hp = 200;
    let out = foe_hit_by(&mut noice, Choices::DUALWINGBEAT);
    let both_hits = 200 - apply(&noice, likeliest(&out)).side_two.pokemon[P0].hp;

    assert_eq!(2 * second_hit, both_hits);
}

#[test]
fn beat_up_only_loses_its_first_hit_on_the_disguise() {
    let mut state = battle();
    disguised_foe(&mut state, PokemonName::MIMIKYU, Abilities::DISGUISE);
    state.side_one.pokemon[P2].hp = 200;
    state.side_one.pokemon[P2].maxhp = 200;

    let out = foe_hit_by(&mut state, Choices::BEATUP);
    let losses = damage_to(&out[0], B);

    if disguise_cost() > 0 {
        assert_eq!(losses.len(), 3);
        assert_eq!(losses[0], disguise_cost());
    } else {
        assert_eq!(losses.len(), 2);
    }
    assert_eq!(
        apply(&state, &out[0]).side_two.pokemon[P0].id,
        PokemonName::MIMIKYUBUSTED
    );
}

fn final_gambit_state(user: SideReference, target_hp: i16) -> State {
    let mut state = battle();
    for side in [A, B] {
        state.get_side(&side).pokemon[P1].hp = 0;
    }
    set_move(&mut state, user, P0, Choices::FINALGAMBIT);
    state.get_side(&user.get_other_side()).pokemon[P0].hp = target_hp;
    state
}

fn final_gambit_turn(
    state: &mut State,
    user: SideReference,
    user_action: SlotChoice,
    reply: SlotChoice,
) -> Vec<StateInstructions> {
    let attack = [user_action, PASS];
    let answer = [reply, PASS];
    if user == A {
        simulate(state, attack, answer, false)
    } else {
        simulate(state, answer, attack, false)
    }
}

fn target_side_wins(user: SideReference) -> f32 {
    if user == A || cfg!(feature = "gen4") {
        -1.0
    } else {
        1.0
    }
}

#[test]
fn final_gambit_lets_the_target_side_win_a_double_knockout() {
    let attack = action(SlotTarget::Foe(0));
    for user in [A, B] {
        let target = user.get_other_side();
        let mut state = final_gambit_state(user, 1);
        let out = final_gambit_turn(&mut state, user, attack, PASS);
        assert_eq!(out.len(), 1);
        let damaged_side = |side_ref, damage_amount| {
            Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount,
            })
        };
        let last_faint = |side_ref, amount| {
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref,
                side_condition: PokemonSideCondition::LastFaint,
                amount,
            })
        };
        let mut expected = vec![
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: user,
                move_index: M0,
                amount: 1,
            }),
            damaged_side(target, 1),
            damaged_side(user, 200),
        ];
        if !cfg!(feature = "gen4") {
            expected.extend([
                last_faint(user, 1),
                last_faint(user, -1),
                last_faint(target, 1),
            ]);
        }
        assert_eq!(out[0].instruction_list, expected);
        assert_eq!(
            apply(&state, &out[0]).battle_is_over(),
            target_side_wins(user)
        );

        state.get_side(&user).pokemon[P0].speed = 1;
        state.get_side(&user).pokemon[P0].status = PokemonStatus::SLEEP;
        state.get_side(&user).pokemon[P0].rest_turns = 3;
        state.get_side(&user).pokemon[P0].replace_move(M0, Choices::SLEEPTALK);
        state.get_side(&user).pokemon[P0].replace_move(PokemonMoveIndex::M1, Choices::FINALGAMBIT);
        let out = final_gambit_turn(&mut state, user, action(SlotTarget::None), PASS);
        assert!(!out.is_empty());
        for branch in out {
            let after = apply(&state, &branch);
            assert_eq!(after.get_side_immutable(&user).pokemon[P0].hp, 0);
            assert_eq!(after.battle_is_over(), target_side_wins(user), "Sleep Talk");
        }

        let mut state = final_gambit_state(user, 1);
        set_move(&mut state, target, P0, Choices::INSTRUCT);
        state.get_side(&user).last_used_move = LastUsedMove::Move(M0);
        let out = final_gambit_turn(&mut state, user, PASS, action(SlotTarget::Foe(0)));
        assert!(!out.is_empty());
        for branch in out {
            let after = apply(&state, &branch);
            assert_eq!(after.get_side_immutable(&user).pokemon[P0].hp, 0);
            assert_eq!(after.battle_is_over(), target_side_wins(user), "Instruct");
        }
    }
}

#[test]
fn final_gambit_keeps_other_results_and_needs_to_connect() {
    let attack = action(SlotTarget::Foe(0));
    for user in [A, B] {
        let target = user.get_other_side();
        let user_side_wins = if user == A { 1.0 } else { -1.0 };

        let mut state = final_gambit_state(user, 200);
        state.get_side(&user).pokemon[P0].hp = 100;
        let out = final_gambit_turn(&mut state, user, attack, PASS);
        let after = apply(&state, &out[0]);
        assert_eq!(after.get_side_immutable(&target).pokemon[P0].hp, 100);
        assert_eq!(after.battle_is_over(), -user_side_wins);

        let mut state = final_gambit_state(user, 1);
        state.get_side(&user).pokemon[P1].hp = 100;
        let out = final_gambit_turn(&mut state, user, attack, PASS);
        assert_eq!(apply(&state, &out[0]).battle_is_over(), user_side_wins);

        let mut state = final_gambit_state(user, 1);
        state.get_side(&target).pokemon[P1].hp = 100;
        let out = final_gambit_turn(&mut state, user, attack, PASS);
        assert_eq!(apply(&state, &out[0]).battle_is_over(), -user_side_wins);

        let mut state = final_gambit_state(user, 1);
        set_move(&mut state, target, P0, Choices::PROTECT);
        let out = final_gambit_turn(&mut state, user, attack, action(SlotTarget::None));
        for branch in out {
            let after = apply(&state, &branch);
            assert_eq!(after.get_side_immutable(&user).pokemon[P0].hp, 200);
            assert_eq!(after.battle_is_over(), 0.0);
        }

        let mut state = final_gambit_state(user, 1);
        state.get_side(&user).accuracy_boost = -1;
        let out = final_gambit_turn(&mut state, user, attack, PASS);
        assert_eq!(out.len(), 2);
        let mut misses = 0;
        for branch in out {
            let after = apply(&state, &branch);
            if after.get_side_immutable(&user).pokemon[P0].hp == 0 {
                assert_eq!(after.battle_is_over(), target_side_wins(user));
            } else {
                misses += 1;
                assert_eq!(after.get_side_immutable(&user).pokemon[P0].hp, 200);
                assert_eq!(after.battle_is_over(), 0.0);
            }
        }
        assert_eq!(misses, 1);
    }
}

fn behind_substitute(attack: Choices) -> State {
    let mut state = battle();
    set_move(&mut state, A, P0, attack);
    set_move(&mut state, B, P0, Choices::SPLASH);
    state.side_one.pokemon[P0].ability = Abilities::NOGUARD;
    state.side_two.last_used_move = LastUsedMove::Move(M0);
    state.side_two.substitute_health = 50;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state
}

fn without_substitute(state: &State) -> State {
    let mut unprotected = state.clone();
    unprotected.side_two.substitute_health = 0;
    unprotected
        .side_two
        .volatile_statuses
        .remove(&PokemonVolatileStatus::SUBSTITUTE);
    unprotected
}

fn foe_branches(state: &mut State) -> Vec<Vec<Instruction>> {
    simulate(
        state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    )
    .into_iter()
    .map(|branch| {
        branch
            .instruction_list
            .into_iter()
            .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
            .collect()
    })
    .collect()
}

fn foe_effects(state: &mut State) -> Vec<Instruction> {
    let mut branches = foe_branches(state);
    assert_eq!(branches.len(), 1);
    branches.remove(0)
}

fn foe_volatile(volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: B,
        volatile_status,
    })
}

#[test]
fn bypass_substitute_status_moves_act_on_a_substituted_foe() {
    use PokemonVolatileStatus as V;

    for (attack, effect) in [
        (Choices::TAUNT, foe_volatile(V::TAUNT)),
        (Choices::TORMENT, foe_volatile(V::TORMENT)),
        (Choices::ENCORE, foe_volatile(V::ENCORE)),
        (Choices::DISABLE, foe_volatile(V::DISABLE)),
        (Choices::ATTRACT, foe_volatile(V::ATTRACT)),
        (Choices::FORESIGHT, foe_volatile(V::FORESIGHT)),
        (Choices::ODORSLEUTH, foe_volatile(V::FORESIGHT)),
        (Choices::MIRACLEEYE, foe_volatile(V::MIRACLEEYE)),
        (Choices::POWDER, foe_volatile(V::POWDER)),
        (
            Choices::PLAYNICE,
            Instruction::Boost(BoostInstruction {
                side_ref: B,
                stat: PokemonBoostableStat::Attack,
                amount: -1,
            }),
        ),
        (
            Choices::DEFOG,
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: B,
                side_condition: PokemonSideCondition::Reflect,
                amount: -3,
            }),
        ),
    ] {
        let mut state = behind_substitute(attack);
        state.side_two.side_conditions.reflect = 3;

        let branches = foe_branches(&mut state);

        assert!(
            branches.iter().all(|branch| branch.contains(&effect)),
            "{attack:?} {branches:?}"
        );
        assert_eq!(
            branches,
            foe_branches(&mut without_substitute(&state)),
            "{attack:?}"
        );
    }
}

#[test]
fn whirlwind_drags_a_substituted_foe_out() {
    let mut state = behind_substitute(Choices::WHIRLWIND);
    state.side_two.pokemon[P2].hp = 200;
    state.side_two.pokemon[P2].maxhp = 200;

    let effects = foe_effects(&mut state);

    assert_eq!(
        effects,
        vec![
            slot_0_move_pp(A),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: B,
                previous_index: P0,
                next_index: P2,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
        ]
    );
}

#[test]
fn status_moves_without_the_bypass_flag_stop_at_a_substitute() {
    for attack in [Choices::YAWN, Choices::THUNDERWAVE, Choices::TRICK] {
        let mut state = behind_substitute(attack);
        state.side_two.pokemon[P0].item = Items::CHOICESCARF;

        assert_eq!(
            foe_effects(&mut state),
            vec![slot_0_move_pp(A)],
            "{attack:?}"
        );
        assert!(
            foe_effects(&mut without_substitute(&state)).len() > 1,
            "{attack:?}"
        );
    }
}

#[test]
fn sound_status_moves_pass_a_substitute_from_gen6() {
    let mut state = behind_substitute(Choices::SCREECH);
    let mut expected = vec![slot_0_move_pp(A)];
    if !cfg!(any(feature = "gen4", feature = "gen5")) {
        expected.push(Instruction::Boost(BoostInstruction {
            side_ref: B,
            stat: PokemonBoostableStat::Defense,
            amount: -2,
        }));
    }

    assert_eq!(foe_effects(&mut state), expected);
}

#[test]
fn ghost_curse_passes_a_substitute_from_gen5() {
    let mut state = behind_substitute(Choices::CURSE);
    state.side_one.pokemon[P0].types = (PokemonType::GHOST, PokemonType::TYPELESS);

    let effects = foe_effects(&mut state);

    if cfg!(feature = "gen4") {
        assert_eq!(effects, vec![slot_0_move_pp(A)]);
    } else {
        assert!(effects.contains(&foe_volatile(PokemonVolatileStatus::CURSE)));
        assert_eq!(effects, foe_effects(&mut without_substitute(&state)));
    }
}

#[test]
fn ally_moves_reach_a_substituted_ally() {
    for (attack, choice) in [
        (Choices::AROMATICMIST, action(SlotTarget::Own(1))),
        (Choices::COACHING, action(SlotTarget::Own(1))),
        (Choices::DRAGONCHEER, action(SlotTarget::Own(1))),
        (Choices::SKILLSWAP, action(SlotTarget::Own(1))),
        (Choices::ROLEPLAY, action(SlotTarget::Own(1))),
        (Choices::BESTOW, action(SlotTarget::Own(1))),
        (Choices::LIFEDEW, SPREAD),
        (Choices::JUNGLEHEALING, SPREAD),
    ] {
        let mut unprotected = battle();
        set_move(&mut unprotected, A, P0, attack);
        unprotected.side_one.pokemon[P0].ability = Abilities::KEENEYE;
        unprotected.side_one.pokemon[P0].item = Items::CHOICESCARF;
        unprotected.side_one.pokemon[P1].ability = Abilities::LEVITATE;
        unprotected.side_one.pokemon[P1].hp = 100;
        let mut protected = unprotected.clone();
        let ally = protected.side_one.slot_b.as_mut().unwrap();
        ally.substitute_health = 50;
        ally.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        let effects = |state: &mut State| {
            simulate(state, [choice, PASS], [PASS, PASS], false)
                .into_iter()
                .map(|branch| branch.instruction_list)
                .collect::<Vec<_>>()
        };

        let reached = effects(&mut unprotected);

        assert!(
            reached[0]
                .iter()
                .any(|i| !matches!(i, Instruction::SwapSlots(_) | Instruction::DecrementPP(_))),
            "{attack:?} {reached:?}"
        );
        if attack == Choices::BESTOW && cfg!(any(feature = "gen4", feature = "gen5")) {
            assert_ne!(effects(&mut protected), reached);
        } else {
            assert_eq!(effects(&mut protected), reached, "{attack:?}");
        }
    }
}

fn encore_setup(last_move: Choices, chosen_move: Choices) -> State {
    let mut state = battle();
    state.side_one.pokemon[P0].speed = 160;
    state.side_one.pokemon[P1].speed = 120;
    state.side_two.pokemon[P0].speed = 50;
    state.side_two.pokemon[P1].speed = 40;
    set_move(&mut state, A, P0, Choices::ENCORE);
    set_move_slot(&mut state, B, P0, M0, last_move);
    set_move_slot(&mut state, B, P0, M1, chosen_move);
    state.side_two.last_used_move = LastUsedMove::Move(M0);
    state
}

#[test]
fn encore_overriding_a_move_splits_single_target_hits_across_live_foes() {
    let mut state = encore_setup(Choices::TACKLE, Choices::DRAGONCLAW);
    let chosen = SlotChoice {
        choice: MoveChoice::Move(M1),
        target: SlotTarget::Foe(1),
    };

    let branches = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [chosen, PASS],
        false,
    );

    assert_eq!(branches.len(), 2);
    let mut hit_slot_0 = 0.0;
    let mut hit_slot_1 = 0.0;
    for branch in &branches {
        let after = apply(&state, branch);
        let d0 = state.side_one.pokemon[P0].hp - after.side_one.pokemon[P0].hp;
        let d1 = state.side_one.pokemon[P1].hp - after.side_one.pokemon[P1].hp;
        assert!((d0 > 0) ^ (d1 > 0), "{:?}", branch.instruction_list);
        if d0 > 0 {
            hit_slot_0 += branch.percentage;
        } else {
            hit_slot_1 += branch.percentage;
        }
    }
    assert!((hit_slot_0 - 50.0).abs() < 0.01);
    assert!((hit_slot_1 - 50.0).abs() < 0.01);

    let mut second_slot = battle();
    second_slot.side_one.pokemon[P0].speed = 160;
    second_slot.side_two.pokemon[P1].speed = 50;
    set_move(&mut second_slot, A, P0, Choices::ENCORE);
    set_move_slot(&mut second_slot, B, P1, M0, Choices::TACKLE);
    set_move_slot(&mut second_slot, B, P1, M1, Choices::DRAGONCLAW);
    second_slot.side_two.slot_b.as_mut().unwrap().last_used_move = LastUsedMove::Move(M0);
    let second_branches = simulate(
        &mut second_slot,
        [action(SlotTarget::Foe(1)), PASS],
        [
            PASS,
            SlotChoice {
                choice: MoveChoice::Move(M1),
                target: SlotTarget::Foe(0),
            },
        ],
        false,
    );
    assert_eq!(second_branches.len(), 2);
    assert!(second_branches
        .iter()
        .all(|branch| (branch.percentage - 50.0).abs() < 0.01));

    if cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    )) {
        let mut stalwart = encore_setup(Choices::TACKLE, Choices::DRAGONCLAW);
        stalwart.side_two.pokemon[P0].ability = Abilities::STALWART;
        let stalwart_branches = simulate(
            &mut stalwart,
            [action(SlotTarget::Foe(0)), PASS],
            [chosen, PASS],
            false,
        );
        assert_eq!(stalwart_branches.len(), 2);
        assert!(stalwart_branches
            .iter()
            .all(|branch| (branch.percentage - 50.0).abs() < 0.01));
    }
}

#[test]
fn encore_with_one_live_foe_or_same_move_keeps_single_target() {
    let mut lone_foe = encore_setup(Choices::TACKLE, Choices::DRAGONCLAW);
    lone_foe.side_one.pokemon[P1].hp = 0;

    let branches = simulate(
        &mut lone_foe,
        [action(SlotTarget::Foe(0)), PASS],
        [
            SlotChoice {
                choice: MoveChoice::Move(M1),
                target: SlotTarget::Foe(0),
            },
            PASS,
        ],
        false,
    );

    assert_eq!(branches.len(), 1);
    let after = apply(&lone_foe, &branches[0]);
    assert!(after.side_one.pokemon[P0].hp < lone_foe.side_one.pokemon[P0].hp);

    let mut same_move = encore_setup(Choices::TACKLE, Choices::DRAGONCLAW);

    let same_branches = simulate(
        &mut same_move,
        [action(SlotTarget::Foe(0)), PASS],
        [action(SlotTarget::Foe(1)), PASS],
        false,
    );

    assert_eq!(same_branches.len(), 1);
    let after_same = apply(&same_move, &same_branches[0]);
    assert_eq!(after_same.side_one.pokemon[P0].hp, 200);
    assert!(after_same.side_one.pokemon[P1].hp < 200);
}

#[test]
fn champions_encore_reorders_forced_move_unless_mental_herb_cures_it() {
    let mut state = encore_setup(Choices::PROTECT, Choices::DRAGONCLAW);
    set_move(&mut state, A, P1, Choices::TACKLE);
    let chosen = SlotChoice {
        choice: MoveChoice::Move(M1),
        target: SlotTarget::Foe(1),
    };

    let branches = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(0))],
        [chosen, PASS],
        false,
    );

    assert_eq!(branches.len(), 1);
    let after = apply(&state, &branches[0]);
    if cfg!(feature = "champions") {
        assert_eq!(after.side_two.pokemon[P0].hp, 200);
        assert_eq!(after.side_two.side_conditions.protect, 1);
        assert_eq!(
            branches[0].instruction_list,
            vec![
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref: A,
                    move_index: M0,
                    amount: 1,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: B,
                    volatile_status: PokemonVolatileStatus::ENCORE,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: B,
                        volatile_status: PokemonVolatileStatus::ENCORE,
                        amount: 1,
                    },
                ),
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref: B,
                    move_index: M0,
                    amount: 1,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: B,
                    volatile_status: PokemonVolatileStatus::PROTECT,
                }),
                Instruction::SwapSlots(A),
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref: A,
                    move_index: M0,
                    amount: 1,
                }),
                Instruction::SwapSlots(A),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: B,
                    volatile_status: PokemonVolatileStatus::PROTECT,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: B,
                    side_condition: PokemonSideCondition::Protect,
                    amount: 1,
                }),
            ]
        );
    } else {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_two.side_conditions.protect, 0);
        let damage = state.side_two.pokemon[P0].hp - after.side_two.pokemon[P0].hp;
        let mut expected = vec![
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::ENCORE,
            }),
            Instruction::SwapSlots(A),
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: B,
                damage_amount: damage,
            }),
            Instruction::SwapSlots(A),
        ];
        if !cfg!(feature = "gen4") {
            expected.push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: B,
                    volatile_status: PokemonVolatileStatus::ENCORE,
                    amount: 1,
                },
            ));
        }
        expected.push(Instruction::DecrementPP(DecrementPPInstruction {
            side_ref: B,
            move_index: M0,
            amount: 1,
        }));
        assert_eq!(branches[0].instruction_list, expected);
    }

    if cfg!(feature = "champions") {
        let mut herb = encore_setup(Choices::PROTECT, Choices::DRAGONCLAW);
        set_move(&mut herb, A, P1, Choices::TACKLE);
        herb.side_two.pokemon[P0].item = Items::MENTALHERB;
        let herb_branches = simulate(
            &mut herb,
            [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(0))],
            [chosen, PASS],
            false,
        );
        assert_eq!(herb_branches.len(), 1);
        let after_herb = apply(&herb, &herb_branches[0]);
        assert!(after_herb.side_two.pokemon[P0].hp < 200);
        assert!(after_herb.side_one.pokemon[P1].hp < 200);
        assert_eq!(after_herb.side_one.pokemon[P0].hp, 200);
        assert_eq!(after_herb.side_two.pokemon[P0].item, Items::NONE);
        assert!(!after_herb
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::ENCORE));

        let mut suppressed = encore_setup(Choices::PROTECT, Choices::DRAGONCLAW);
        set_move(&mut suppressed, A, P1, Choices::TACKLE);
        suppressed.side_two.pokemon[P0].item = Items::MENTALHERB;
        suppressed.side_two.pokemon[P0].ability = Abilities::KLUTZ;
        let suppressed_branches = simulate(
            &mut suppressed,
            [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(0))],
            [chosen, PASS],
            false,
        );
        assert_eq!(suppressed_branches.len(), 1);
        let after_suppressed = apply(&suppressed, &suppressed_branches[0]);
        assert_eq!(after_suppressed.side_two.pokemon[P0].hp, 200);
        assert_eq!(
            after_suppressed.side_two.pokemon[P0].item,
            Items::MENTALHERB
        );
        assert_eq!(after_suppressed.side_two.side_conditions.protect, 1);
    }

    let mut ally = battle();
    ally.side_one.pokemon[P0].speed = 160;
    ally.side_two.pokemon[P0].speed = 120;
    ally.side_one.pokemon[P1].speed = 50;
    set_move(&mut ally, A, P0, Choices::ENCORE);
    set_move_slot(&mut ally, A, P1, M0, Choices::PROTECT);
    set_move_slot(&mut ally, A, P1, M1, Choices::DRAGONCLAW);
    ally.side_one.slot_b.as_mut().unwrap().last_used_move = LastUsedMove::Move(M0);
    set_move(&mut ally, B, P0, Choices::TACKLE);
    let ally_branches = simulate(
        &mut ally,
        [
            action(SlotTarget::Own(1)),
            SlotChoice {
                choice: MoveChoice::Move(M1),
                target: SlotTarget::Foe(0),
            },
        ],
        [action(SlotTarget::Foe(1)), PASS],
        false,
    );
    assert_eq!(ally_branches.len(), 1);
    let after_ally = apply(&ally, &ally_branches[0]);
    if cfg!(feature = "champions") {
        assert_eq!(after_ally.side_one.pokemon[P1].hp, 200);
    } else {
        assert!(after_ally.side_one.pokemon[P1].hp < 200);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn magic_bounce_spread_moves_return_to_both_foes() {
    for (move_id, stat, amount) in [
        (Choices::GROWL, PokemonBoostableStat::Attack, -1),
        (Choices::LEER, PokemonBoostableStat::Defense, -1),
        (Choices::COTTONSPORE, PokemonBoostableStat::Speed, -2),
        (Choices::STRINGSHOT, PokemonBoostableStat::Speed, -2),
    ] {
        for reflector in [P0, P1] {
            let mut state = battle();
            state.side_two.pokemon[reflector].ability = Abilities::MAGICBOUNCE;
            state.side_one.pokemon[P0].ability = Abilities::MAGICBOUNCE;
            set_move(&mut state, A, P0, move_id);
            let single_target = cfg!(feature = "gen5") && move_id == Choices::COTTONSPORE;
            let cast = if single_target {
                action(SlotTarget::Foe(reflector as usize))
            } else {
                SPREAD
            };
            let out = simulate(&mut state, [cast, PASS], [PASS, PASS], false);
            let boost = |side_ref| {
                Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat,
                    amount,
                })
            };
            let expected = if single_target && reflector == P0 {
                vec![boost(A)]
            } else if single_target {
                vec![
                    Instruction::SwapSlots(B),
                    boost(A),
                    Instruction::SwapSlots(B),
                ]
            } else if reflector == P0 {
                vec![
                    boost(A),
                    Instruction::SwapSlots(A),
                    boost(A),
                    Instruction::SwapSlots(A),
                    Instruction::SwapSlots(B),
                    boost(B),
                    Instruction::SwapSlots(B),
                ]
            } else {
                vec![
                    Instruction::SwapSlots(B),
                    boost(A),
                    Instruction::SwapSlots(A),
                    boost(A),
                    Instruction::SwapSlots(A),
                    Instruction::SwapSlots(B),
                    boost(B),
                ]
            };
            let mut instructions = vec![Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            })];
            instructions.extend(expected);
            assert!(
                out.iter().any(|b| b.instruction_list == instructions),
                "{:?} {:?}: {:?}",
                move_id,
                reflector,
                out
            );
        }
    }
}

#[test]
fn magic_bounce_uses_the_return_recipient_and_its_ally_defenses() {
    for move_id in [
        Choices::TAUNT,
        Choices::THUNDERWAVE,
        Choices::WILLOWISP,
        Choices::TOXIC,
    ] {
        let mut state = battle();
        state.side_two.pokemon[P0].ability = Abilities::MAGICBOUNCE;
        state.side_two.pokemon[P0].types.0 = PokemonType::DARK;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_two.substitute_health = 50;
        state.side_one.pokemon[P0].ability = Abilities::PRANKSTER;
        set_move(&mut state, A, P0, move_id);
        let hit: fn(&poke_engine::state::Side) -> bool = match move_id {
            Choices::TAUNT => |side: &poke_engine::state::Side| {
                side.volatile_statuses
                    .contains(&PokemonVolatileStatus::TAUNT)
            },
            Choices::THUNDERWAVE => {
                |side: &poke_engine::state::Side| side.pokemon[P0].status == PokemonStatus::PARALYZE
            }
            Choices::TOXIC => |side| side.pokemon[P0].status == PokemonStatus::TOXIC,
            _ => |side: &poke_engine::state::Side| side.pokemon[P0].status == PokemonStatus::BURN,
        };
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert!(out.iter().any(|b| hit(&apply(&state, b).side_one)));

        if !cfg!(feature = "gen4") {
            state.side_one.pokemon[P1].ability = if move_id == Choices::TAUNT {
                Abilities::AROMAVEIL
            } else {
                Abilities::FLOWERVEIL
            };
            state.side_one.pokemon[P0].types.0 = PokemonType::GRASS;
            if move_id == Choices::TAUNT || !cfg!(feature = "gen5") {
                let out = simulate(
                    &mut state,
                    [action(SlotTarget::Foe(0)), PASS],
                    [PASS, PASS],
                    false,
                );
                assert!(out.iter().all(|b| !hit(&apply(&state, b).side_one)));
            }
        }

        if move_id != Choices::TAUNT {
            state.side_one.pokemon[P1].ability = Abilities::NONE;
            state.side_one.side_conditions.safeguard = 2;
            let out = simulate(
                &mut state,
                [action(SlotTarget::Foe(0)), PASS],
                [PASS, PASS],
                false,
            );
            assert!(out.iter().all(|b| !hit(&apply(&state, b).side_one)));
            state.side_one.side_conditions.safeguard = 0;
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_one.substitute_health = 50;
            let out = simulate(
                &mut state,
                [action(SlotTarget::Foe(0)), PASS],
                [PASS, PASS],
                false,
            );
            assert!(out.iter().all(|b| !hit(&apply(&state, b).side_one)));
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn magic_bounce_preserves_the_full_move_for_partner_and_spread_targets() {
    for (move_id, stat, amount) in [
        (Choices::SWAGGER, PokemonBoostableStat::Attack, 2),
        (Choices::FLATTER, PokemonBoostableStat::SpecialAttack, 1),
    ] {
        let mut state = battle();
        state.side_one.pokemon[P1].ability = Abilities::MAGICBOUNCE;
        set_move(&mut state, A, P0, move_id);
        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), PASS],
            [PASS, PASS],
            false,
        );
        assert!(
            out.iter().any(|b| b.instruction_list.ends_with(&[
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: A,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: A,
                    stat,
                    amount
                }),
            ])),
            "{:?}: {:?}",
            move_id,
            out
        );
    }

    let mut state = battle();
    state.side_two.pokemon[P0].ability = Abilities::MAGICBOUNCE;
    set_move(&mut state, A, P0, Choices::POISONGAS);
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    assert!(out.iter().any(|b| {
        let after = apply(&state, b);
        [
            after.side_one.pokemon[P0].status,
            after.side_one.pokemon[P1].status,
            after.side_two.pokemon[P0].status,
            after.side_two.pokemon[P1].status,
        ] == [
            PokemonStatus::POISON,
            PokemonStatus::POISON,
            PokemonStatus::NONE,
            PokemonStatus::POISON,
        ]
    }));

    set_move(&mut state, A, P0, Choices::HEALBLOCK);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 50;
    let out = simulate(&mut state, [SPREAD, PASS], [PASS, PASS], false);
    let after = apply(&state, &out[0]);
    assert!(!after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK));
    assert!(after
        .side_one
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK));
    assert!(after
        .side_two
        .slot_b
        .as_ref()
        .unwrap()
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK));
}

#[test]
fn magic_bounce_can_drag_or_pivot_the_correct_slot() {
    for move_id in [Choices::ROAR, Choices::WHIRLWIND, Choices::PARTINGSHOT] {
        let mut state = battle();
        state.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
        state.side_one.pokemon[P2].hp = 1;
        state.side_two.pokemon[P2].hp = 1;
        set_move(&mut state, A, P1, move_id);
        let out = simulate(
            &mut state,
            [PASS, action(SlotTarget::Foe(1))],
            [PASS, PASS],
            false,
        );
        let after = apply(&state, out.last().unwrap());
        if move_id == Choices::PARTINGSHOT {
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, -1);
            assert_eq!(
                after.side_one.slot_b.as_ref().unwrap().special_attack_boost,
                -1
            );
            assert!(!after.side_one.slot_b.as_ref().unwrap().force_switch);
            assert!(after.side_two.slot_b.as_ref().unwrap().force_switch);
        } else {
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().active_index, P2);
            assert_eq!(after.side_two.slot_b.as_ref().unwrap().active_index, P1);
        }
    }
}

#[test]
fn magic_bounce_rechecks_absorption_and_active_items_in_doubles() {
    if cfg!(feature = "gen4") {
        return;
    }
    let mut state = battle();
    state.side_two.pokemon[P0].ability = Abilities::MAGICBOUNCE;
    state.side_one.pokemon[P0].ability = Abilities::LIGHTNINGROD;
    set_move(&mut state, A, P0, Choices::THUNDERWAVE);
    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].instruction_list,
        [
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: A,
                stat: PokemonBoostableStat::SpecialAttack,
                amount: 1
            }),
        ]
    );

    state.side_one.pokemon[P0].ability = Abilities::VOLTABSORB;
    state.side_one.pokemon[P0].hp = 100;
    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), PASS],
        [PASS, PASS],
        false,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(apply(&state, &out[0]).side_one.pokemon[P0].hp, 150);
    assert_eq!(
        apply(&state, &out[0]).side_one.pokemon[P0].status,
        PokemonStatus::NONE
    );

    set_move(&mut state, A, P1, Choices::FOLLOWME);
    let redirected = simulate(
        &mut state,
        [action(SlotTarget::Foe(0)), action(SlotTarget::None)],
        [PASS, PASS],
        false,
    );
    assert!(redirected.iter().any(|branch| {
        let after = apply(&state, branch);
        after.side_one.pokemon[P0].hp == 100
            && after.side_one.pokemon[P1].status == PokemonStatus::PARALYZE
    }));

    if cfg!(feature = "gen5") {
        return;
    }
    set_move(&mut state, A, P0, Choices::SPORE);
    state.side_one.pokemon[P0].item = Items::SAFETYGOGGLES;
    for (ability, expected) in [
        (Abilities::NONE, PokemonStatus::NONE),
        (Abilities::KLUTZ, PokemonStatus::SLEEP),
    ] {
        state.side_one.pokemon[P0].ability = ability;
        let out = simulate(
            &mut state,
            [action(SlotTarget::Foe(0)), PASS],
            [PASS, PASS],
            false,
        );
        assert!(out
            .iter()
            .all(|b| apply(&state, b).side_one.pokemon[P0].status == expected));
    }
}

#[test]
fn reflected_disable_in_doubles_uses_the_targets_queue_position() {
    if cfg!(feature = "gen4") {
        return;
    }
    let mut state = battle();
    state.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
    state.side_one.last_used_move = LastUsedMove::Move(M0);
    set_move(&mut state, A, P0, Choices::DISABLE);
    set_move(&mut state, B, P1, Choices::SPLASH);
    let out = simulate(
        &mut state,
        [action(SlotTarget::Foe(1)), PASS],
        [PASS, action(SlotTarget::None)],
        false,
    );
    assert_eq!(out.len(), 1);
    let after = apply(&state, &out[0]);
    assert!(after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DISABLE));
    for amount in [5, -1] {
        assert!(out[0]
            .instruction_list
            .contains(&Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: A,
                    volatile_status: PokemonVolatileStatus::DISABLE,
                    amount,
                }
            ),));
    }
}

#[test]
fn magic_bounce_foe_side_checks_first_foe_semi_invulnerability() {
    for attacker_slot in [0usize, 1usize] {
        let mut first_semi_invuln = battle();
        let attacker_pkmn = if attacker_slot == 0 { P0 } else { P1 };
        set_move(&mut first_semi_invuln, A, attacker_pkmn, Choices::SPIKES);
        first_semi_invuln
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::PHANTOMFORCE);
        first_semi_invuln.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
        let a_act = if attacker_slot == 0 {
            [SPREAD, PASS]
        } else {
            [PASS, SPREAD]
        };

        let out = simulate(&mut first_semi_invuln, a_act, [PASS, PASS], false);
        assert_eq!(out.len(), 1);
        let expected_side = if cfg!(feature = "gen5") { A } else { B };
        assert!(out[0]
            .instruction_list
            .contains(&Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: expected_side,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                }
            )));
        let after = apply(&first_semi_invuln, &out[0]);
        assert_eq!(
            after.side_one.side_conditions.spikes,
            i8::from(cfg!(feature = "gen5"))
        );
        assert_eq!(
            after.side_two.side_conditions.spikes,
            i8::from(!cfg!(feature = "gen5"))
        );

        let mut bearer_semi_invuln = battle();
        set_move(&mut bearer_semi_invuln, A, attacker_pkmn, Choices::SPIKES);
        bearer_semi_invuln.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;
        bearer_semi_invuln
            .side_two
            .slot_b
            .as_mut()
            .unwrap()
            .volatile_statuses
            .insert(PokemonVolatileStatus::PHANTOMFORCE);

        let inv_out = simulate(&mut bearer_semi_invuln, a_act, [PASS, PASS], false);
        assert_eq!(inv_out.len(), 1);
        assert!(inv_out[0]
            .instruction_list
            .contains(&Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: A,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                }
            )));
        let inv_after = apply(&bearer_semi_invuln, &inv_out[0]);
        assert_eq!(inv_after.side_one.side_conditions.spikes, 1);
        assert_eq!(inv_after.side_two.side_conditions.spikes, 0);
    }

    let mut bounce_first = battle();
    set_move(&mut bounce_first, A, P0, Choices::SPIKES);
    bounce_first.side_two.pokemon[P0].ability = Abilities::MAGICBOUNCE;
    bounce_first
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::PHANTOMFORCE);
    let ctrl_out = simulate(&mut bounce_first, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(
        apply(&bounce_first, &ctrl_out[0])
            .side_one
            .side_conditions
            .spikes,
        1
    );
    assert_eq!(
        apply(&bounce_first, &ctrl_out[0])
            .side_two
            .side_conditions
            .spikes,
        0
    );
}

#[test]
fn adjacent_ally_moves_spend_pp_and_fail_against_fainted_partner() {
    for move_id in [
        Choices::HELPINGHAND,
        Choices::COACHING,
        Choices::AROMATICMIST,
        Choices::DRAGONCHEER,
        Choices::HOLDHANDS,
    ] {
        let mut state = battle();
        set_move(&mut state, A, P0, move_id);
        state.side_one.pokemon[P1].hp = 0;

        let out = simulate(
            &mut state,
            [action(SlotTarget::Own(1)), PASS],
            [PASS, PASS],
            false,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].instruction_list,
            vec![Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            })]
        );
        let after = apply(&state, &out[0]);
        assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, 11);
        assert!(after.side_one.volatile_statuses.is_empty());
        assert!(after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .is_empty());
    }
}

#[test]
fn late_flinch_blocks_instruct_and_dancer_and_survives_pause() {
    let mut state = battle();
    state.side_one.pokemon[P0].speed = 200;
    state.side_one.pokemon[P1].speed = 50;
    state.side_two.pokemon[P0].speed = 150;
    state.side_two.pokemon[P1].speed = 100;
    state.side_one.pokemon[P0].defense = 300;
    state.side_one.pokemon[P0].maxhp = 400;
    state.side_one.pokemon[P0].hp = 400;
    set_move(&mut state, A, P0, Choices::SWORDSDANCE);
    set_move(&mut state, A, P1, Choices::INSTRUCT);
    set_move(&mut state, B, P0, Choices::IRONHEAD);

    let out = simulate(
        &mut state,
        [SPREAD, action(SlotTarget::Own(0))],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    let expected_flinch = if cfg!(feature = "champions") {
        20.0
    } else {
        30.0
    };
    let mut flinch_pct = 0.0f32;
    let mut repeat_pct = 0.0f32;
    for branch in &out {
        let after = apply(&state, branch);
        assert!(!after
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH));
        if after.side_one.attack_boost == 2 {
            assert!(branch
                .instruction_list
                .contains(&Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }
                )));
            assert!(branch
                .instruction_list
                .contains(&Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }
                )));
            flinch_pct += branch.percentage;
        } else {
            assert_eq!(after.side_one.attack_boost, 4);
            repeat_pct += branch.percentage;
        }
    }
    assert!(
        (flinch_pct - expected_flinch).abs() < 0.01,
        "flinch {}",
        flinch_pct
    );
    assert!(
        (repeat_pct - (100.0 - expected_flinch)).abs() < 0.01,
        "repeat {}",
        repeat_pct
    );

    let mut inner_focus = state.clone();
    inner_focus.side_one.pokemon[P0].ability = Abilities::INNERFOCUS;
    let if_out = simulate(
        &mut inner_focus,
        [SPREAD, action(SlotTarget::Own(0))],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    assert_eq!(if_out.len(), 1);
    assert_eq!(apply(&inner_focus, &if_out[0]).side_one.attack_boost, 4);
    assert!(!if_out[0].instruction_list.iter().any(|ins| matches!(
        ins,
        Instruction::ApplyVolatileStatus(v) if v.volatile_status == PokemonVolatileStatus::FLINCH
    )));

    let mut paused = state.clone();
    set_move(&mut paused, B, P1, Choices::UTURN);
    paused.side_two.pokemon[P2].hp = 200;
    paused.side_two.pokemon[P2].maxhp = 200;
    paused.side_two.pokemon[P2].level = 50;
    paused.side_two.pokemon[P2].speed = 90;
    let pause_out = simulate(
        &mut paused,
        [SPREAD, action(SlotTarget::Own(0))],
        [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))],
        false,
    );
    let flinched_paused = pause_out
        .iter()
        .find(|branch| {
            apply(&paused, branch)
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::FLINCH)
        })
        .expect("paused branch keeps FLINCH");
    let mut reloaded =
        State::try_deserialize(&apply(&paused, flinched_paused).serialize()).unwrap();
    assert!(reloaded
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH));
    let resumed = simulate(
        &mut reloaded,
        [PASS, PASS],
        [
            PASS,
            SlotChoice {
                choice: MoveChoice::Switch(P2),
                target: SlotTarget::None,
            },
        ],
        false,
    );
    assert_eq!(resumed.len(), 1);
    let resumed_after = apply(&reloaded, &resumed[0]);
    assert_eq!(resumed_after.side_one.attack_boost, 2);
    assert!(!resumed_after
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH));

    let mut dancer = battle();
    dancer.side_one.pokemon[P0].speed = 200;
    dancer.side_two.pokemon[P0].speed = 150;
    dancer.side_one.pokemon[P1].speed = 100;
    dancer.side_one.pokemon[P0].defense = 300;
    dancer.side_one.pokemon[P0].maxhp = 400;
    dancer.side_one.pokemon[P0].hp = 400;
    dancer.side_one.pokemon[P0].ability = Abilities::DANCER;
    set_move(&mut dancer, A, P0, Choices::CALMMIND);
    set_move(&mut dancer, B, P0, Choices::IRONHEAD);
    set_move(&mut dancer, A, P1, Choices::SWORDSDANCE);
    let dancer_out = simulate(
        &mut dancer,
        [SPREAD, SPREAD],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    let mut dancer_flinch_pct = 0.0f32;
    let mut dancer_copy_pct = 0.0f32;
    for branch in &dancer_out {
        let after = apply(&dancer, branch);
        assert_eq!(after.side_one.special_attack_boost, 1);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 2);
        assert!(!after
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH));
        if after.side_one.attack_boost == 0 {
            dancer_flinch_pct += branch.percentage;
        } else {
            assert_eq!(after.side_one.attack_boost, 2);
            dancer_copy_pct += branch.percentage;
        }
    }
    assert!((dancer_flinch_pct - expected_flinch).abs() < 0.01);
    assert!((dancer_copy_pct - (100.0 - expected_flinch)).abs() < 0.01);

    let mut no_repeat = battle();
    no_repeat.side_one.pokemon[P0].speed = 200;
    no_repeat.side_two.pokemon[P0].speed = 150;
    no_repeat.side_one.pokemon[P0].defense = 300;
    no_repeat.side_one.pokemon[P0].maxhp = 400;
    no_repeat.side_one.pokemon[P0].hp = 400;
    set_move(&mut no_repeat, A, P0, Choices::SWORDSDANCE);
    set_move(&mut no_repeat, B, P0, Choices::IRONHEAD);
    let no_repeat_out = simulate(
        &mut no_repeat,
        [SPREAD, PASS],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    assert_eq!(no_repeat_out.len(), 1);
    assert!(!no_repeat_out[0]
        .instruction_list
        .iter()
        .any(|ins| matches!(
            ins,
            Instruction::ApplyVolatileStatus(v) if v.volatile_status == PokemonVolatileStatus::FLINCH
        )));
}

#[test]
fn magic_bounce_foe_side_ignores_fainted_first_foe_semi_invulnerability() {
    let mut state = battle();
    set_move(&mut state, A, P0, Choices::SPIKES);
    set_move(&mut state, B, P0, Choices::FLY);
    state.side_two.pokemon[P0].hp = 1;
    state.side_two.pokemon[P0].status = PokemonStatus::POISON;
    state.side_two.pokemon[P1].ability = Abilities::MAGICBOUNCE;

    let turn_one = simulate(
        &mut state,
        [PASS, PASS],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    assert_eq!(turn_one.len(), 1);
    let mut turn_two_state = apply(&state, &turn_one[0]);
    assert_eq!(turn_two_state.side_two.pokemon[P0].hp, 0);

    let turn_two = simulate(&mut turn_two_state, [SPREAD, PASS], [PASS, PASS], false);
    assert_eq!(turn_two.len(), 1);
    assert!(turn_two[0]
        .instruction_list
        .contains(&Instruction::ChangeSideCondition(
            ChangeSideConditionInstruction {
                side_ref: A,
                side_condition: PokemonSideCondition::Spikes,
                amount: 1,
            }
        )));
    let after = apply(&turn_two_state, &turn_two[0]);
    assert_eq!(after.side_one.side_conditions.spikes, 1);
    assert_eq!(after.side_two.side_conditions.spikes, 0);
}

#[test]
fn ally_hit_late_flinch_blocks_foe_instruct() {
    let mut state = battle();
    state.side_one.pokemon[P0].speed = 200;
    state.side_one.pokemon[P1].speed = 150;
    state.side_two.pokemon[P0].speed = 50;
    state.side_one.pokemon[P0].defense = 300;
    state.side_one.pokemon[P0].maxhp = 400;
    state.side_one.pokemon[P0].hp = 400;
    set_move(&mut state, A, P0, Choices::SWORDSDANCE);
    set_move(&mut state, A, P1, Choices::IRONHEAD);
    set_move(&mut state, B, P0, Choices::INSTRUCT);

    let out = simulate(
        &mut state,
        [SPREAD, action(SlotTarget::Own(0))],
        [action(SlotTarget::Foe(0)), PASS],
        false,
    );
    let expected_flinch = if cfg!(feature = "champions") {
        20.0
    } else {
        30.0
    };
    let mut flinch_pct = 0.0f32;
    let mut repeat_pct = 0.0f32;
    for branch in &out {
        let after = apply(&state, branch);
        assert!(!after
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH));
        if after.side_one.attack_boost == 2 {
            assert!(branch
                .instruction_list
                .contains(&Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }
                )));
            assert!(branch
                .instruction_list
                .contains(&Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }
                )));
            flinch_pct += branch.percentage;
        } else {
            assert_eq!(after.side_one.attack_boost, 4);
            repeat_pct += branch.percentage;
        }
    }
    assert!(
        (flinch_pct - expected_flinch).abs() < 0.01,
        "flinch {}",
        flinch_pct
    );
    assert!(
        (repeat_pct - (100.0 - expected_flinch)).abs() < 0.01,
        "repeat {}",
        repeat_pct
    );
}
