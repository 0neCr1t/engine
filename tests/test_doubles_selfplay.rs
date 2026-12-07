#![cfg(feature = "doubles")]

mod doubles_common;

use doubles_common::{
    calc_stats, champions_pp, game_rng, generate_vgc_state, pick_branch, MAX_DECISIONS,
    MEGA_FORMAT, MEGA_POOL, STANDARD_POOL, VGC_SEED_BASE,
};
use poke_engine::choices::{Choices, MoveCategory};
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, side_action_from_string,
    side_action_to_string, SideAction,
};
use poke_engine::engine::doubles::turn::generate_instructions_from_side_actions as doubles_turn;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, SlotChoice, SlotTarget};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{PokemonMoveIndex, Side, SideReference, State};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

const PROB_TOLERANCE: f32 = 1e-3;
const ORACLE_SEED: u64 = 0x0AAC_1E00_0000_0001;
const ORACLE_SAMPLES_PER_STATE: usize = 16;

fn check_species_and_item_clauses(side: &Side) {
    let roster = &side.pokemon.pkmn;
    for i in 0..roster.len() {
        let p = &roster[i];
        assert_eq!(50, p.level);
        assert!(p.id != PokemonName::NONE);
        let evs = [p.evs.0, p.evs.1, p.evs.2, p.evs.3, p.evs.4, p.evs.5];
        if cfg!(feature = "champions") {
            assert!(evs.iter().all(|&sp| sp <= 32), "SP > 32 on {:?}", p.id);
            let total: u16 = evs.iter().map(|&sp| sp as u16).sum();
            assert!(total <= 66, "total SP {} > 66 on {:?}", total, p.id);
            let template = MEGA_POOL
                .iter()
                .chain(STANDARD_POOL.iter())
                .find(|t| t.id == p.id)
                .unwrap();
            let expected = calc_stats(template.base_stats, p.evs, &p.nature);
            assert_eq!(
                [
                    p.maxhp,
                    p.attack,
                    p.defense,
                    p.special_attack,
                    p.special_defense,
                    p.speed
                ],
                expected,
                "Champions stats mismatch on {:?}",
                p.id
            );
            for (slot, &(_, base_pp)) in [
                PokemonMoveIndex::M0,
                PokemonMoveIndex::M1,
                PokemonMoveIndex::M2,
                PokemonMoveIndex::M3,
            ]
            .iter()
            .zip(template.moves.iter())
            {
                assert_eq!(
                    p.moves[slot].pp,
                    champions_pp(base_pp),
                    "Champions PP mismatch on {:?} {:?}",
                    p.id,
                    slot
                );
            }
        }
        for j in (i + 1)..roster.len() {
            assert_ne!(roster[i].id, roster[j].id, "duplicate species");
            if roster[i].item != Items::NONE {
                assert_ne!(roster[i].item, roster[j].item, "duplicate item");
            }
        }
    }
}

fn swap_count(branch: &StateInstructions, side: SideReference) -> usize {
    branch
        .instruction_list
        .iter()
        .filter(|i| **i == Instruction::SwapSlots(side))
        .count()
}

fn assert_action_codec_round_trip(
    action: &SideAction,
    side: &Side,
    seed: u64,
    decision: usize,
    label: &str,
    serialized_state: &str,
) {
    let text = side_action_to_string(action, side);
    let parsed = side_action_from_string(&text, side).unwrap_or_else(|e| {
        panic!(
            "seed={} decision={} {} action codec failed ({}) for {:?} -> {:?}\nstate={}",
            seed, decision, label, e, action, text, serialized_state
        )
    });
    assert_eq!(
        *action, parsed,
        "seed={} decision={} {} action round-trip mismatch for {:?}\nstate={}",
        seed, decision, label, text, serialized_state
    );
}

fn damage_dealt_snapshot(state: &State) -> [Option<(i16, MoveCategory, bool)>; 4] {
    let key =
        |dd: &poke_engine::state::DamageDealt| (dd.damage, dd.move_category, dd.hit_substitute);
    [
        Some(key(&state.side_one.damage_dealt)),
        state.side_one.slot_b.as_ref().map(|s| key(&s.damage_dealt)),
        Some(key(&state.side_two.damage_dealt)),
        state.side_two.slot_b.as_ref().map(|s| key(&s.damage_dealt)),
    ]
}

