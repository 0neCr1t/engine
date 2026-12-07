#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, side_action_from_string,
    side_action_to_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::doubles::turn::generate_instructions_from_side_actions as doubles_turn;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, SlotChoice, SlotTarget};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonNature, PokemonType, Side,
    SideReference, State,
};

const MAX_DECISIONS: usize = 300;
const PROB_TOLERANCE: f32 = 1e-3;
const SELFPLAY_SEED_BASE: u64 = 0xD00B_1E50_0000_0001;
const ORACLE_SEED: u64 = 0x0AAC_1E00_0000_0001;
const ORACLE_SAMPLES_PER_STATE: usize = 16;

const MEGA_FORMAT: bool = cfg!(any(
    feature = "champions",
    feature = "gen6",
    feature = "gen7"
));

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn gen_index(&mut self, len: usize) -> usize {
        (self.next_u64() as usize) % len
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_index(i + 1);
            slice.swap(i, j);
        }
    }
}

struct SpeciesTemplate {
    id: PokemonName,
    types: (PokemonType, PokemonType),
    ability: Abilities,
    item: Items,
    mega_item: Option<Items>,
    nature: PokemonNature,
    evs: [u8; 6],
    stats: [i16; 6],
    weight_kg: f32,
    tera_type: PokemonType,
    moves: [(Choices, i8); 4],
}

