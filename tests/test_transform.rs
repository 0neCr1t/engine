#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
};
use poke_engine::engine::abilities::{transform_focused, Abilities};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use poke_engine::state::{ActiveSlot, PokemonSideCondition};
use poke_engine::state::{
    LastUsedMove, Move, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonType, SideReference, State,
};

const SPLASH: &str = "SPLASH;false;8";
const EMPTY: &str = "NONE;true;0";

fn set_moves(pokemon: &mut Pokemon, moves: [&str; 4]) {
    let [m0, m1, m2, m3] = moves.map(Move::deserialize);
    pokemon.moves.m0 = m0;
    pokemon.moves.m1 = m1;
    pokemon.moves.m2 = m2;
    pokemon.moves.m3 = m3;
}

fn mew_against(foe: PokemonName, foe_ability: Abilities) -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        for pokemon in side.pokemon.pkmn.iter_mut() {
            pokemon.hp = 100;
            set_moves(pokemon, [SPLASH, EMPTY, EMPTY, EMPTY]);
        }
    }
    let team = &mut state.side_one.pokemon.pkmn;
    team[0].id = PokemonName::MEW;
    team[0].speed = 200;
    set_moves(
        &mut team[0],
        ["TRANSFORM;false;16", "PSYCHIC;false;16", EMPTY, EMPTY],
    );
    team[1].id = PokemonName::PIKACHU;
    let foes = &mut state.side_two.pokemon.pkmn;
    foes[0].id = foe;
    foes[0].ability = foe_ability;
    foes[0].base_ability = foe_ability;
    foes[1].id = PokemonName::GENGAR;
    foes[1].attack = 77;
    state
}

#[cfg(feature = "doubles")]
fn in_doubles(mut state: State) -> State {
    for side in [&mut state.side_one, &mut state.side_two] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..Default::default()
        });
    }
    state
}

fn options(state: &State) -> Vec<String> {
    let (options, _) = root_get_all_side_options(state);
    options
        .iter()
        .map(|option| side_action_to_string(option, &state.side_one).to_lowercase())
        .collect()
}

fn play(state: &mut State, one: &str, two: &str) -> Vec<Instruction> {
    state.set_conditional_mechanics();
    turn(state, one, two)
}

fn turn(state: &mut State, one: &str, two: &str) -> Vec<Instruction> {
    let (ones, twos) = root_get_all_side_options(state);
    let one = ones
        .iter()
        .find(|x| side_action_to_string(x, &state.side_one).eq_ignore_ascii_case(one))
        .unwrap_or_else(|| panic!("{} not in {:?}", one, options(state)));
    let two = twos
        .iter()
        .find(|x| {
            twos.len() == 1 || side_action_to_string(x, &state.side_two).eq_ignore_ascii_case(two)
        })
        .unwrap_or_else(|| panic!("{} is not a legal foe action", two));
    let before = format!("{:?}", state);
    let mut branches = generate_instructions_from_side_actions(state, one, two, false);
    assert_eq!(format!("{:?}", state), before);
    let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.01, "{}", total);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        reload(&mut state.clone());
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    let taken = branches.swap_remove(0).instruction_list;
    state.apply_instructions(&taken);
    taken
}

fn reload(state: &mut State) {
    #[cfg(feature = "doubles")]
    let loaded = State::try_deserialize(&state.serialize()).unwrap();
    #[cfg(not(feature = "doubles"))]
    let loaded = State::deserialize(&state.serialize());
    assert_eq!(
        loaded.serialize().replace("=NONE:", "="),
        state.serialize().replace("=NONE:", "=")
    );
    *state = loaded;
}

fn move_text(pokemon: &Pokemon) -> Vec<String> {
    pokemon.moves.into_iter().map(Move::serialize).collect()
}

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
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::DITTO;
    state.side_one.get_active().moves.m0 = Move::deserialize("TRANSFORM;false;16");
    state.side_one.pokemon.pkmn[1].id = PokemonName::PIKACHU;
    state.side_one.pokemon.pkmn[1].hp = 100;
    state.side_two.get_active().id = PokemonName::PIKACHU;
    state.side_two.get_active().attack = 177;
    state.side_two.get_active().moves.m0 = Move::deserialize("SPLASH;false;8");
    play(&mut state, "transform", "splash");
    assert_eq!(state.side_one.get_active_immutable().attack, 177);
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 5);
    reload(&mut state);
    state.side_one.get_active().moves.m0.pp = 1;
    play(&mut state, "pikachu", "splash");
    let original = &state.side_one.pokemon.pkmn[0];
    assert_eq!(original.id, PokemonName::DITTO);
    assert_eq!(original.moves.m0.pp, 15);
    assert_eq!(original.attack, 100);
    assert!(original.transform_original.is_none());
}

#[cfg(feature = "doubles")]
#[test]
fn doubles_transform_ally_uses_real_foes_for_copied_ability() {
    let mut state = in_doubles(State::default());
    for side in [&mut state.side_one, &mut state.side_two] {
        side.pokemon.pkmn[0].id = PokemonName::DITTO;
        side.pokemon.pkmn[1].id = PokemonName::PIKACHU;
        side.pokemon.pkmn[0].moves.m0 = Move::deserialize("SPLASH;false;8");
        side.pokemon.pkmn[1].moves.m0 = Move::deserialize("SPLASH;false;8");
    }
    state.side_one.pokemon.pkmn[0].moves.m0 = Move::deserialize("TRANSFORM;false;8");
    state.side_one.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    play(&mut state, "transform,-2;splash", "splash;splash");
    assert_eq!(
        state.side_one.get_active_immutable().ability,
        Abilities::INTIMIDATE
    );
    assert_eq!(state.side_two.attack_boost, -1);
    assert_eq!(state.side_two.slot_b.as_ref().unwrap().attack_boost, -1);
    assert_eq!(state.side_one.slot_b.as_ref().unwrap().attack_boost, 0);
}