fn run_selfplay_game(seed: u64) {
    let mut rng = game_rng(seed);
    let mut state = generate_vgc_state(seed);

    for decision in 0..MAX_DECISIONS {
        if state.battle_is_over() != 0.0 {
            return;
        }
        let before = state.serialize();
        let (s1_opts, s2_opts) = get_all_side_options(&state);
        assert!(
            !s1_opts.is_empty() && !s2_opts.is_empty(),
            "seed={} decision={} empty legal options (s1={}, s2={})\nstate={}",
            seed,
            decision,
            s1_opts.len(),
            s2_opts.len(),
            before
        );

        let a1 = s1_opts[rng.random_range(0..s1_opts.len())];
        let a2 = s2_opts[rng.random_range(0..s2_opts.len())];
        assert_action_codec_round_trip(&a1, &state.side_one, seed, decision, "s1", &before);
        assert_action_codec_round_trip(&a2, &state.side_two, seed, decision, "s2", &before);

        let branches = generate_instructions_from_side_actions(&mut state, &a1, &a2, false);
        assert_eq!(
            before,
            state.serialize(),
            "seed={} decision={} turn generation mutated input state\nstate={}",
            seed,
            decision,
            before
        );
        assert!(
            !branches.is_empty(),
            "seed={} decision={} no branches returned for s1={:?} s2={:?}\nstate={}",
            seed,
            decision,
            a1,
            a2,
            before
        );

        let total: f32 = branches.iter().map(|b| b.percentage).sum();
        assert!(
            (total - 100.0).abs() < PROB_TOLERANCE,
            "seed={} decision={} branch probabilities sum to {} (s1={:?} s2={:?})\nstate={}",
            seed,
            decision,
            total,
            a1,
            a2,
            before
        );

        let before_dd = damage_dealt_snapshot(&state);
        for (b_idx, branch) in branches.iter().enumerate() {
            assert_eq!(
                0,
                swap_count(branch, SideReference::SideOne) % 2,
                "seed={} decision={} branch={} non-canonical SideOne focus\nstate={}",
                seed,
                decision,
                b_idx,
                before
            );
            assert_eq!(
                0,
                swap_count(branch, SideReference::SideTwo) % 2,
                "seed={} decision={} branch={} non-canonical SideTwo focus\nstate={}",
                seed,
                decision,
                b_idx,
                before
            );
            state.apply_instructions(&branch.instruction_list);
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(
                before,
                state.serialize(),
                "seed={} decision={} branch={} apply+reverse mismatch\nstate={}",
                seed,
                decision,
                b_idx,
                before
            );
            assert_eq!(
                before_dd,
                damage_dealt_snapshot(&state),
                "seed={} decision={} branch={} apply+reverse damage_dealt mismatch\nstate={}",
                seed,
                decision,
                b_idx,
                before
            );
        }

        let chosen = pick_branch(&mut rng, &branches);
        state.apply_instructions(&chosen.instruction_list);

        for (side_label, side) in [("s1", &state.side_one), ("s2", &state.side_two)] {
            for (slot, pkmn) in side.pokemon.pkmn.iter().enumerate() {
                assert!(
                    pkmn.maxhp > 0 && pkmn.hp >= 0 && pkmn.hp <= pkmn.maxhp,
                    "seed={} decision={} {} pkmn[{}] invalid hp {}/{}\nstate={}",
                    seed,
                    decision,
                    side_label,
                    slot,
                    pkmn.hp,
                    pkmn.maxhp,
                    state.serialize()
                );
            }
        }

        let after = state.serialize();
        let reparsed = State::try_deserialize(&after).unwrap_or_else(|e| {
            panic!(
                "seed={} decision={} post-turn state failed try_deserialize ({})\nstate={}",
                seed, decision, e, after
            )
        });
        assert_eq!(
            after,
            reparsed.serialize(),
            "seed={} decision={} post-turn state serialization not canonical\nstate={}",
            seed,
            decision,
            after
        );
    }

    assert!(
        state.battle_is_over() != 0.0,
        "seed={} did not finish within {} decisions\nstate={}",
        seed,
        MAX_DECISIONS,
        state.serialize()
    );
}

// Defaults to 200 games in `--release` and 10 in debug; override with `POKE_SELFPLAY_GAMES`.
fn selfplay_game_count() -> usize {
    if let Ok(val) = std::env::var("POKE_SELFPLAY_GAMES") {
        if let Ok(n) = val.parse::<usize>() {
            return n;
        }
    }
    if cfg!(debug_assertions) {
        10
    } else {
        200
    }
}