const MEGA_POOL: &[SpeciesTemplate] = &[
    SpeciesTemplate {
        id: PokemonName::CHARIZARD,
        types: (PokemonType::FIRE, PokemonType::FLYING),
        ability: Abilities::BLAZE,
        item: Items::CHARCOAL,
        mega_item: Some(Items::CHARIZARDITEY),
        nature: PokemonNature::TIMID,
        evs: [4, 0, 0, 252, 0, 252],
        stats: [153, 94, 98, 161, 105, 167],
        weight_kg: 90.5,
        tera_type: PokemonType::FIRE,
        moves: [
            (Choices::HEATWAVE, 16),
            (Choices::AIRSLASH, 16),
            (Choices::FLAMETHROWER, 16),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::KANGASKHAN,
        types: (PokemonType::NORMAL, PokemonType::TYPELESS),
        ability: Abilities::SCRAPPY,
        item: Items::EXPERTBELT,
        mega_item: Some(Items::KANGASKHANITE),
        nature: PokemonNature::JOLLY,
        evs: [4, 252, 0, 0, 0, 252],
        stats: [180, 147, 100, 54, 100, 156],
        weight_kg: 80.0,
        tera_type: PokemonType::NORMAL,
        moves: [
            (Choices::FAKEOUT, 16),
            (Choices::DOUBLEEDGE, 16),
            (Choices::SUCKERPUNCH, 8),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::METAGROSS,
        types: (PokemonType::STEEL, PokemonType::PSYCHIC),
        ability: Abilities::CLEARBODY,
        item: Items::CLEARAMULET,
        mega_item: Some(Items::METAGROSSITE),
        nature: PokemonNature::ADAMANT,
        evs: [4, 252, 0, 0, 0, 252],
        stats: [155, 205, 150, 103, 110, 122],
        weight_kg: 550.0,
        tera_type: PokemonType::STEEL,
        moves: [
            (Choices::BULLETPUNCH, 16),
            (Choices::METEORMASH, 16),
            (Choices::ZENHEADBUTT, 16),
            (Choices::PROTECT, 10),
        ],
    },
];

const STANDARD_POOL: &[SpeciesTemplate] = &[
    SpeciesTemplate {
        id: PokemonName::INCINEROAR,
        types: (PokemonType::FIRE, PokemonType::DARK),
        ability: Abilities::INTIMIDATE,
        item: Items::SITRUSBERRY,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        evs: [252, 116, 4, 0, 132, 4],
        stats: [202, 150, 110, 90, 110, 80],
        weight_kg: 83.0,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::FAKEOUT, 16),
            (Choices::FLAREBLITZ, 16),
            (Choices::KNOCKOFF, 16),
            (Choices::UTURN, 16),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::RILLABOOM,
        types: (PokemonType::GRASS, PokemonType::TYPELESS),
        ability: Abilities::GRASSYSURGE,
        item: Items::ASSAULTVEST,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        evs: [252, 116, 4, 0, 132, 4],
        stats: [207, 176, 110, 72, 90, 105],
        weight_kg: 90.0,
        tera_type: PokemonType::GRASS,
        moves: [
            (Choices::FAKEOUT, 16),
            (Choices::GRASSYGLIDE, 16),
            (Choices::WOODHAMMER, 16),
            (Choices::UTURN, 16),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::WHIMSICOTT,
        types: (PokemonType::GRASS, PokemonType::FAIRY),
        ability: Abilities::PRANKSTER,
        item: Items::FOCUSSASH,
        mega_item: None,
        nature: PokemonNature::TIMID,
        evs: [4, 0, 0, 252, 0, 252],
        stats: [135, 78, 105, 129, 95, 184],
        weight_kg: 6.6,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::TAILWIND, 10),
            (Choices::MOONBLAST, 16),
            (Choices::ENERGYBALL, 16),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::CRESSELIA,
        types: (PokemonType::PSYCHIC, PokemonType::TYPELESS),
        ability: Abilities::LEVITATE,
        item: Items::LEFTOVERS,
        mega_item: None,
        nature: PokemonNature::CALM,
        evs: [252, 0, 4, 0, 252, 0],
        stats: [227, 81, 140, 95, 178, 105],
        weight_kg: 85.6,
        tera_type: PokemonType::FAIRY,
        moves: [
            (Choices::TRICKROOM, 8),
            (Choices::PSYCHIC, 16),
            (Choices::ICEBEAM, 16),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::GARCHOMP,
        types: (PokemonType::DRAGON, PokemonType::GROUND),
        ability: Abilities::ROUGHSKIN,
        item: Items::LIFEORB,
        mega_item: None,
        nature: PokemonNature::JOLLY,
        evs: [4, 252, 0, 0, 0, 252],
        stats: [183, 182, 115, 90, 105, 169],
        weight_kg: 95.0,
        tera_type: PokemonType::GROUND,
        moves: [
            (Choices::EARTHQUAKE, 16),
            (Choices::ROCKSLIDE, 16),
            (Choices::DRAGONCLAW, 16),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::DRAGONITE,
        types: (PokemonType::DRAGON, PokemonType::FLYING),
        ability: Abilities::MULTISCALE,
        item: Items::CHOICEBAND,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        evs: [4, 252, 0, 0, 0, 252],
        stats: [166, 204, 115, 108, 120, 132],
        weight_kg: 210.0,
        tera_type: PokemonType::NORMAL,
        moves: [
            (Choices::EXTREMESPEED, 8),
            (Choices::DRAGONCLAW, 16),
            (Choices::EARTHQUAKE, 16),
            (Choices::ROCKSLIDE, 16),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::SCIZOR,
        types: (PokemonType::BUG, PokemonType::STEEL),
        ability: Abilities::TECHNICIAN,
        item: Items::ROCKYHELMET,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        evs: [252, 252, 0, 0, 4, 0],
        stats: [177, 200, 120, 67, 100, 85],
        weight_kg: 118.0,
        tera_type: PokemonType::STEEL,
        moves: [
            (Choices::BULLETPUNCH, 16),
            (Choices::UTURN, 16),
            (Choices::CLOSECOMBAT, 8),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::GENGAR,
        types: (PokemonType::GHOST, PokemonType::POISON),
        ability: Abilities::CURSEDBODY,
        item: Items::CHOICESPECS,
        mega_item: None,
        nature: PokemonNature::TIMID,
        evs: [4, 0, 0, 252, 0, 252],
        stats: [135, 76, 80, 182, 95, 178],
        weight_kg: 40.5,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::SHADOWBALL, 16),
            (Choices::SLUDGEBOMB, 16),
            (Choices::ICYWIND, 16),
            (Choices::DAZZLINGGLEAM, 16),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::ROTOMWASH,
        types: (PokemonType::ELECTRIC, PokemonType::WATER),
        ability: Abilities::LEVITATE,
        item: Items::LUMBERRY,
        mega_item: None,
        nature: PokemonNature::MODEST,
        evs: [252, 0, 0, 252, 4, 0],
        stats: [157, 76, 127, 172, 127, 106],
        weight_kg: 0.3,
        tera_type: PokemonType::WATER,
        moves: [
            (Choices::THUNDERBOLT, 16),
            (Choices::HYDROPUMP, 8),
            (Choices::VOLTSWITCH, 16),
            (Choices::PROTECT, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::TYRANITAR,
        types: (PokemonType::ROCK, PokemonType::DARK),
        ability: Abilities::SANDSTREAM,
        item: Items::CHOICESCARF,
        mega_item: None,
        nature: PokemonNature::JOLLY,
        evs: [4, 252, 0, 0, 0, 252],
        stats: [175, 186, 130, 103, 120, 124],
        weight_kg: 202.0,
        tera_type: PokemonType::DARK,
        moves: [
            (Choices::ROCKSLIDE, 16),
            (Choices::CRUNCH, 16),
            (Choices::EARTHQUAKE, 16),
            (Choices::KNOCKOFF, 16),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::AZUMARILL,
        types: (PokemonType::WATER, PokemonType::FAIRY),
        ability: Abilities::HUGEPOWER,
        item: Items::MYSTICWATER,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        evs: [252, 252, 0, 0, 4, 0],
        stats: [207, 112, 100, 72, 100, 70],
        weight_kg: 28.5,
        tera_type: PokemonType::WATER,
        moves: [
            (Choices::AQUAJET, 16),
            (Choices::PLAYROUGH, 16),
            (Choices::KNOCKOFF, 16),
            (Choices::PROTECT, 10),
        ],
    },
];

fn build_pokemon(template: &SpeciesTemplate, use_mega_stone: bool) -> Pokemon {
    let mut pkmn = Pokemon::default();
    pkmn.id = template.id;
    pkmn.level = 50;
    pkmn.types = template.types;
    pkmn.base_types = template.types;
    pkmn.hp = template.stats[0];
    pkmn.maxhp = template.stats[0];
    pkmn.ability = template.ability;
    pkmn.base_ability = template.ability;
    pkmn.item = if use_mega_stone {
        template.mega_item.unwrap_or(template.item)
    } else {
        template.item
    };
    pkmn.nature = template.nature.clone();
    let ev = |v: u8| {
        if cfg!(feature = "champions") {
            if v == 0 {
                0
            } else {
                ((v as u16 + 4) / 8) as u8
            }
        } else {
            v
        }
    };
    pkmn.evs = (
        ev(template.evs[0]),
        ev(template.evs[1]),
        ev(template.evs[2]),
        ev(template.evs[3]),
        ev(template.evs[4]),
        ev(template.evs[5]),
    );
    pkmn.attack = template.stats[1];
    pkmn.defense = template.stats[2];
    pkmn.special_attack = template.stats[3];
    pkmn.special_defense = template.stats[4];
    pkmn.speed = template.stats[5];
    pkmn.weight_kg = template.weight_kg;
    pkmn.tera_type = template.tera_type;
    for (slot, (choice, pp)) in [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ]
    .iter()
    .zip(template.moves.iter())
    {
        pkmn.replace_move(*slot, *choice);
        pkmn.moves[slot].pp = *pp;
    }
    pkmn
}

fn generate_vgc_side(rng: &mut Rng) -> Side {
    let mut picked: Vec<Pokemon> = Vec::with_capacity(6);
    if MEGA_FORMAT {
        let mega = &MEGA_POOL[rng.gen_index(MEGA_POOL.len())];
        picked.push(build_pokemon(mega, true));
        let mut indices: Vec<usize> = (0..STANDARD_POOL.len()).collect();
        rng.shuffle(&mut indices);
        for &idx in indices.iter().take(5) {
            picked.push(build_pokemon(&STANDARD_POOL[idx], false));
        }
    } else {
        let total = MEGA_POOL.len() + STANDARD_POOL.len();
        let mut indices: Vec<usize> = (0..total).collect();
        rng.shuffle(&mut indices);
        for &idx in indices.iter().take(6) {
            let template = if idx < MEGA_POOL.len() {
                &MEGA_POOL[idx]
            } else {
                &STANDARD_POOL[idx - MEGA_POOL.len()]
            };
            picked.push(build_pokemon(template, false));
        }
    }
    rng.shuffle(&mut picked);

    let mut side = Side::default();
    side.slot_b = Some(ActiveSlot {
        active_index: PokemonIndex::P1,
        ..ActiveSlot::default()
    });
    for (i, pkmn) in picked.into_iter().enumerate() {
        side.pokemon.pkmn[i] = pkmn;
    }
    side
}

fn generate_vgc_state(seed: u64) -> State {
    let mut rng = Rng::new(seed);
    let mut state = State::default();
    state.side_one = generate_vgc_side(&mut rng);
    state.side_two = generate_vgc_side(&mut rng);
    state.team_preview = true;
    let serialized = state.serialize();
    let loaded = State::try_deserialize(&serialized)
        .unwrap_or_else(|e| panic!("seed={} generated state failed codec: {}", seed, e));
    assert_eq!(serialized, loaded.serialize());
    loaded
}

fn check_species_and_item_clauses(side: &Side) {
    let roster = &side.pokemon.pkmn;
    for i in 0..roster.len() {
        assert_eq!(50, roster[i].level);
        assert!(roster[i].id != PokemonName::NONE);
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

fn pick_branch<'a>(rng: &mut Rng, branches: &'a [StateInstructions]) -> &'a StateInstructions {
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    let target = rng.next_f32() * total;
    let mut acc = 0.0f32;
    for branch in branches {
        acc += branch.percentage;
        if acc >= target {
            return branch;
        }
    }
    branches.last().unwrap()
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

fn run_selfplay_game(seed: u64) {
    let mut rng = Rng::new(seed ^ 0xA5A5_5A5A_1234_5678);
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

        let a1 = s1_opts[rng.gen_index(s1_opts.len())];
        let a2 = s2_opts[rng.gen_index(s2_opts.len())];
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
        let state = generate_vgc_state(SELFPLAY_SEED_BASE + i);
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
        run_selfplay_game(SELFPLAY_SEED_BASE + game as u64);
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
    let mut rng = Rng::new(ORACLE_SEED);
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
        rng.shuffle(&mut pairs);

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