fn ditto_on_the_bench(foe: PokemonName, foe_ability: Abilities) -> State {
    let mut state = mew_against(foe, foe_ability);
    let ditto = &mut state.side_one.pokemon.pkmn[1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
    set_moves(ditto, ["TRANSFORM;true;2", EMPTY, EMPTY, EMPTY]);
    state
}

#[test]
fn imposter_switch_in_copies_moves_and_restores() {
    let mut state = ditto_on_the_bench(PokemonName::PIKACHU, Abilities::NONE);
    state.side_two.get_active().attack = 177;
    play(&mut state, "ditto", "splash");
    let ditto = state.side_one.get_active_immutable();
    assert_eq!(ditto.id, PokemonName::PIKACHU);
    assert_eq!(ditto.attack, 177);
    assert_eq!(move_text(ditto)[0], "SPLASH;false;5");
    reload(&mut state);
    play(&mut state, "mew", "splash");
    let ditto = &state.side_one.pokemon.pkmn[1];
    assert_eq!(ditto.id, PokemonName::DITTO);
    assert_eq!(ditto.ability, Abilities::IMPOSTER);
    assert_eq!(move_text(ditto)[0], "TRANSFORM;false;2");
}

#[test]
fn choice_lock_does_not_survive_transform() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    state.side_one.get_active().item = Items::CHOICESCARF;
    set_moves(
        state.side_two.get_active(),
        [SPLASH, "HARDEN;false;8", EMPTY, EMPTY],
    );
    play(&mut state, "transform", "splash");
    assert!(options(&state).contains(&"harden".to_string()));
    play(&mut state, "splash", "splash");
    assert!(!options(&state).contains(&"harden".to_string()));
    reload(&mut state);
    play(&mut state, "pikachu", "splash");
    let mew = &state.side_one.pokemon.pkmn[0];
    assert_eq!(
        move_text(mew),
        [
            "TRANSFORM;false;15",
            "PSYCHIC;false;16",
            "NONE;false;0",
            "NONE;false;0"
        ]
    );
    play(&mut state, "mew", "splash");
    assert!(options(&state).contains(&"psychic".to_string()));
}

#[cfg(feature = "doubles")]
#[test]
fn choice_lock_does_not_survive_transform_in_doubles() {
    let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
    state.side_one.get_active().item = Items::CHOICESCARF;
    state.side_one.pokemon.pkmn[2].id = PokemonName::GENGAR;
    play(&mut state, "transform,0;splash", "splash;splash");
    reload(&mut state);
    play(&mut state, "switch gengar;splash", "splash;splash");
    assert_eq!(
        move_text(&state.side_one.pokemon.pkmn[0])[..2],
        ["TRANSFORM;false;15", "PSYCHIC;false;16"]
    );
}

fn transform_chain(
    mut state: State,
    first: [&str; 2],
    foe_switch: [&str; 2],
    second: [&str; 2],
    leave: [&str; 2],
) {
    set_moves(
        &mut state.side_two.pokemon.pkmn[0],
        [SPLASH, "TRANSFORM;false;8", EMPTY, EMPTY],
    );
    state.side_one.pokemon.pkmn[0].attack = 111;
    state.side_two.pokemon.pkmn[2].id = PokemonName::ALAKAZAM;
    state.side_two.pokemon.pkmn[2].attack = 77;
    let start = format!("{:?}", state);
    let mut taken = Vec::new();
    taken.extend(play(&mut state, first[0], first[1]));
    assert_eq!(state.side_one.pokemon.pkmn[0].id, PokemonName::SMEARGLE);
    let mut resumed = state.clone();
    reload(&mut resumed);
    for state in [&mut state, &mut resumed] {
        let mut taken_here = Vec::new();
        let mid = format!("{:?}", state);
        taken_here.extend(play(state, foe_switch[0], foe_switch[1]));
        taken_here.extend(play(state, second[0], second[1]));
        let mew = &state.side_one.pokemon.pkmn[0];
        if cfg!(feature = "gen4") {
            assert_eq!(mew.id, PokemonName::ALAKAZAM);
            assert_eq!(mew.attack, 77);
        } else {
            assert_eq!(mew.id, PokemonName::SMEARGLE);
        }
        let original = mew.transform_original.as_ref().unwrap();
        assert_eq!(original.id, PokemonName::MEW);
        assert_eq!(original.attack, 111);
        taken_here.extend(play(state, leave[0], leave[1]));
        let mew = &state.side_one.pokemon.pkmn[0];
        assert_eq!(mew.id, PokemonName::MEW);
        assert_eq!(mew.attack, 111);
        assert!(mew.transform_original.is_none());
        assert_eq!(
            move_text(mew)[..2],
            ["TRANSFORM;false;15", "PSYCHIC;false;16"]
        );
        state.reverse_instructions(&taken_here);
        assert_eq!(format!("{:?}", state), mid);
    }
    state.reverse_instructions(&taken);
    assert_eq!(format!("{:?}", state), start);
}

