use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::instruction::StateInstructions;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonNature, PokemonType, Side, State,
};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

pub const VGC_SEED_BASE: u64 = 0xD00B_1E50_0000_0001;
pub const MAX_DECISIONS: usize = 300;
pub const MEGA_FORMAT: bool = cfg!(any(
    feature = "champions",
    feature = "gen6",
    feature = "gen7"
));

pub struct SpeciesTemplate {
    pub id: PokemonName,
    types: (PokemonType, PokemonType),
    ability: Abilities,
    item: Items,
    mega_item: Option<Items>,
    nature: PokemonNature,
    // Base stats from Showdown data/pokedex.ts (7aa073f).
    pub base_stats: [u16; 6],
    // Champions Stat Points: 0..=32 per stat, sum <= 66 (Showdown sim/team-validator.ts:1316).
    stat_points: [u8; 6],
    weight_kg: f32,
    tera_type: PokemonType,
    // (move_id, base_pp in Champions: Showdown data/moves.ts + data/mods/champions/moves.ts)
    pub moves: [(Choices, i8); 4],
}

fn nature_modifiers(nature: &PokemonNature) -> (Option<usize>, Option<usize>) {
    match nature {
        PokemonNature::ADAMANT => (Some(1), Some(3)),
        PokemonNature::JOLLY => (Some(5), Some(3)),
        PokemonNature::MODEST => (Some(3), Some(1)),
        PokemonNature::TIMID => (Some(5), Some(1)),
        PokemonNature::QUIET => (Some(3), Some(5)),
        _ => (None, None),
    }
}

pub fn calc_stats(
    base_stats: [u16; 6],
    evs: (u8, u8, u8, u8, u8, u8),
    nature: &PokemonNature,
) -> [i16; 6] {
    let ev_arr = [
        evs.0 as u16,
        evs.1 as u16,
        evs.2 as u16,
        evs.3 as u16,
        evs.4 as u16,
        evs.5 as u16,
    ];
    let (plus, minus) = nature_modifiers(nature);
    let mut stats = [0i16; 6];
    for i in 0..6 {
        let mut val = if cfg!(feature = "champions") {
            // Showdown data/mods/champions/scripts.ts:24-39
            if i == 0 {
                base_stats[0] + ev_arr[0] + 75
            } else {
                base_stats[i] + ev_arr[i] + 20
            }
        } else {
            let core = ((2 * base_stats[i] + 31 + (ev_arr[i] / 4)) * 50) / 100;
            if i == 0 {
                core + 60
            } else {
                core + 5
            }
        };
        if i > 0 {
            if plus == Some(i) {
                val = (val * 110) / 100;
            } else if minus == Some(i) {
                val = (val * 90) / 100;
            }
        }
        stats[i] = val as i16;
    }
    stats
}

pub fn champions_pp(base_pp: i8) -> i8 {
    // Showdown data/mods/champions/scripts.ts:4-8,41-43
    let capped = base_pp.min(20);
    (capped / 5 + 1) * 4
}

fn format_pp(base_pp: i8) -> i8 {
    if cfg!(feature = "champions") {
        champions_pp(base_pp)
    } else {
        (base_pp as i16 * 8 / 5) as i8
    }
}

fn format_evs(stat_points: [u8; 6]) -> (u8, u8, u8, u8, u8, u8) {
    if cfg!(feature = "champions") {
        (
            stat_points[0],
            stat_points[1],
            stat_points[2],
            stat_points[3],
            stat_points[4],
            stat_points[5],
        )
    } else {
        let mut out = [0u8; 6];
        let mut remaining: u16 = 508;
        for (i, &sp) in stat_points.iter().enumerate() {
            let raw = if sp == 0 {
                0
            } else {
                (8 * sp as u16 - 4).min(252)
            };
            let ev = raw.min(remaining);
            out[i] = ev as u8;
            remaining -= ev;
        }
        (out[0], out[1], out[2], out[3], out[4], out[5])
    }
}