#[test]
fn test_vgc_team_generator_invariants() {
    for i in 0..32u64 {
        let state = generate_vgc_state(VGC_SEED_BASE + i);
        assert!(state.team_preview);
        assert!(state.side_one.slot_b.is_some());
        assert!(state.side_two.slot_b.is_some());
        check_species_and_item_clauses(&state.side_one);
        check_species_and_item_clauses(&state.side_two);
        if MEGA_FORMAT {
            for side in [&state.side_one, &state.side_two] {
                let mega_users = side
                    .pokemon
                    .pkmn
                    .iter()
                    .filter(|p| p.id.mega_evolve_target(p.item).is_some())
                    .count();
                assert_eq!(1, mega_users);
            }
        }
    }
}

// Run with `--release` for the full 200-game suite (or set `POKE_SELFPLAY_GAMES=200`).
#[test]
fn test_doubles_selfplay() {
    let games = selfplay_game_count();
    for game in 0..games {
        run_selfplay_game(VGC_SEED_BASE + game as u64);
    }
}

// Golden single-active states copied from `.docs/doubles/golden/states/{gen9,champions}`.
const ONE_ACTIVE_ORACLE_STATES: &[(&str, &str)] = &[
    (
        "gen9/auroraveil_snow",
        "LAPRAS,100,WATER,ICE,WATER,ICE,220,250,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,AURORAVEIL;false;32,ICEBEAM;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SCIZOR,100,BUG,STEEL,BUG,STEEL,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/MACHAMP,100,FIGHTING,TYPELESS,FIGHTING,TYPELESS,200,200,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,101,NONE,0,0,1,CLOSECOMBAT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=FLAREON,100,FIRE,TYPELESS,FIRE,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/SNOW;5/NONE;0/false;0/false",
    ),
    (
        "gen9/choiceband_mortalspin_tailwind",
        "TYRANITAR,100,ROCK,DARK,ROCK,DARK,240,240,NONE,NONE,CHOICEBAND,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,MORTALSPIN;false;32,CRUNCH;false;32,EARTHQUAKE;false;32,NONE;false;32,false,false,NORMAL=SCIZOR,100,BUG,STEEL,BUG,STEEL,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;2;1;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/VENUSAUR,100,GRASS,POISON,GRASS,POISON,240,240,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,101,NONE,0,0,1,RAZORLEAF;false;32,TAILWIND;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=BLASTOISE,100,WATER,TYPELESS,WATER,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;3;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "gen9/faster_uturn_pivot",
        "SCIZOR,100,BUG,STEEL,BUG,STEEL,180,200,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,150,NONE,0,0,1,UTURN;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=BLASTOISE,100,WATER,TYPELESS,WATER,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,220,220,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,BODYSLAM;false;32,EARTHQUAKE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=CHARIZARD,100,FIRE,FLYING,FIRE,FLYING,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "gen9/hazards_magicguard_switch",
        "PIKACHU,100,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=CLEFABLE,100,FAIRY,TYPELESS,FAIRY,TYPELESS,100,100,MAGICGUARD,MAGICGUARD,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,ICEBEAM;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=CHARIZARD,100,FIRE,FLYING,FIRE,FLYING,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,EARTHQUAKE;false;32,CRUNCH;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;2;1;1;0;0;1;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/TYRANITAR,100,ROCK,DARK,ROCK,DARK,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,101,NONE,0,0,1,CRUNCH;false;32,EARTHQUAKE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=GENGAR,100,GHOST,POISON,GHOST,POISON,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,PSYCHIC;false;32,SHADOWBALL;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,BODYSLAM;false;32,EARTHQUAKE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "gen9/ruin_weaknesspolicy_reflect",
        "GARCHOMP,100,DRAGON,GROUND,DRAGON,GROUND,100,100,SWORDOFRUIN,SWORDOFRUIN,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,WATERGUN;false;32,CRUNCH;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=PIKACHU,100,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/CHARIZARD,100,FIRE,FLYING,FIRE,FLYING,260,260,NONE,NONE,WEAKNESSPOLICY,SERIOUS,85;85;85;85;85;85,100,100,100,100,101,NONE,0,0,1,FLAMETHROWER;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;3;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "gen9/trickroom_decrement",
        "SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,180,200,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,60,NONE,0,0,1,BODYSLAM;false;32,TRICKROOM;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=CLEFABLE,100,FAIRY,TYPELESS,FAIRY,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/ALAKAZAM,100,PSYCHIC,TYPELESS,PSYCHIC,TYPELESS,140,160,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,180,NONE,0,0,1,PSYCHIC;false;32,SHADOWBALL;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=JOLTEON,100,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/true;2/false",
    ),
    (
        "gen9/wish_futuresight_status",
        "ALAKAZAM,100,PSYCHIC,TYPELESS,PSYCHIC,TYPELESS,40,250,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,BURN,0,0,1,PSYCHIC;false;32,PROTECT;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=VAPOREON,100,WATER,TYPELESS,WATER,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=1=100=1=0=false=NONE=false=false=false=move:none=false/MACHAMP,100,FIGHTING,TYPELESS,FIGHTING,TYPELESS,220,250,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,101,TOXIC,0,0,1,CLOSECOMBAT;false;32,CRUNCH;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=TYRANITAR,100,ROCK,DARK,ROCK,DARK,100,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,85;85;85;85;85;85,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;2;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "champions/knockoff_champions_megastone",
        "PIKACHU,100,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,180,180,NONE,NONE,RAICHUNITEX,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,QUICKATTACK;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=DRAGONITE,100,DRAGON,FLYING,DRAGON,FLYING,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/TYRANITAR,100,ROCK,DARK,ROCK,DARK,240,240,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,101,NONE,0,0,1,KNOCKOFF;false;32,EARTHQUAKE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SCIZOR,100,BUG,STEEL,BUG,STEEL,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/SAND;3/NONE;0/false;0/false",
    ),
    (
        "champions/mega_venusaur_basic",
        "VENUSAUR,100,GRASS,POISON,GRASS,POISON,322,322,CHLOROPHYLL,CHLOROPHYLL,VENUSAURITE,SERIOUS,11;11;11;11;11;11,221,223,257,257,217,NONE,0,0,1,RAZORLEAF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=BLASTOISE,100,WATER,TYPELESS,WATER,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/CHARIZARD,100,FIRE,FLYING,FIRE,FLYING,260,260,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,101,NONE,0,0,1,FLAMETHROWER;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "champions/mega_manectric_intimidate",
        "MANECTRIC,100,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,302,302,LIGHTNINGROD,LIGHTNINGROD,MANECTITE,SERIOUS,11;11;11;11;11;11,207,177,267,177,267,NONE,0,0,1,THUNDERBOLT;false;32,FLAMETHROWER;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=SCIZOR,100,BUG,STEEL,BUG,STEEL,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/GYARADOS,100,WATER,FLYING,WATER,FLYING,300,300,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,101,NONE,0,0,1,EARTHQUAKE;false;32,CRUNCH;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=TYRANITAR,100,ROCK,DARK,ROCK,DARK,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
    (
        "champions/unseenfist_protect",
        "MACHAMP,100,FIGHTING,TYPELESS,FIGHTING,TYPELESS,220,220,UNSEENFIST,UNSEENFIST,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,TACKLE;false;32,CLOSECOMBAT;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=LAPRAS,100,WATER,ICE,WATER,ICE,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,SURF;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/SNORLAX,100,NORMAL,TYPELESS,NORMAL,TYPELESS,240,240,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,101,NONE,0,0,1,PROTECT;false;32,BODYSLAM;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=CLEFABLE,100,FAIRY,TYPELESS,FAIRY,TYPELESS,100,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,THUNDERBOLT;false;32,TACKLE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,11;11;11;11;11;11,100,100,100,100,100,NONE,0,0,1,NONE;false;32,NONE;false;32,NONE;false;32,NONE;false;32,false,false,NORMAL=0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=move:none=false/NONE;-1/NONE;0/false;0/false",
    ),
];

fn move_id_of(side: &Side, choice: MoveChoice) -> Option<Choices> {
    match choice {
        MoveChoice::Move(idx) | MoveChoice::MoveMega(idx) | MoveChoice::MoveTera(idx) => {
            Some(side.get_active_immutable().moves[&idx].id)
        }
        _ => None,
    }
}

// Skip cases where `docs/doubles.md` ("One-active oracle") documents intentional differences
// between the singles pair engine and the doubles turn queue.
fn is_documented_oracle_difference(state: &State, s1: MoveChoice, s2: MoveChoice) -> bool {
    if state.team_preview {
        return true;
    }
    let s1_switch = matches!(s1, MoveChoice::Switch(_));
    let s2_switch = matches!(s2, MoveChoice::Switch(_));
    // Speed-ordered switches vs singles' fixed SideOne-then-SideTwo switch order.
    if s1_switch && s2_switch {
        return true;
    }
    // Mega/Tera transformation ordering and Mega ties: singles runs Tera before Mega and breaks
    // Mega ties deterministically; gen6 uses pre-Mega Speed in doubles.
    let s1_mega = matches!(s1, MoveChoice::MoveMega(_));
    let s2_mega = matches!(s2, MoveChoice::MoveMega(_));
    let s1_tera = matches!(s1, MoveChoice::MoveTera(_));
    let s2_tera = matches!(s2, MoveChoice::MoveTera(_));
    if (s1_mega && s2_mega) || ((s1_mega || s2_mega) && (s1_tera || s2_tera)) {
        return true;
    }
    // Pursuit interception is gen4-7 in doubles; singles always intercepts regardless of gen.
    let s1_move = move_id_of(&state.side_one, s1);
    let s2_move = move_id_of(&state.side_two, s2);
    if (s1_move == Some(Choices::PURSUIT) && s2_switch)
        || (s2_move == Some(Choices::PURSUIT) && s1_switch)
    {
        return true;
    }
    // Pivot resume and recharge queue differences.
    if state.side_one.force_switch || state.side_two.force_switch {
        return true;
    }
    if matches!(s1, MoveChoice::None) || matches!(s2, MoveChoice::None) {
        return true;
    }
    false
}

fn coalesce_branches(branches: Vec<StateInstructions>) -> Vec<StateInstructions> {
    let mut out: Vec<StateInstructions> = Vec::with_capacity(branches.len());
    for branch in branches {
        if let Some(existing) = out
            .iter_mut()
            .find(|b| b.instruction_list == branch.instruction_list)
        {
            existing.percentage += branch.percentage;
        } else {
            out.push(branch);
        }
    }
    out
}

fn assert_branch_multisets_eq(
    label: &str,
    s1: MoveChoice,
    s2: MoveChoice,
    branch_on_damage: bool,
    singles: Vec<StateInstructions>,
    doubles: Vec<StateInstructions>,
) {
    let s_map = coalesce_branches(singles);
    let d_map = coalesce_branches(doubles);
    assert_eq!(
        s_map.len(),
        d_map.len(),
        "oracle branch count mismatch on {} (s1={:?}, s2={:?}, branch_on_damage={})\nsingles={:?}\ndoubles={:?}",
        label,
        s1,
        s2,
        branch_on_damage,
        s_map,
        d_map
    );
    for s_branch in &s_map {
        let matched = d_map
            .iter()
            .find(|d_branch| d_branch.instruction_list == s_branch.instruction_list);
        match matched {
            Some(d_branch) => assert!(
                (s_branch.percentage - d_branch.percentage).abs() < PROB_TOLERANCE,
                "oracle percentage mismatch on {} (s1={:?}, s2={:?}): singles={} doubles={}\nins={:?}",
                label,
                s1,
                s2,
                s_branch.percentage,
                d_branch.percentage,
                s_branch.instruction_list
            ),
            None => panic!(
                "oracle missing branch on {} (s1={:?}, s2={:?}, branch_on_damage={})\nexpected={:?}\ndoubles={:?}",
                label, s1, s2, branch_on_damage, s_branch, d_map
            ),
        }
    }
}

#[test]
fn test_one_active_oracle() {
    let mut rng = StdRng::seed_from_u64(ORACLE_SEED);
    let mut compared = 0usize;

    for (name, serialized) in ONE_ACTIVE_ORACLE_STATES {
        let mut state = State::try_deserialize(serialized)
            .unwrap_or_else(|e| panic!("oracle state {} failed to load: {}", name, e));
        let (s1_opts, s2_opts) = state.get_all_options();
        assert!(!s1_opts.is_empty() && !s2_opts.is_empty(), "{}", name);

        let mut pairs: Vec<(MoveChoice, MoveChoice)> = Vec::new();
        for &a1 in &s1_opts {
            for &a2 in &s2_opts {
                if !is_documented_oracle_difference(&state, a1, a2) {
                    pairs.push((a1, a2));
                }
            }
        }
        pairs.shuffle(&mut rng);

        for (i, (a1, a2)) in pairs.into_iter().take(ORACLE_SAMPLES_PER_STATE).enumerate() {
            let branch_on_damage = i % 2 == 1;
            let before = state.serialize();
            let singles =
                generate_instructions_from_move_pair(&mut state, &a1, &a2, branch_on_damage);
            assert_eq!(before, state.serialize());
            let wrap = |choice| {
                [
                    SlotChoice {
                        choice,
                        target: SlotTarget::None,
                    },
                    SlotChoice::NONE,
                ]
            };
            let doubles = doubles_turn(&mut state, &wrap(a1), &wrap(a2), branch_on_damage);
            assert_eq!(before, state.serialize());
            assert_branch_multisets_eq(name, a1, a2, branch_on_damage, singles, doubles);
            compared += 1;
        }
    }

    assert!(
        compared >= 40,
        "expected broad oracle coverage, got {}",
        compared
    );
}