#[test]
fn second_transform_keeps_the_first_original() {
    transform_chain(
        mew_against(PokemonName::SMEARGLE, Abilities::NONE),
        ["transform", "splash"],
        ["splash", "alakazam"],
        ["transform", "splash"],
        ["pikachu", "splash"],
    );
}

#[cfg(feature = "doubles")]
#[test]
fn second_transform_keeps_the_first_original_in_doubles() {
    let mut state = in_doubles(mew_against(PokemonName::SMEARGLE, Abilities::NONE));
    state.side_one.pokemon.pkmn[2].id = PokemonName::RAICHU;
    transform_chain(
        state,
        ["transform,0;splash", "splash;splash"],
        ["splash;splash", "switch alakazam;splash"],
        ["transform,0;splash", "splash;splash"],
        ["switch raichu;splash", "splash;splash"],
    );
}

#[test]
fn copied_intimidate_starts_in_singles() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::INTIMIDATE);
    play(&mut state, "transform", "splash");
    assert_eq!(state.side_two.attack_boost, -1);

    let mut state = mew_against(PokemonName::PIKACHU, Abilities::INTIMIDATE);
    state.side_one.get_active().ability = Abilities::INTIMIDATE;
    play(&mut state, "transform", "splash");
    let restarts = cfg!(feature = "gen4");
    assert_eq!(state.side_two.attack_boost, -i8::from(restarts));
}

#[cfg(feature = "doubles")]
#[test]
fn copied_intimidate_starts_in_doubles_only_when_the_ability_changes() {
    for (own, expected) in [
        (Abilities::NONE, -1),
        (Abilities::INTIMIDATE, -i8::from(cfg!(feature = "gen4"))),
    ] {
        let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::INTIMIDATE));
        state.side_one.pokemon.pkmn[0].ability = own;
        play(&mut state, "transform,0;splash", "splash;splash");
        assert_eq!(state.side_two.attack_boost, expected);
        let slot_b = state.side_two.slot_b.as_ref().unwrap();
        assert_eq!(slot_b.attack_boost, expected);
    }
}

#[test]
fn copied_boosts_ignore_contrary_and_keep_the_cap() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::CONTRARY);
    state.side_one.speed_boost = 3;
    state.side_two.attack_boost = 1;
    state.side_two.defense_boost = -2;
    state.side_two.evasion_boost = 1;
    play(&mut state, "transform", "splash");
    let side = &state.side_one;
    assert_eq!(
        [
            side.attack_boost,
            side.defense_boost,
            side.speed_boost,
            side.evasion_boost
        ],
        [1, -2, 0, 1]
    );

    for ability in [Abilities::INTREPIDSWORD, Abilities::DAUNTLESSSHIELD] {
        let mut state = mew_against(PokemonName::PIKACHU, ability);
        state.side_two.attack_boost = 6;
        state.side_two.defense_boost = 6;
        play(&mut state, "transform", "splash");
        assert_eq!(state.side_one.attack_boost, 6);
        assert_eq!(state.side_one.defense_boost, 6);
    }
}

#[test]
fn copied_critical_volatiles_depend_on_the_generation() {
    use PokemonVolatileStatus::{FOCUSENERGY, LASERFOCUS};
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    state.side_one.volatile_statuses.insert(LASERFOCUS);
    state.side_two.volatile_statuses.insert(FOCUSENERGY);
    play(&mut state, "transform", "splash");
    let copies = !cfg!(any(feature = "gen4", feature = "gen5"));
    let volatiles = &state.side_one.volatile_statuses;
    assert_eq!(volatiles.contains(&FOCUSENERGY), copies);
    assert_eq!(volatiles.contains(&LASERFOCUS), !copies);
}

#[test]
fn copied_disguise_does_not_block_damage() {
    let mut state = mew_against(PokemonName::MIMIKYU, Abilities::DISGUISE);
    set_moves(
        state.side_two.get_active(),
        ["SEISMICTOSS;false;8", EMPTY, EMPTY, EMPTY],
    );
    state.side_one.get_active().hp = 200;
    state.side_one.get_active().maxhp = 200;
    play(&mut state, "transform", "seismictoss");
    let mew = state.side_one.get_active_immutable();
    assert_eq!(mew.id, PokemonName::MIMIKYU);
    assert_eq!(mew.hp, 100);
    assert_eq!(mew.ability, Abilities::DISGUISE);
}

#[test]
fn transformed_user_keeps_the_copied_forme() {
    for (id, ability) in [
        (PokemonName::WISHIWASHI, Abilities::SCHOOLING),
        (PokemonName::MINIOR, Abilities::SHIELDSDOWN),
        (PokemonName::MORPEKO, Abilities::HUNGERSWITCH),
    ] {
        let mut state = mew_against(id, ability);
        state.side_two.get_active().hp = 1;
        let foe_speed = state.side_two.get_active_immutable().speed;
        play(&mut state, "transform", "splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.id, id);
        assert_eq!(mew.speed, foe_speed);
        reload(&mut state);
        play(&mut state, "pikachu", "splash");
        assert_eq!(state.side_one.pokemon.pkmn[0].id, PokemonName::MEW);
    }
}

#[test]
fn copied_field_abilities_stay_inert() {
    let mut state = mew_against(PokemonName::WEEZING, Abilities::NEUTRALIZINGGAS);
    state.side_two.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    play(&mut state, "transform", "splash");
    play(&mut state, "splash", "gengar");
    assert_eq!(state.side_one.attack_boost, -1);

    let mut state = mew_against(PokemonName::FLUTTERMANE, Abilities::PROTOSYNTHESIS);
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 5;
    state.side_two.get_active().special_attack = 180;
    play(&mut state, "transform", "splash");
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA));
}