// Legal Champions VGC 2026 Reg M-D pool verified against Showdown 7aa073f
// (data/mods/champions/{formats-data,items,learnsets,moves,scripts}.ts and data/pokedex.ts).
pub const MEGA_POOL: &[SpeciesTemplate] = &[
    SpeciesTemplate {
        id: PokemonName::CHARIZARD,
        types: (PokemonType::FIRE, PokemonType::FLYING),
        ability: Abilities::BLAZE,
        item: Items::CHARCOAL,
        mega_item: Some(Items::CHARIZARDITEY),
        nature: PokemonNature::TIMID,
        base_stats: [78, 84, 78, 109, 85, 100],
        stat_points: [1, 0, 1, 32, 0, 32],
        weight_kg: 90.5,
        tera_type: PokemonType::FIRE,
        moves: [
            (Choices::HEATWAVE, 10),
            (Choices::AIRSLASH, 15),
            (Choices::FLAMETHROWER, 15),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::KANGASKHAN,
        types: (PokemonType::NORMAL, PokemonType::TYPELESS),
        ability: Abilities::SCRAPPY,
        item: Items::EXPERTBELT,
        mega_item: Some(Items::KANGASKHANITE),
        nature: PokemonNature::JOLLY,
        base_stats: [105, 95, 80, 40, 80, 90],
        stat_points: [1, 32, 1, 0, 0, 32],
        weight_kg: 80.0,
        tera_type: PokemonType::NORMAL,
        moves: [
            (Choices::FAKEOUT, 10),
            (Choices::DOUBLEEDGE, 15),
            (Choices::SUCKERPUNCH, 5),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::METAGROSS,
        types: (PokemonType::STEEL, PokemonType::PSYCHIC),
        ability: Abilities::CLEARBODY,
        item: Items::WEAKNESSPOLICY,
        mega_item: Some(Items::METAGROSSITE),
        nature: PokemonNature::ADAMANT,
        base_stats: [80, 135, 130, 95, 90, 70],
        stat_points: [1, 32, 1, 0, 0, 32],
        weight_kg: 550.0,
        tera_type: PokemonType::STEEL,
        moves: [
            (Choices::BULLETPUNCH, 30),
            (Choices::METEORMASH, 10),
            (Choices::ZENHEADBUTT, 15),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::GARDEVOIR,
        types: (PokemonType::PSYCHIC, PokemonType::FAIRY),
        ability: Abilities::TRACE,
        item: Items::WISEGLASSES,
        mega_item: Some(Items::GARDEVOIRITE),
        nature: PokemonNature::TIMID,
        base_stats: [68, 65, 65, 125, 115, 80],
        stat_points: [1, 0, 1, 32, 0, 32],
        weight_kg: 48.4,
        tera_type: PokemonType::FAIRY,
        moves: [
            (Choices::HYPERVOICE, 10),
            (Choices::PSYCHIC, 10),
            (Choices::DAZZLINGGLEAM, 10),
            (Choices::PROTECT, 5),
        ],
    },
];

pub const STANDARD_POOL: &[SpeciesTemplate] = &[
    SpeciesTemplate {
        id: PokemonName::INCINEROAR,
        types: (PokemonType::FIRE, PokemonType::DARK),
        ability: Abilities::INTIMIDATE,
        item: Items::SITRUSBERRY,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        base_stats: [95, 115, 90, 80, 90, 60],
        stat_points: [32, 14, 2, 0, 16, 2],
        weight_kg: 83.0,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::FAKEOUT, 10),
            (Choices::FLAREBLITZ, 15),
            (Choices::DARKESTLARIAT, 10),
            (Choices::PARTINGSHOT, 20),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::RILLABOOM,
        types: (PokemonType::GRASS, PokemonType::TYPELESS),
        ability: Abilities::GRASSYSURGE,
        item: Items::ASSAULTVEST,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        base_stats: [100, 125, 90, 60, 70, 85],
        stat_points: [32, 16, 2, 0, 14, 2],
        weight_kg: 90.0,
        tera_type: PokemonType::GRASS,
        moves: [
            (Choices::FAKEOUT, 10),
            (Choices::GRASSYGLIDE, 20),
            (Choices::WOODHAMMER, 15),
            (Choices::UTURN, 20),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::WHIMSICOTT,
        types: (PokemonType::GRASS, PokemonType::FAIRY),
        ability: Abilities::PRANKSTER,
        item: Items::FOCUSSASH,
        mega_item: None,
        nature: PokemonNature::TIMID,
        base_stats: [60, 67, 85, 77, 75, 116],
        stat_points: [1, 0, 1, 32, 0, 32],
        weight_kg: 6.6,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::TAILWIND, 15),
            (Choices::MOONBLAST, 15),
            (Choices::ENERGYBALL, 10),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::FARIGIRAF,
        types: (PokemonType::NORMAL, PokemonType::PSYCHIC),
        ability: Abilities::ARMORTAIL,
        item: Items::COLBURBERRY,
        mega_item: None,
        nature: PokemonNature::QUIET,
        base_stats: [120, 90, 70, 110, 70, 60],
        stat_points: [32, 0, 16, 16, 2, 0],
        weight_kg: 160.0,
        tera_type: PokemonType::FAIRY,
        moves: [
            (Choices::TRICKROOM, 5),
            (Choices::PSYCHIC, 10),
            (Choices::HYPERVOICE, 10),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::GARCHOMP,
        types: (PokemonType::DRAGON, PokemonType::GROUND),
        ability: Abilities::ROUGHSKIN,
        item: Items::LIFEORB,
        mega_item: None,
        nature: PokemonNature::JOLLY,
        base_stats: [108, 130, 95, 80, 85, 102],
        stat_points: [1, 32, 1, 0, 0, 32],
        weight_kg: 95.0,
        tera_type: PokemonType::GROUND,
        moves: [
            (Choices::EARTHQUAKE, 10),
            (Choices::ROCKSLIDE, 10),
            (Choices::DRAGONCLAW, 15),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::DRAGONITE,
        types: (PokemonType::DRAGON, PokemonType::FLYING),
        ability: Abilities::MULTISCALE,
        item: Items::CHOICEBAND,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        base_stats: [91, 134, 95, 100, 100, 80],
        stat_points: [1, 32, 1, 0, 0, 32],
        weight_kg: 210.0,
        tera_type: PokemonType::NORMAL,
        moves: [
            (Choices::EXTREMESPEED, 5),
            (Choices::DRAGONCLAW, 15),
            (Choices::EARTHQUAKE, 10),
            (Choices::ROCKSLIDE, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::SCIZOR,
        types: (PokemonType::BUG, PokemonType::STEEL),
        ability: Abilities::TECHNICIAN,
        item: Items::ROCKYHELMET,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        base_stats: [70, 130, 100, 55, 80, 65],
        stat_points: [32, 32, 0, 0, 2, 0],
        weight_kg: 118.0,
        tera_type: PokemonType::STEEL,
        moves: [
            (Choices::BULLETPUNCH, 30),
            (Choices::UTURN, 20),
            (Choices::CLOSECOMBAT, 5),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::GENGAR,
        types: (PokemonType::GHOST, PokemonType::POISON),
        ability: Abilities::CURSEDBODY,
        item: Items::CHOICESPECS,
        mega_item: None,
        nature: PokemonNature::TIMID,
        base_stats: [60, 65, 60, 130, 75, 110],
        stat_points: [1, 0, 1, 32, 0, 32],
        weight_kg: 40.5,
        tera_type: PokemonType::GHOST,
        moves: [
            (Choices::SHADOWBALL, 15),
            (Choices::SLUDGEBOMB, 10),
            (Choices::ICYWIND, 15),
            (Choices::DAZZLINGGLEAM, 10),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::ROTOMWASH,
        types: (PokemonType::ELECTRIC, PokemonType::WATER),
        ability: Abilities::LEVITATE,
        item: Items::LUMBERRY,
        mega_item: None,
        nature: PokemonNature::MODEST,
        base_stats: [50, 65, 107, 105, 107, 86],
        stat_points: [32, 0, 2, 32, 0, 0],
        weight_kg: 0.3,
        tera_type: PokemonType::WATER,
        moves: [
            (Choices::THUNDERBOLT, 15),
            (Choices::HYDROPUMP, 5),
            (Choices::VOLTSWITCH, 20),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::TYRANITAR,
        types: (PokemonType::ROCK, PokemonType::DARK),
        ability: Abilities::SANDSTREAM,
        item: Items::CHOICESCARF,
        mega_item: None,
        nature: PokemonNature::JOLLY,
        base_stats: [100, 134, 110, 95, 100, 61],
        stat_points: [1, 32, 1, 0, 0, 32],
        weight_kg: 202.0,
        tera_type: PokemonType::DARK,
        moves: [
            (Choices::ROCKSLIDE, 10),
            (Choices::CRUNCH, 15),
            (Choices::EARTHQUAKE, 10),
            (Choices::KNOCKOFF, 20),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::AZUMARILL,
        types: (PokemonType::WATER, PokemonType::FAIRY),
        ability: Abilities::HUGEPOWER,
        item: Items::MYSTICWATER,
        mega_item: None,
        nature: PokemonNature::ADAMANT,
        base_stats: [100, 50, 80, 60, 80, 50],
        stat_points: [32, 32, 0, 0, 2, 0],
        weight_kg: 28.5,
        tera_type: PokemonType::WATER,
        moves: [
            (Choices::AQUAJET, 20),
            (Choices::PLAYROUGH, 10),
            (Choices::KNOCKOFF, 20),
            (Choices::PROTECT, 5),
        ],
    },
    SpeciesTemplate {
        id: PokemonName::TORKOAL,
        types: (PokemonType::FIRE, PokemonType::TYPELESS),
        ability: Abilities::DROUGHT,
        item: Items::LEFTOVERS,
        mega_item: None,
        nature: PokemonNature::QUIET,
        base_stats: [70, 85, 140, 85, 70, 20],
        stat_points: [32, 0, 2, 32, 0, 0],
        weight_kg: 80.4,
        tera_type: PokemonType::FIRE,
        moves: [
            (Choices::ERUPTION, 5),
            (Choices::HEATWAVE, 10),
            (Choices::EARTHPOWER, 10),
            (Choices::PROTECT, 5),
        ],
    },
];

fn build_pokemon(template: &SpeciesTemplate, use_mega_stone: bool) -> Pokemon {
    let mut pkmn = Pokemon::default();
    pkmn.id = template.id;
    pkmn.level = 50;
    pkmn.types = template.types;
    pkmn.base_types = template.types;
    pkmn.ability = template.ability;
    pkmn.base_ability = template.ability;
    pkmn.item = if use_mega_stone {
        template.mega_item.unwrap_or(template.item)
    } else {
        template.item
    };
    pkmn.nature = template.nature.clone();
    pkmn.evs = format_evs(template.stat_points);
    let stats = calc_stats(template.base_stats, pkmn.evs, &pkmn.nature);
    pkmn.hp = stats[0];
    pkmn.maxhp = stats[0];
    pkmn.attack = stats[1];
    pkmn.defense = stats[2];
    pkmn.special_attack = stats[3];
    pkmn.special_defense = stats[4];
    pkmn.speed = stats[5];
    pkmn.weight_kg = template.weight_kg;
    pkmn.tera_type = template.tera_type;
    for (slot, (choice, base_pp)) in [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ]
    .iter()
    .zip(template.moves.iter())
    {
        pkmn.replace_move(*slot, *choice);
        pkmn.moves[slot].pp = format_pp(*base_pp);
    }
    pkmn
}

fn generate_vgc_side(rng: &mut StdRng) -> Side {
    let mut picked: Vec<Pokemon> = Vec::with_capacity(6);
    if MEGA_FORMAT {
        let mega = &MEGA_POOL[rng.random_range(0..MEGA_POOL.len())];
        picked.push(build_pokemon(mega, true));
        let mut indices: Vec<usize> = (0..STANDARD_POOL.len()).collect();
        indices.shuffle(rng);
        for &idx in indices.iter().take(5) {
            picked.push(build_pokemon(&STANDARD_POOL[idx], false));
        }
    } else {
        let total = MEGA_POOL.len() + STANDARD_POOL.len();
        let mut indices: Vec<usize> = (0..total).collect();
        indices.shuffle(rng);
        for &idx in indices.iter().take(6) {
            let template = if idx < MEGA_POOL.len() {
                &MEGA_POOL[idx]
            } else {
                &STANDARD_POOL[idx - MEGA_POOL.len()]
            };
            picked.push(build_pokemon(template, false));
        }
    }
    picked.shuffle(rng);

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

pub fn generate_vgc_state(seed: u64) -> State {
    let mut rng = StdRng::seed_from_u64(seed);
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

pub fn game_rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed ^ 0xA5A5_5A5A_1234_5678)
}

pub fn pick_branch<'a>(
    rng: &mut StdRng,
    branches: &'a [StateInstructions],
) -> &'a StateInstructions {
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    let target = rng.random::<f32>() * total;
    let mut acc = 0.0f32;
    for branch in branches {
        acc += branch.percentage;
        if target < acc {
            return branch;
        }
    }
    branches.last().unwrap()
}