#[cfg(feature = "doubles")]
#[test]
fn copied_neutralizing_gas_leaves_quietly_in_doubles() {
    let mut state = in_doubles(mew_against(
        PokemonName::WEEZING,
        Abilities::NEUTRALIZINGGAS,
    ));
    state.side_one.pokemon.pkmn[2].id = PokemonName::RAICHU;
    state.side_two.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon.pkmn[2].id = PokemonName::ALAKAZAM;
    play(&mut state, "transform,0;splash", "splash;splash");
    play(&mut state, "splash;splash", "switch alakazam;splash");
    let lowered = state.side_one.slot_b.as_ref().unwrap().attack_boost;
    play(&mut state, "switch raichu;splash", "splash;splash");
    let slot_b = state.side_one.slot_b.as_ref().unwrap();
    assert_eq!(slot_b.attack_boost, lowered);
}

#[cfg(any(feature = "gen6", feature = "gen7", feature = "champions"))]
#[test]
fn transformed_user_cannot_mega_evolve() {
    let mut state = mew_against(PokemonName::VENUSAUR, Abilities::NONE);
    state.side_one.get_active().item = Items::VENUSAURITE;
    play(&mut state, "transform", "splash");
    assert!(!options(&state).contains(&"splash-mega".to_string()));
    state.side_two.get_active().item = Items::VENUSAURITE;
    play(&mut state, "splash", "splash-mega");
}

#[test]
fn transform_never_misses() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    state.side_one.accuracy_boost = -6;
    state.side_two.evasion_boost = 6;
    #[cfg(feature = "doubles")]
    let states = [(state.clone(), false), (in_doubles(state), true)];
    #[cfg(not(feature = "doubles"))]
    let states = [(state, false)];
    for (mut state, doubles) in states {
        let (one, two) = if doubles {
            ("transform,0;splash", "splash;splash")
        } else {
            ("transform", "splash")
        };
        let (ones, twos) = root_get_all_side_options(&state);
        let find = |text: &str, side: &poke_engine::state::Side, x: &_| {
            side_action_to_string(x, side).eq_ignore_ascii_case(text)
        };
        let one = ones.iter().find(|x| find(one, &state.side_one, x));
        let two = twos.iter().find(|x| find(two, &state.side_two, x));
        let (one, two) = (one.unwrap(), two.unwrap());
        let branches = generate_instructions_from_side_actions(&mut state, one, two, false);
        for branch in &branches {
            state.apply_instructions(&branch.instruction_list);
            let mew = state.side_one.get_active_immutable();
            assert_eq!(mew.id, PokemonName::PIKACHU);
            state.reverse_instructions(&branch.instruction_list);
        }
        let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
        assert_eq!(total, 100.0);
    }
}

#[test]
fn copied_moves_have_at_most_their_own_pp() {
    let mut state = mew_against(PokemonName::SMEARGLE, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        [
            SPLASH,
            "SKETCH;true;1",
            "REVIVALBLESSING;false;0",
            "NONE;true;0",
        ],
    );
    play(&mut state, "transform", "splash");
    assert_eq!(
        move_text(state.side_one.get_active_immutable()),
        [
            "SPLASH;false;5",
            "SKETCH;false;1",
            "REVIVALBLESSING;false;1",
            "NONE;true;0"
        ]
    );
}

fn encore_foe() -> State {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        [SPLASH, "ENCORE;false;8", "HARDEN;false;8", EMPTY],
    );
    state
}

fn encored(state: &State) -> bool {
    state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENCORE)
}

#[test]
fn encore_cannot_lock_transform_into_a_copied_move() {
    let mut state = encore_foe();
    play(&mut state, "transform", "encore");
    assert_eq!(
        state.side_one.last_used_move,
        LastUsedMove::Move(PokemonMoveIndex::M0)
    );
    assert!(!encored(&state));
    reload(&mut state);
    play(&mut state, "splash", "encore");
    assert!(encored(&state));
    assert_eq!(options(&state)[0], "splash");
    assert!(!options(&state).contains(&"harden".to_string()));
    reload(&mut state);
    play(&mut state, "pikachu", "splash");
    assert!(!encored(&state));
}

#[test]
fn encore_fails_against_a_failed_transform() {
    let mut state = encore_foe();
    state.side_two.get_active().transform_original = Some(Box::new(
        state.side_two.get_active_immutable().transform_data(),
    ));
    play(&mut state, "transform", "encore");
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::MEW);
    assert!(!encored(&state));
}

#[test]
fn encore_fails_against_an_empty_copied_slot() {
    let mut state = mew_against(PokemonName::SNORLAX, Abilities::NONE);
    set_moves(
        state.side_one.get_active(),
        ["PSYCHIC;false;16", "TRANSFORM;false;16", EMPTY, EMPTY],
    );
    set_moves(
        state.side_two.get_active(),
        ["ENCORE;false;8", EMPTY, EMPTY, EMPTY],
    );
    #[cfg(feature = "doubles")]
    {
        let mut state = in_doubles(state.clone());
        play(&mut state, "transform,0;splash", "encore,0;splash");
        assert!(!encored(&state));
    }
    play(&mut state, "transform", "encore");
    assert!(!encored(&state));
    assert_eq!(options(&state)[0], "encore");
}

#[test]
fn reloading_keeps_the_mechanics_of_the_original_moves() {
    for (name, foe_move) in [
        ("encore", "harden"),
        ("counter", "tackle"),
        ("focuspunch", "tackle"),
    ] {
        let mut state = mew_against(PokemonName::SNORLAX, Abilities::NONE);
        let own_move = format!("{};false;8", name.to_uppercase());
        set_moves(
            state.side_one.get_active(),
            ["TRANSFORM;false;16", &own_move, EMPTY, EMPTY],
        );
        set_moves(
            state.side_two.get_active(),
            [SPLASH, "HARDEN;false;8", "TACKLE;false;8", EMPTY],
        );
        play(&mut state, "transform", "splash");
        let mut reloaded = state.clone();
        reload(&mut reloaded);
        for (one, two) in [("pikachu", "harden"), ("mew", "harden"), (name, foe_move)] {
            for state in [&mut state, &mut reloaded] {
                turn(state, one, two);
            }
            assert_eq!(
                reloaded.serialize().replace("=NONE:", "="),
                state.serialize().replace("=NONE:", "="),
                "{}",
                name
            );
        }
        let foe = &state.side_two;
        assert_eq!(
            foe.volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE),
            name == "encore"
        );
        assert_eq!(foe.get_active_immutable().hp < 100, name == "counter");
    }
}

#[test]
fn entry_boosts_without_transform_ignore_the_cap_and_skip_fainted_entrants() {
    for ability in [Abilities::INTREPIDSWORD, Abilities::DAUNTLESSSHIELD] {
        for (boost, hp, stealth_rock) in [(6, 100, 0), (0, 1, 1)] {
            let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
            let side = &mut state.side_one;
            side.pokemon.pkmn[1].ability = ability;
            side.pokemon.pkmn[1].hp = hp;
            side.attack_boost = boost;
            side.defense_boost = boost;
            side.baton_passing = boost > 0;
            side.force_switch = boost > 0;
            side.side_conditions.stealth_rock = stealth_rock;
            let foe = if boost > 0 {
                MoveChoice::None
            } else {
                MoveChoice::Move(PokemonMoveIndex::M0)
            };
            let before = format!("{:?}", state);
            let branches = generate_instructions_from_move_pair(
                &mut state,
                &MoveChoice::Switch(PokemonIndex::P1),
                &foe,
                false,
            );
            assert_eq!(branches.len(), 1);
            state.apply_instructions(&branches[0].instruction_list);
            let side = &state.side_one;
            let raise = if stealth_rock > 0 { 0 } else { 1 };
            let boosted = if ability == Abilities::INTREPIDSWORD {
                (boost + raise, boost)
            } else {
                (boost, boost + raise)
            };
            assert_eq!((side.attack_boost, side.defense_boost), boosted);
            assert_eq!(side.get_active_immutable().hp == 0, stealth_rock > 0);
            state.reverse_instructions(&branches[0].instruction_list);
            assert_eq!(format!("{:?}", state), before);
        }
    }
}

#[cfg(feature = "gen9")]
#[test]
fn copied_blood_moon_is_selectable_until_it_is_used() {
    let mut state = mew_against(PokemonName::URSALUNABLOODMOON, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        ["BLOODMOON;false;8", SPLASH, EMPTY, EMPTY],
    );
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;
    play(&mut state, "transform", "splash");
    assert!(options(&state).contains(&"bloodmoon".to_string()));
    play(&mut state, "bloodmoon", "splash");
    assert!(!options(&state).contains(&"bloodmoon".to_string()));
}

#[test]
fn taunt_restricts_the_copied_moves() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        [SPLASH, "TACKLE;false;8", "TAUNT;false;8", EMPTY],
    );
    play(&mut state, "transform", "taunt");
    assert_eq!(options(&state)[0], "tackle");
    play(&mut state, "pikachu", "splash");
    assert_eq!(
        move_text(&state.side_one.pokemon.pkmn[0])[..2],
        ["TRANSFORM;false;15", "PSYCHIC;false;16"]
    );
}

#[test]
fn transform_and_imposter_check_the_target() {
    let substitute: fn(&mut State) = |state| {
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_two.substitute_health = 25;
    };
    let transformed: fn(&mut State) = |state| {
        let foe = state.side_two.get_active();
        foe.transform_original = Some(Box::new(foe.transform_data()));
    };
    for (prepare, copies) in [(substitute, cfg!(feature = "gen4")), (transformed, false)] {
        let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
        prepare(&mut state);
        play(&mut state, "transform", "splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.transform_original.is_some(), copies);
        assert_eq!(mew.id == PokemonName::PIKACHU, copies);

        let mut state = ditto_on_the_bench(PokemonName::PIKACHU, Abilities::NONE);
        prepare(&mut state);
        play(&mut state, "ditto", "splash");
        let ditto = state.side_one.get_active_immutable();
        assert_eq!(ditto.transform_original.is_some(), copies);
    }
}

#[test]
fn transform_does_not_reach_a_semi_invulnerable_target() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DIG);
    set_moves(
        state.side_two.get_active(),
        ["DIG;false;8", EMPTY, EMPTY, EMPTY],
    );
    play(&mut state, "transform", "dig");
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::MEW);
}

#[test]
fn psychic_terrain_blocks_a_prankster_transform() {
    for (ability, foe_type, copies) in [
        (Abilities::PRANKSTER, PokemonType::ELECTRIC, false),
        (Abilities::PRANKSTER, PokemonType::FLYING, true),
        (Abilities::NONE, PokemonType::ELECTRIC, true),
    ] {
        let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
        state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
        state.terrain.turns_remaining = 5;
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().types.0 = foe_type;
        play(&mut state, "transform", "splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.id == PokemonName::PIKACHU, copies);
    }
}

#[cfg(feature = "doubles")]
#[test]
fn singles_states_ignore_the_doubles_transformed_volatile() {
    for foe_has_it in [false, true] {
        let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
        let side = if foe_has_it {
            &mut state.side_two
        } else {
            &mut state.side_one
        };
        side.volatile_statuses
            .insert(PokemonVolatileStatus::TRANSFORMED);
        play(&mut state, "transform", "splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.id, PokemonName::PIKACHU);
    }
}

#[cfg(feature = "gen9")]
#[test]
fn good_as_gold_blocks_transform() {
    let mut state = mew_against(PokemonName::GHOLDENGO, Abilities::GOODASGOLD);
    play(&mut state, "transform", "splash");
    assert_eq!(state.side_one.get_active_immutable().id, PokemonName::MEW);
}

#[test]
fn imposter_does_not_start_after_fainting_to_hazards() {
    let mut state = ditto_on_the_bench(PokemonName::PIKACHU, Abilities::INTIMIDATE);
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_one.pokemon.pkmn[1].hp = 1;
    play(&mut state, "ditto", "splash");
    let ditto = state.side_one.get_active_immutable();
    assert_eq!(ditto.hp, 0);
    assert_eq!(ditto.id, PokemonName::DITTO);
    assert_eq!(state.side_two.attack_boost, 0);
}

#[test]
fn a_type_change_before_transform_is_not_restored() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    let mew = state.side_one.get_active();
    mew.base_types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
    mew.types = (PokemonType::WATER, PokemonType::TYPELESS);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TYPECHANGE);
    play(&mut state, "transform", "splash");
    reload(&mut state);
    play(&mut state, "pikachu", "splash");
    let mew = &state.side_one.pokemon.pkmn[0];
    assert_eq!(mew.types, (PokemonType::PSYCHIC, PokemonType::TYPELESS));
}

#[test]
fn fainting_while_transformed_restores_on_replacement() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        ["SEISMICTOSS;false;8", EMPTY, EMPTY, EMPTY],
    );
    let start = format!("{:?}", state);
    let mut taken = play(&mut state, "transform", "seismictoss");
    assert_eq!(state.side_one.get_active_immutable().hp, 0);
    taken.extend(play(&mut state, "pikachu", "splash"));
    let mew = &state.side_one.pokemon.pkmn[0];
    assert_eq!(mew.id, PokemonName::MEW);
    assert_eq!(
        move_text(mew)[..2],
        ["TRANSFORM;false;15", "PSYCHIC;false;16"]
    );
    state.reverse_instructions(&taken);
    assert_eq!(format!("{:?}", state), start);
}

#[test]
fn baton_pass_passes_copied_boosts_and_restores_the_user() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    set_moves(
        state.side_two.get_active(),
        [SPLASH, "BATONPASS;false;8", EMPTY, EMPTY],
    );
    state.side_two.attack_boost = 2;
    let start = format!("{:?}", state);
    let mut taken = play(&mut state, "transform", "splash");
    taken.extend(play(&mut state, "batonpass", "splash"));
    taken.extend(play(&mut state, "pikachu", "splash"));
    assert_eq!(state.side_one.attack_boost, 2);
    let mew = &state.side_one.pokemon.pkmn[0];
    assert_eq!(mew.id, PokemonName::MEW);
    assert_eq!(
        move_text(mew)[..2],
        ["TRANSFORM;false;15", "PSYCHIC;false;16"]
    );
    state.reverse_instructions(&taken);
    assert_eq!(format!("{:?}", state), start);
}

#[cfg(feature = "doubles")]
#[test]
fn malformed_snapshots_are_errors() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    play(&mut state, "transform", "splash");
    let text = state.serialize();
    let snapshot = state.side_one.get_active_immutable().serialize();
    let snapshot = snapshot.split(",t:").nth(1).unwrap().to_string();
    assert_eq!(snapshot.split('~').count(), 29);
    assert!(State::try_deserialize(&text).is_ok());
    let nested = format!("{}~t:{}", snapshot, snapshot);
    let last = snapshot.rfind('~').unwrap();
    for bad in [
        String::new(),
        "~".to_string(),
        "mew".to_string(),
        snapshot[..last].to_string(),
        format!("{}~", snapshot),
        format!("{},", snapshot),
        nested,
        snapshot.replacen("MEW", "NOTAPOKEMON", 1),
        snapshot.replacen("TRANSFORM;false;15", "TRANSFORM;false", 1),
        snapshot.replacen("TRANSFORM;false;15", "TRANSFORM;false;120", 1),
        snapshot.replacen("~200~", "~-3~", 1),
    ] {
        assert_ne!(bad, snapshot);
        let text = text.replacen(&snapshot, &bad, 1);
        assert!(State::try_deserialize(&text).is_err(), "{}", bad);
    }
    let unprefixed = text.replacen(",t:", ",", 1);
    assert!(State::try_deserialize(&unprefixed).is_err());
}

#[cfg(feature = "doubles")]
#[test]
fn validate_checks_the_snapshot_of_a_built_state() {
    let mut state = mew_against(PokemonName::PIKACHU, Abilities::NONE);
    play(&mut state, "transform", "splash");
    assert!(state.validate().is_ok());
    for spoil in [
        |original: &mut poke_engine::state::TransformData| original.speed = 0,
        |original: &mut poke_engine::state::TransformData| original.weight_kg = f32::NAN,
        |original: &mut poke_engine::state::TransformData| original.moves.m1.pp = 120,
    ] {
        let mut state = state.clone();
        let mew = state.side_one.get_active();
        spoil(mew.transform_original.as_mut().unwrap());
        assert!(state.validate().is_err());
    }
}

#[cfg(feature = "doubles")]
#[test]
fn doubles_transform_checks_the_selected_target() {
    use PokemonVolatileStatus::{DIG, SUBSTITUTE};
    for (volatile, expected) in [(SUBSTITUTE, cfg!(feature = "gen4")), (DIG, false)] {
        let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
        let slot_b = state.side_two.slot_b.as_mut().unwrap();
        slot_b.volatile_statuses.insert(volatile);
        slot_b.substitute_health = 25;
        play(&mut state, "transform,1;splash", "splash;splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.id == PokemonName::GENGAR, expected);
        assert_eq!(mew.transform_original.is_some(), expected);
    }

    let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
    set_moves(
        &mut state.side_one.pokemon.pkmn[1],
        ["TRANSFORM;false;8", EMPTY, EMPTY, EMPTY],
    );
    play(&mut state, "transform,0;transform,-1", "splash;splash");
    let partner = &state.side_one.pokemon.pkmn[1];
    assert!(partner.transform_original.is_none());

    if cfg!(any(feature = "gen9", feature = "champions")) {
        let mut state = in_doubles(mew_against(PokemonName::GHOLDENGO, Abilities::GOODASGOLD));
        play(&mut state, "transform,0;splash", "splash;splash");
        let mew = state.side_one.get_active_immutable();
        assert_eq!(mew.id, PokemonName::MEW);
    }
}

#[cfg(feature = "doubles")]
fn doubles_with_ditto_in_reserve(foe_moves: [&str; 4]) -> State {
    let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
    for foe in &mut state.side_two.pokemon.pkmn[..2] {
        set_moves(foe, foe_moves);
    }
    let ditto = &mut state.side_one.pokemon.pkmn[2];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
    set_moves(ditto, ["TRANSFORM;false;1", EMPTY, EMPTY, EMPTY]);
    state
}

#[cfg(feature = "doubles")]
#[test]
fn transform_copies_dragon_cheer_and_leaves_other_marks() {
    use PokemonVolatileStatus::{DRAGONCHEER1, DRAGONCHEER2, FOCUSENERGY, SAVEDQUASH};
    let options = [
        None,
        Some(FOCUSENERGY),
        Some(DRAGONCHEER1),
        Some(DRAGONCHEER2),
    ];
    for target in ["1", "-2"] {
        for held in options {
            for copied in options {
                let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
                if let Some(status) = held {
                    state.side_one.volatile_statuses.insert(status);
                }
                let source = if target == "1" {
                    &mut state.side_two
                } else {
                    &mut state.side_one
                };
                let slot_b = source.slot_b.as_mut().unwrap();
                if let Some(status) = copied {
                    slot_b.volatile_statuses.insert(status);
                }
                play(
                    &mut state,
                    &format!("transform,{};splash", target),
                    "splash;splash",
                );
                state.validate().unwrap();
                let mew = state.side_one.get_active_immutable();
                assert!(mew.transform_original.is_some());
                let expected = if cfg!(any(feature = "gen4", feature = "gen5")) {
                    held
                } else {
                    copied
                };
                for status in IntoIterator::into_iter(options).flatten() {
                    assert_eq!(
                        state.side_one.volatile_statuses.contains(&status),
                        expected == Some(status),
                        "{:?} {:?} {:?}",
                        target,
                        held,
                        copied
                    );
                }
            }
        }
    }

    let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
    state.side_two.volatile_statuses.insert(SAVEDQUASH);
    transform_focused(
        &mut state,
        &SideReference::SideOne,
        &mut StateInstructions::default(),
    );
    let mew = state.side_one.get_active_immutable();
    assert_eq!(mew.id, PokemonName::PIKACHU);
    assert!(!state.side_one.volatile_statuses.contains(&SAVEDQUASH));
}

#[cfg(feature = "doubles")]
#[test]
fn copied_first_action_moves_depend_on_the_action_of_the_user() {
    for (name, target) in [
        ("fakeout", ",0"),
        ("firstimpression", ",0"),
        ("matblock", ""),
    ] {
        let first_action = format!("{};false;8", name.to_uppercase());
        let copied = format!("{}{};splash", name, target);
        let works = |state: &State, taken: &[Instruction]| {
            if name == "matblock" {
                taken.iter().any(|instruction| {
                    matches!(instruction, Instruction::ChangeSideCondition(change)
                        if change.side_condition == PokemonSideCondition::MatBlock)
                })
            } else {
                state.side_two.get_active_immutable().hp < 100
            }
        };

        let mut state = doubles_with_ditto_in_reserve([SPLASH, &first_action, EMPTY, EMPTY]);
        play(&mut state, "transform,0;splash", "splash;splash");
        reload(&mut state);
        if cfg!(feature = "champions") && name != "matblock" {
            assert!(!options(&state).contains(&copied));
        } else {
            let taken = play(&mut state, &copied, "splash;splash");
            assert!(!works(&state, &taken), "{}", name);
        }

        let mut state = doubles_with_ditto_in_reserve([SPLASH, &first_action, EMPTY, EMPTY]);
        play(&mut state, "switch ditto;splash", "splash;splash");
        reload(&mut state);
        let taken = play(&mut state, &copied, "splash;splash");
        assert!(works(&state, &taken), "{}", name);
        assert_eq!(
            state.side_one.get_active_immutable().moves.m1.pp,
            4,
            "{}",
            name
        );
        reload(&mut state);
        play(&mut state, "switch mew;splash", "splash;splash");
        let ditto = &state.side_one.pokemon.pkmn[2];
        assert_eq!(move_text(ditto)[0], "TRANSFORM;false;1");
        assert_eq!(move_text(ditto)[1], "NONE;false;0");
    }
}

#[cfg(feature = "doubles")]
#[test]
fn lunar_dance_refills_the_original_moves_before_imposter() {
    let mut state = doubles_with_ditto_in_reserve([SPLASH, "LUNARDANCE;false;8", EMPTY, EMPTY]);
    play(&mut state, "transform,0;splash", "splash;splash");
    reload(&mut state);
    play(&mut state, "lunardance;splash", "splash;splash");
    assert_eq!(state.side_one.get_active_immutable().hp, 0);
    assert!(state.side_one.doubles_effects.lunar_dance[0]);
    reload(&mut state);
    state.side_one.pokemon.pkmn[2].hp = 40;
    play(&mut state, "switch ditto;none", "none;none");
    let mew = &state.side_one.pokemon.pkmn[0];
    assert_eq!((mew.id, mew.hp), (PokemonName::MEW, 0));
    assert!(mew.transform_original.is_none());
    let ditto = state.side_one.get_active_immutable();
    assert_eq!((ditto.id, ditto.hp), (PokemonName::GENGAR, 100));
    assert_eq!(move_text(ditto)[1], "LUNARDANCE;false;5");
    assert!(!state.side_one.doubles_effects.lunar_dance[0]);
    reload(&mut state);
    play(&mut state, "switch none;splash", "splash;splash");
    let refilled = if cfg!(feature = "champions") { 12 } else { 16 };
    assert_eq!(state.side_one.pokemon.pkmn[2].moves.m0.pp, refilled);
}

#[cfg(all(
    feature = "doubles",
    not(any(feature = "gen4", feature = "gen5", feature = "gen6"))
))]
#[test]
fn instruct_does_not_repeat_a_copied_move_after_transform() {
    let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
    set_moves(
        &mut state.side_one.pokemon.pkmn[1],
        ["INSTRUCT;false;8", EMPTY, EMPTY, EMPTY],
    );
    let foes = &mut state.side_two.pokemon.pkmn;
    set_moves(&mut foes[0], ["AERIALACE;false;8", SPLASH, EMPTY, EMPTY]);
    for foe in &mut foes[..2] {
        foe.hp = 500;
        foe.maxhp = 500;
        foe.types = (PokemonType::WATER, PokemonType::TYPELESS);
    }
    let foes_hp = |state: &State| {
        let foes = &state.side_two.pokemon.pkmn;
        foes[0].hp + foes[1].hp
    };
    play(&mut state, "transform,0;instruct,-1", "splash;splash");
    assert_eq!(foes_hp(&state), 1000);
    reload(&mut state);
    let before = state.side_two.get_active_immutable().hp;
    let taken = play(&mut state, "aerialace,0;instruct,-1", "splash;splash");
    assert!(state.side_two.get_active_immutable().hp < before);
    let hits = taken
        .iter()
        .filter(|instruction| matches!(instruction, Instruction::Damage(_)))
        .count();
    assert_eq!(hits, 2);
}

#[cfg(feature = "doubles")]
#[test]
fn moves_kept_by_a_transformed_pokemon_still_track_the_last_move() {
    for name in ["INSTRUCT", "MATBLOCK", "ALLYSWITCH", "OBSTRUCT"] {
        let mut state = in_doubles(mew_against(PokemonName::PIKACHU, Abilities::NONE));
        let own_move = format!("{};false;8", name);
        set_moves(
            state.side_one.get_active(),
            ["TRANSFORM;false;16", &own_move, EMPTY, EMPTY],
        );
        set_moves(
            &mut state.side_one.pokemon.pkmn[1],
            [SPLASH, "HARDEN;false;8", EMPTY, EMPTY],
        );
        play(&mut state, "transform,0;splash", "splash;splash");
        reload(&mut state);
        play(&mut state, "splash;harden", "splash;splash");
        assert_eq!(
            state.side_one.slot_b.as_ref().unwrap().last_used_move,
            LastUsedMove::Move(PokemonMoveIndex::M1),
            "{}",
            name
        );
    }
}
