#![cfg(feature = "doubles")]

use std::panic::{catch_unwind, AssertUnwindSafe};

use poke_engine::choices::{Choices, MOVES};
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_from_string, side_action_to_string, SideAction,
};
use poke_engine::engine::doubles::{ally, preview};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, LastUsedMove, Pokemon, PokemonIndex, PokemonMoveIndex,
    PokemonStatus, Side, SideReference, State,
};

const M0: PokemonMoveIndex = PokemonMoveIndex::M0;
const M1: PokemonMoveIndex = PokemonMoveIndex::M1;
const M2: PokemonMoveIndex = PokemonMoveIndex::M2;
const M3: PokemonMoveIndex = PokemonMoveIndex::M3;

const P0: PokemonIndex = PokemonIndex::P0;
const P1: PokemonIndex = PokemonIndex::P1;
const P2: PokemonIndex = PokemonIndex::P2;
const P3: PokemonIndex = PokemonIndex::P3;
const P4: PokemonIndex = PokemonIndex::P4;
const P5: PokemonIndex = PokemonIndex::P5;

const LAPRAS: &str = "LAPRAS,50,WATER,ICE,WATER,ICE,220,250,NONE,NONE,LEFTOVERS,MODEST,4;0;0;252;0;252,100,120,150,140,90,NONE,0,0,220,ICEBEAM;false;16,SURF;false;24,PROTECT;true;16,TACKLE;false;35,false,false,WATER";
const SCIZOR: &str = "SCIZOR,50,BUG,STEEL,BUG,STEEL,100,150,NONE,NONE,NONE,ADAMANT,252;252;0;0;4;0,200,140,60,100,85,BURN,0,0,118,TACKLE;false;35,PROTECT;false;16,NONE;false;32,NONE;false;32,false,false,BUG";
const FAINTED: &str = "PIKACHU,50,ELECTRIC,TYPELESS,ELECTRIC,TYPELESS,0,110,NONE,NONE,NONE,SERIOUS,0;0;0;0;0;0,60,50,60,60,110,NONE,0,0,6,TACKLE;false;35,NONE;false;32,NONE;false;32,NONE;false;32,false,false,ELECTRIC";

const SLOT_A: &str = "0=0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0=CONFUSION:=1;0;0;0;0;0=0=1=0=0=0=0=0=-1=0=0=0=0=false=NONE=false=false=false=move:0=false";
const SLOT_B_SUFFIX: &str =
    "1==0;0;0;0;0;0=25=0=2=0=0=0=0=0=2=50=1=3=false=TACKLE=false=false=false=switch:1=false=1=0=-2=1";
const FIELD: &str = "/RAIN;3/NONE;0/false;0/false";

fn doubles_side_text() -> String {
    let roster = [LAPRAS, SCIZOR, FAINTED, LAPRAS, SCIZOR, FAINTED].join("=");
    format!("{}={}={}", roster, SLOT_A, SLOT_B_SUFFIX)
}

fn singles_side_text() -> String {
    let roster = [LAPRAS, SCIZOR, FAINTED, LAPRAS, SCIZOR, FAINTED].join("=");
    format!("{}={}", roster, SLOT_A)
}

fn doubles_state_text() -> String {
    let side = doubles_side_text();
    format!("{}/{}{}", side, side, FIELD)
}

fn singles_state_text() -> String {
    let side = singles_side_text();
    format!("{}/{}{}", side, side, FIELD)
}

fn mixed_state_text() -> String {
    format!("{}/{}{}", doubles_side_text(), singles_side_text(), FIELD)
}

fn make_pkmn(id: PokemonName, moves: &[Choices], speed: i16) -> Pokemon {
    let mut p = Pokemon::default();
    p.id = id;
    p.level = 50;
    p.hp = 150;
    p.maxhp = 150;
    p.speed = speed;
    for (i, slot) in [M0, M1, M2, M3].iter().enumerate() {
        if let Some(&mv) = moves.get(i) {
            p.replace_move(*slot, mv);
        } else {
            p.moves[slot].id = Choices::NONE;
            p.moves[slot].disabled = true;
            p.moves[slot].pp = 0;
        }
    }
    p
}

fn make_doubles_state() -> State {
    let mut state = State::default();
    let roster = |speed| {
        [
            make_pkmn(
                PokemonName::VENUSAUR,
                &[Choices::TACKLE, Choices::PROTECT],
                speed,
            ),
            make_pkmn(
                PokemonName::CHARIZARD,
                &[Choices::TACKLE, Choices::PROTECT],
                speed,
            ),
            make_pkmn(
                PokemonName::BLASTOISE,
                &[Choices::TACKLE, Choices::PROTECT],
                speed,
            ),
            make_pkmn(PokemonName::PIKACHU, &[Choices::TACKLE], speed),
            make_pkmn(PokemonName::SNORLAX, &[Choices::TACKLE], speed),
            make_pkmn(PokemonName::GENGAR, &[Choices::TACKLE], speed),
        ]
    };
    state.side_one.pokemon.pkmn = roster(100);
    state.side_two.pokemon.pkmn = roster(90);
    state.side_one.active_index = P0;
    state.side_two.active_index = P0;
    state.side_one.slot_b = Some(ActiveSlot {
        active_index: P1,
        ..ActiveSlot::default()
    });
    state.side_two.slot_b = Some(ActiveSlot {
        active_index: P1,
        ..ActiveSlot::default()
    });
    state
}

fn sc(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

fn assert_branches_valid(
    state: &mut State,
    branches: &[poke_engine::instruction::StateInstructions],
) {
    assert!(!branches.is_empty(), "expected at least one branch");
    let before = state.serialize();
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!(
        (total - 100.0).abs() < 1e-2,
        "branch probabilities summed to {} (expected 100.0)",
        total
    );
    for branch in branches {
        assert!(branch.percentage.is_finite() && branch.percentage >= 0.0);
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(
            before,
            state.serialize(),
            "apply/reverse did not restore canonical state"
        );
    }
}

fn no_panic<T>(label: &str, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(payload) => {
            let msg = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("<non-string panic>");
            panic!("unexpected panic in {}: {}", label, msg);
        }
    }
}

#[test]
fn test_mega_without_stone_codec_and_public_api() {
    let mut state = make_doubles_state();
    assert!(side_action_from_string("tackle-mega,0;none", &state.side_one).is_err());

    let s1 = [
        sc(MoveChoice::MoveMega(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::MoveMega(M0), SlotTarget::Foe(1)),
    ];
    let s2 = [
        sc(MoveChoice::MoveMega(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::MoveMega(M0), SlotTarget::Foe(1)),
    ];
    let branches = no_panic("mega without stone public API", || {
        generate_instructions_from_side_actions(&mut state, &s1, &s2, false)
    });
    assert_branches_valid(&mut state, &branches);
    state.apply_instructions(&branches[0].instruction_list);
    assert!(!state.side_one.pokemon[P0].mega_evolved);
    assert!(!state.side_one.pokemon[P1].mega_evolved);
    assert!(!state.side_two.pokemon[P0].mega_evolved);
    assert!(!state.side_two.pokemon[P1].mega_evolved);
    state.reverse_instructions(&branches[0].instruction_list);

    // Tied 4-way MoveMega where only P0 on each side holds a Mega Stone: at most 1 Mega per side.
    state.side_one.pokemon[P0].item = Items::VENUSAURITE;
    state.side_two.pokemon[P0].item = Items::VENUSAURITE;
    state.side_two.pokemon[P0].speed = 100;
    state.side_two.pokemon[P1].speed = 100;
    let branches = no_panic("tied mega with illegal partner mega", || {
        generate_instructions_from_side_actions(&mut state, &s1, &s2, false)
    });
    assert_branches_valid(&mut state, &branches);
    for b in &branches {
        state.apply_instructions(&b.instruction_list);
        assert!(state.side_one.pokemon[P0].mega_evolved);
        assert!(!state.side_one.pokemon[P1].mega_evolved);
        assert!(state.side_two.pokemon[P0].mega_evolved);
        assert!(!state.side_two.pokemon[P1].mega_evolved);
        state.reverse_instructions(&b.instruction_list);
    }
}

#[test]
fn test_unbounded_i8_counters_and_bounds_rejected() {
    let valid = doubles_state_text();
    let bad_replacements = [
        // SideConditions overflow / negative values
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;127;0;0;0;0;0;0;0;2;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;-128;0;0;0;0;0;0;0;2;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;127;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;-128;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;1;0;0;0;4;0;0;0;2;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;3;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "127;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
        ),
        (
            "0;0;0;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
            "0;0;-128;0;0;0;0;0;1;0;0;0;0;0;0;0;2;0;0",
        ),
        // Slot B protect / toxic_count / wish / future_sight / substitute_health
        ("=1=0=-2=1/", "=127=0=-2=1/"),
        ("=1=0=-2=1/", "=1=127=-2=1/"),
        ("=1=0=-2=1/", "=-128=0=-2=1/"),
        ("=2=50=1=3=", "=3=50=1=3="),
        ("=2=50=1=3=", "=2=-32768=1=3="),
        ("=2=50=1=3=", "=2=50=4=3="),
        ("=0;0;0;0;0;0=25=", "=0;0;0;0;0;0=-32768="),
        // VolatileStatusDurations upper bounds and SLOWSTART=0
        ("=1;0;0;0;0;0=", "=6;0;0;0;0;0="),
        ("=1;0;0;0;0;0=", "=0;3;0;0;0;0="),
        ("=1;0;0;0;0;0=", "=0;127;0;0;0;0="),
        ("=1;0;0;0;0;0=", "=0;0;3;0;0;0="),
        ("=1;0;0;0;0;0=", "=0;0;127;0;0;0="),
        ("=1;0;0;0;0;0=", "=0;0;0;7;0;0="),
        ("=CONFUSION:=1;0;0;0;0;0=", "=SLOWSTART:=0;0;0;0;0;0="),
        // Move PP, Pokemon level, stats, maxhp, field timers
        ("ICEBEAM;false;16", "ICEBEAM;false;-128"),
        ("ICEBEAM;false;16", "ICEBEAM;false;-17"),
        ("ICEBEAM;false;16", "ICEBEAM;false;127"),
        ("LAPRAS,50,", "LAPRAS,0,"),
        ("LAPRAS,50,", "LAPRAS,-1,"),
        ("LAPRAS,50,", "LAPRAS,101,"),
        (",220,250,", ",220,2048,"),
        (",100,120,150,140,90,", ",0,120,150,140,90,"),
        (",100,120,150,140,90,", ",100,0,150,140,90,"),
        (",100,120,150,140,90,", ",4096,120,150,140,90,"),
        (",100,120,150,140,90,", ",100,120,150,140,-32768,"),
        ("/RAIN;3/", "/RAIN;127/"),
        ("/RAIN;3/", "/RAIN;-128/"),
        ("/NONE;0/", "/NONE;127/"),
        ("/false;0/", "/false;127/"),
    ];
    for (from, to) in bad_replacements {
        let mutated = valid.replacen(from, to, 1);
        assert_ne!(
            mutated, valid,
            "replacement '{}' -> '{}' did not match",
            from, to
        );
        assert!(
            State::try_deserialize(&mutated).is_err(),
            "expected Err for '{}' -> '{}'",
            from,
            to
        );
    }

    // States with overflow-inducing i8 counters must fail validate() and try_deserialize().
    let mut bad_states: Vec<(&str, State)> = Vec::new();
    {
        let mut s = make_doubles_state();
        s.side_one.pokemon[P0].status = PokemonStatus::TOXIC;
        s.side_one.side_conditions.toxic_count = 127;
        bad_states.push(("toxic_count=127", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);
        s.side_one.side_conditions.protect = 127;
        bad_states.push(("protect=127", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::ENCORE);
        s.side_one.last_used_move = LastUsedMove::Move(M0);
        s.side_one.volatile_status_durations.encore = 127;
        bad_states.push(("encore=127", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LOCKEDMOVE);
        s.side_one.volatile_status_durations.lockedmove = 127;
        bad_states.push(("lockedmove=127", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SLOWSTART);
        s.side_one.volatile_status_durations.slowstart = 0;
        bad_states.push(("slowstart=0 with volatile", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one.pokemon[P0].moves.m0.pp = -128;
        bad_states.push(("pp=-128", s));
    }
    {
        let mut s = make_doubles_state();
        s.side_one.pokemon[P0].level = -1;
        s.side_one.pokemon[P0].item = Items::VENUSAURITE;
        bad_states.push(("level=-1 mega", s));
    }

    for (label, state) in bad_states {
        assert!(
            state.validate().is_err(),
            "expected validate Err for {}",
            label
        );
        assert!(
            State::try_deserialize(&state.serialize()).is_err(),
            "expected try_deserialize Err for {}",
            label
        );
    }
}

#[test]
fn test_negative_pp_from_pressure_roundtrips() {
    let mut state = make_doubles_state();
    state.side_one.pokemon[P0].moves.m0.pp = -1;
    assert!(state.validate().is_ok());
    let serialized = state.serialize();
    let reloaded = State::try_deserialize(&serialized).expect("pp = -1 must deserialize");
    assert_eq!(-1, reloaded.side_one.pokemon[P0].moves.m0.pp);
    assert_eq!(serialized, reloaded.serialize());
}

#[test]
fn test_pain_split_caps_at_maxhp_and_continues_generating_branches() {
    let mut state = make_doubles_state();
    state.side_one.pokemon[P0].maxhp = 100;
    state.side_one.pokemon[P0].hp = 90;
    state.side_one.pokemon[P0].replace_move(M0, Choices::PAINSPLIT);
    state.side_one.pokemon[P0].replace_move(M1, Choices::QUICKATTACK);
    state.side_two.pokemon[P0].maxhp = 300;
    state.side_two.pokemon[P0].hp = 300;
    state.side_two.pokemon[P0].replace_move(M0, Choices::QUICKATTACK);

    let turn1_s1 = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        SlotChoice::NONE,
    ];
    let turn1_s2 = [SlotChoice::NONE, SlotChoice::NONE];
    let turn1 = generate_instructions_from_side_actions(&mut state, &turn1_s1, &turn1_s2, false);
    assert_branches_valid(&mut state, &turn1);

    // Showdown 7aa073f data/moves.ts:13142-13149: sethp caps the user at its maxhp.
    state.apply_instructions(&turn1[0].instruction_list);
    let user = &state.side_one.pokemon[P0];
    assert!(user.hp <= user.maxhp);
    assert_eq!(100, user.hp);
    assert_eq!(195, state.side_two.pokemon[P0].hp);
    assert!(State::try_deserialize(&state.serialize()).is_ok());

    let turn2_s1 = [
        sc(MoveChoice::Move(M1), SlotTarget::Foe(0)),
        SlotChoice::NONE,
    ];
    let turn2_s2 = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        SlotChoice::NONE,
    ];
    let turn2 = generate_instructions_from_side_actions(&mut state, &turn2_s1, &turn2_s2, false);
    assert_branches_valid(&mut state, &turn2);
    assert!(
        turn2.iter().any(|b| !b.instruction_list.is_empty()),
        "turn after Pain Split must not collapse to a no-op"
    );
    state.apply_instructions(&turn2[0].instruction_list);
    assert!(state.side_one.pokemon[P0].hp < 100);
    assert!(state.side_two.pokemon[P0].hp < 195);
    state.reverse_instructions(&turn2[0].instruction_list);
}

#[test]
fn test_team_preview_doubles_invalid_and_direct_api() {
    let mut state = make_doubles_state();
    let preview_action = [
        sc(
            MoveChoice::TeamPreviewDoubles([P0, P1, P2, P3]),
            SlotTarget::None,
        ),
        SlotChoice::NONE,
    ];
    let dup_action = [
        sc(
            MoveChoice::TeamPreviewDoubles([P0, P0, P2, P3]),
            SlotTarget::None,
        ),
        SlotChoice::NONE,
    ];
    let move_action = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Move(M0), SlotTarget::Foe(1)),
    ];

    // Out-of-phase preview action when team_preview == false
    let branches = no_panic("preview outside team_preview", || {
        generate_instructions_from_side_actions(&mut state, &preview_action, &move_action, false)
    });
    assert_eq!(1, branches.len());
    assert!(branches[0].instruction_list.is_empty());

    // Duplicate selection or non-preview action during team_preview == true
    state.team_preview = true;
    for (label, a1, a2) in [
        ("dup preview via decision", dup_action, preview_action),
        ("non-preview in preview phase", move_action, move_action),
    ] {
        let branches = no_panic(label, || {
            generate_instructions_from_side_actions(&mut state, &a1, &a2, false)
        });
        assert_eq!(1, branches.len());
        assert!(branches[0].instruction_list.is_empty());
    }

    // Direct call to preview::generate_instructions_for_vgc_team_preview with duplicates or invalid state
    let branches = no_panic("direct preview duplicate indices", || {
        preview::generate_instructions_for_vgc_team_preview(
            &mut state,
            [P0, P0, P2, P3],
            [P0, P1, P2, P3],
        )
    });
    assert_eq!(1, branches.len());
    assert!(branches[0].instruction_list.is_empty());

    let mut bad_preview = state.clone();
    bad_preview.side_one.pokemon[P0].level = 0;
    let branches = no_panic("direct preview invalid state", || {
        preview::generate_instructions_for_vgc_team_preview(
            &mut bad_preview,
            [P0, P1, P2, P3],
            [P0, P1, P2, P3],
        )
    });
    assert_eq!(1, branches.len());
    assert!(branches[0].instruction_list.is_empty());
}

#[test]
fn test_encore_and_taunt_invariants_foe_and_ally_routes() {
    // 1. States with Encore without LastUsedMove::Move or Taunt > 2 fail validate()/try_deserialize()
    let mut encore_bad = make_doubles_state();
    encore_bad
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::ENCORE);
    encore_bad.side_one.last_used_move = LastUsedMove::None;
    let mut taunt_bad = make_doubles_state();
    taunt_bad
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    taunt_bad.side_one.volatile_status_durations.taunt = 5;

    for (label, state) in [("encore_bad", encore_bad), ("taunt_bad", taunt_bad)] {
        assert!(
            state.validate().is_err(),
            "expected validate Err for {}",
            label
        );
        assert!(
            State::try_deserialize(&state.serialize()).is_err(),
            "expected try_deserialize Err for {}",
            label
        );
    }

    // 2. Legal turn regression: fast Slot 0 uses Encore on ally Slot 1 before Slot 1 has moved.
    let mut state = make_doubles_state();
    state.side_one.pokemon[P0].replace_move(M0, Choices::ENCORE);
    state.side_one.pokemon[P0].speed = 150;
    state.side_one.pokemon[P1].speed = 100;
    state.use_last_used_move = true;
    let s1 = side_action_from_string("encore,-2;tackle,0", &state.side_one).unwrap();
    let s2 = [SlotChoice::NONE, SlotChoice::NONE];
    let branches = no_panic("legal encore on ally with no last_used_move", || {
        generate_instructions_from_side_actions(&mut state, &s1, &s2, false)
    });
    assert_branches_valid(&mut state, &branches);
    state.apply_instructions(&branches[0].instruction_list);
    assert!(
        !state
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&PokemonVolatileStatus::ENCORE),
        "Encore must not apply to an ally with LastUsedMove::None"
    );
    state.reverse_instructions(&branches[0].instruction_list);

    // 3. When ally DOES have LastUsedMove::Move(M0), Encore on ally succeeds without panic.
    state.side_one.slot_b.as_mut().unwrap().last_used_move = LastUsedMove::Move(M0);
    let branches = no_panic("legal encore on ally with last_used_move", || {
        generate_instructions_from_side_actions(&mut state, &s1, &s2, false)
    });
    assert_branches_valid(&mut state, &branches);
}

#[test]
fn test_out_of_range_slot_and_pokemon_indices() {
    for bad_target in [
        SlotTarget::Foe(2),
        SlotTarget::Foe(127),
        SlotTarget::Foe(254),
        SlotTarget::Foe(255),
        SlotTarget::Foe(usize::MAX),
        SlotTarget::Own(2),
        SlotTarget::Own(128),
        SlotTarget::Own(usize::MAX),
    ] {
        assert_eq!(0, no_panic("SlotTarget::code", || bad_target.code()));
    }

    let mut state = make_doubles_state();
    for bad_slot in [2, 99, usize::MAX] {
        assert_eq!(None, state.side_one.active_index_of(bad_slot));
        assert!(!state.side_one.slot_present(bad_slot));
        assert!(!state.side_one.slot_alive(bad_slot));
        let pos = BattlePosition {
            side: SideReference::SideOne,
            slot: bad_slot,
        };
        assert!(state.focus_instructions(&pos).is_empty());
        let mut tackle = MOVES.get(&Choices::TACKLE).unwrap().clone();
        let branches = no_panic("ally out-of-range slot", || {
            ally::generate_instructions_against_ally(&mut state, &pos, &mut tackle, false)
        });
        assert!(branches[0].instruction_list.is_empty());
    }

    // Out-of-range SlotTarget passed via codec to_string and via turn (including pivot save)
    state.side_one.pokemon[P0].replace_move(M0, Choices::UTURN);
    state.side_one.pokemon[P0].speed = 150;
    let bad_s1: SideAction = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Move(M0), SlotTarget::Own(usize::MAX)),
    ];
    let bad_s2: SideAction = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(127)),
        sc(MoveChoice::Move(M0), SlotTarget::Own(128)),
    ];
    let _ = no_panic("side_action_to_string OOB target", || {
        side_action_to_string(&bad_s1, &state.side_one)
    });
    let _ = no_panic("side_action_to_string OOB target 2", || {
        side_action_to_string(&bad_s2, &state.side_two)
    });
    let branches = no_panic("turn with OOB targets and pivot", || {
        generate_instructions_from_side_actions(&mut state, &bad_s1, &bad_s2, false)
    });
    assert_branches_valid(&mut state, &branches);
}

#[test]
fn test_slot_b_duplicate_and_fainted_occupant() {
    // 1. State with slot_b.active_index == side.active_index fails validate() and try_deserialize()
    let mut dup_state = make_doubles_state();
    dup_state.side_one.slot_b.as_mut().unwrap().active_index = P0;
    assert!(dup_state.validate().is_err());
    assert!(State::try_deserialize(&dup_state.serialize()).is_err());

    // 2. Fainted slot_b with no bench (empty slot): valid state, slot 1 cannot act/switch/be targeted
    let mut empty_slot = make_doubles_state();
    for idx in [P1, P2, P3, P4, P5] {
        empty_slot.side_one.pokemon[idx].hp = 0;
    }
    assert!(empty_slot.validate().is_ok());
    let serialized = empty_slot.serialize();
    assert!(State::try_deserialize(&serialized).is_ok());
    assert!(side_action_from_string("tackle,0;tackle,0", &empty_slot.side_one).is_err());
    assert!(side_action_from_string("tackle,-2;none", &empty_slot.side_one).is_err());
    let api_move_on_empty = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Move(M0), SlotTarget::Foe(1)),
    ];
    let branches = no_panic("api move on empty fainted slot", || {
        generate_instructions_from_side_actions(
            &mut empty_slot,
            &api_move_on_empty,
            &[SlotChoice::NONE, SlotChoice::NONE],
            false,
        )
    });
    assert_branches_valid(&mut empty_slot, &branches);

    // 3. Fainted slot_b with bench: duplicate Switch(P2) via public API must not duplicate occupant
    let mut rep = make_doubles_state();
    rep.side_one.pokemon[P0].hp = 0;
    rep.side_one.pokemon[P1].hp = 0;
    let dup_sw = [
        sc(MoveChoice::Switch(P2), SlotTarget::None),
        sc(MoveChoice::Switch(P2), SlotTarget::None),
    ];
    let branches = no_panic("duplicate switch in replacement", || {
        generate_instructions_from_side_actions(
            &mut rep,
            &dup_sw,
            &[SlotChoice::NONE, SlotChoice::NONE],
            false,
        )
    });
    assert_branches_valid(&mut rep, &branches);
    rep.apply_instructions(&branches[0].instruction_list);
    assert_ne!(
        rep.side_one.active_index,
        rep.side_one.slot_b.as_ref().unwrap().active_index
    );
    rep.reverse_instructions(&branches[0].instruction_list);
}

#[test]
fn test_arithmetic_overflow_damage_hp_stats_and_trickroom() {
    // Boundary-valid extreme state (maxhp=2047, stats=4095, +6/-6 boosts, spikes=3, Trick Room)
    let mut extreme = make_doubles_state();
    extreme.trick_room.active = true;
    extreme.trick_room.turns_remaining = 5;
    extreme.side_one.side_conditions.spikes = 3;
    extreme.side_two.side_conditions.spikes = 3;
    for side in [&mut extreme.side_one, &mut extreme.side_two] {
        for p in side.pokemon.pkmn.iter_mut() {
            p.level = 100;
            p.maxhp = 2047;
            p.hp = 2047;
            p.attack = 4095;
            p.defense = 4095;
            p.special_attack = 4095;
            p.special_defense = 4095;
            p.speed = 4095;
            p.replace_move(M0, Choices::TACKLE);
            p.replace_move(M1, Choices::RECOVER);
        }
        side.attack_boost = 6;
        side.defense_boost = -6;
        side.speed_boost = 6;
        let sb = side.slot_b.as_mut().unwrap();
        sb.attack_boost = 6;
        sb.defense_boost = -6;
        sb.speed_boost = 6;
    }
    assert!(extreme.validate().is_ok());
    let serialized = extreme.serialize();
    assert!(State::try_deserialize(&serialized).is_ok());

    let s1 = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Switch(P2), SlotTarget::None),
    ];
    let s2 = [
        sc(MoveChoice::Move(M1), SlotTarget::None),
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
    ];
    let branches = no_panic("extreme valid bounds with branch_on_damage", || {
        generate_instructions_from_side_actions(&mut extreme, &s1, &s2, true)
    });
    assert_branches_valid(&mut extreme, &branches);

    // States that would overflow i16 or divide by zero fail validate() and try_deserialize()
    let mut bad_tr = make_doubles_state();
    bad_tr.trick_room.active = true;
    bad_tr.side_one.pokemon[P0].speed = i16::MIN;
    let mut bad_def = make_doubles_state();
    bad_def.side_two.pokemon[P0].defense = 0;
    let mut bad_hp = make_doubles_state();
    bad_hp.side_one.pokemon[P0].maxhp = i16::MAX;
    bad_hp.side_one.pokemon[P0].hp = i16::MAX;
    bad_hp.side_one.pokemon[P0].replace_move(M0, Choices::RECOVER);
    let mut bad_boost = make_doubles_state();
    bad_boost.side_one.attack_boost = 7;

    for (label, state) in [
        ("speed=i16::MIN", bad_tr),
        ("defense=0", bad_def),
        ("maxhp=i16::MAX", bad_hp),
        ("boost=7", bad_boost),
    ] {
        assert!(
            state.validate().is_err(),
            "expected validate Err for {}",
            label
        );
        assert!(
            State::try_deserialize(&state.serialize()).is_err(),
            "expected try_deserialize Err for {}",
            label
        );
    }
}

#[test]
fn test_branching_and_option_bounds() {
    let mut state = make_doubles_state();
    for side in [&mut state.side_one, &mut state.side_two] {
        for idx in [P0, P1] {
            side.pokemon[idx].replace_move(M0, Choices::TACKLE);
            side.pokemon[idx].replace_move(M1, Choices::QUICKATTACK);
            side.pokemon[idx].replace_move(M2, Choices::BITE);
            side.pokemon[idx].replace_move(M3, Choices::CRUNCH);
            side.pokemon[idx].speed = 100;
        }
    }
    state.side_one.pokemon[P0].item = Items::VENUSAURITE;
    state.side_one.pokemon[P1].item = Items::CHARIZARDITEX;

    let (o1, o2) = get_all_side_options(&state);
    let max_side = if cfg!(feature = "terastallization") {
        1600
    } else {
        784
    };
    assert!(
        o1.len() <= max_side,
        "side 1 options {} exceeded {}",
        o1.len(),
        max_side
    );
    assert!(
        o2.len() <= max_side,
        "side 2 options {} exceeded {}",
        o2.len(),
        max_side
    );

    // Team preview bound: C(6,2) * C(4,2) = 90
    state.team_preview = true;
    let (p1, p2) = get_all_side_options(&state);
    assert_eq!(90, p1.len());
    assert_eq!(90, p2.len());
    state.team_preview = false;

    // 4-way speed tie move phase: at most 24 actor orders, probabilities sum to 100
    let s1 = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Move(M0), SlotTarget::Foe(1)),
    ];
    let s2 = [
        sc(MoveChoice::Move(M0), SlotTarget::Foe(0)),
        sc(MoveChoice::Move(M0), SlotTarget::Foe(1)),
    ];
    let branches = no_panic("4-way speed tie", || {
        generate_instructions_from_side_actions(&mut state, &s1, &s2, false)
    });
    assert!(branches.len() <= 24);
    assert_branches_valid(&mut state, &branches);
}

#[test]
fn test_utf8_multibyte_inputs_never_panic() {
    let state = make_doubles_state();
    let mut singles_side = Side::default();
    singles_side.pokemon.pkmn[0] = make_pkmn(PokemonName::VENUSAUR, &[Choices::TACKLE], 100);

    let utf8_samples = [
        "🔥",
        "皮卡丘,0;⚡",
        "tackle,🔥;none",
        "switch 皮卡丘;none",
        "tackle-İ;protect",
        "tackle-ß,0;protect",
        "İİİİİİ;ßßßß",
        "none;\0none",
        "a\u{0301},0;b\u{200d}c",
        "é/é/é/é/é/é",
        "🔥=🔥=🔥/🔥/🔥/🔥/🔥/🔥",
        "-1🔥",
        "0\u{feff}",
    ];
    for sample in utf8_samples {
        assert!(no_panic("try_deserialize utf8", || State::try_deserialize(sample)).is_err());
        assert!(no_panic("doubles action utf8", || side_action_from_string(
            sample,
            &state.side_one
        ))
        .is_err());
        assert!(no_panic("singles action utf8", || side_action_from_string(
            sample,
            &singles_side
        ))
        .is_err());
        assert!(no_panic("SlotTarget utf8", || SlotTarget::try_deserialize(sample)).is_err());
    }
}

struct XorShift64(u64);

impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next() as usize) % bound
        }
    }
}

const FUZZ_TOKENS: &[&str] = &[
    "-128",
    "-1",
    "0",
    "1",
    "2",
    "6",
    "127",
    "255",
    "2048",
    "4096",
    "32767",
    "-32768",
    "65535",
    "NaN",
    "inf",
    "-inf",
    "",
    "none",
    "NONE",
    "ENCORE:",
    "SLOWSTART:",
    "🔥",
    "İ",
    "ß",
    "皮卡丘",
    "\0",
    "/",
    "=",
    ",",
    ";",
    ":",
    "-mega",
    "-tera",
    "switch ",
];

fn mutate_string(rng: &mut XorShift64, base: &str) -> String {
    let mut s = base.to_string();
    let ops = 1 + rng.usize(4);
    for _ in 0..ops {
        let boundaries: Vec<usize> = s
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(s.len()))
            .collect();
        if boundaries.len() < 2 {
            s.push_str(FUZZ_TOKENS[rng.usize(FUZZ_TOKENS.len())]);
            continue;
        }
        match rng.usize(5) {
            // Delete a character range
            0 => {
                let a = rng.usize(boundaries.len() - 1);
                let b = (a + 1 + rng.usize(4)).min(boundaries.len() - 1);
                s.replace_range(boundaries[a]..boundaries[b], "");
            }
            // Insert a boundary or non-ASCII token
            1 => {
                let a = rng.usize(boundaries.len());
                let tok = FUZZ_TOKENS[rng.usize(FUZZ_TOKENS.len())];
                s.insert_str(boundaries[a], tok);
            }
            // Duplicate a slice
            2 => {
                let a = rng.usize(boundaries.len() - 1);
                let b = (a + 1 + rng.usize(8)).min(boundaries.len() - 1);
                let chunk = s[boundaries[a]..boundaries[b]].to_string();
                let dst = rng.usize(boundaries.len());
                s.insert_str(boundaries[dst], &chunk);
            }
            // Replace a field separated by '=', ',', ';', or '/'
            3 => {
                let sep = ['=', ',', ';', '/'][rng.usize(4)];
                let mut parts: Vec<String> = s.split(sep).map(str::to_string).collect();
                if !parts.is_empty() {
                    let idx = rng.usize(parts.len());
                    parts[idx] = FUZZ_TOKENS[rng.usize(FUZZ_TOKENS.len())].to_string();
                    s = parts.join(&sep.to_string());
                }
            }
            // Truncate at a char boundary
            _ => {
                let a = rng.usize(boundaries.len());
                s.truncate(boundaries[a]);
            }
        }
    }
    s
}

#[test]
fn test_deterministic_fuzz_state_and_action_text() {
    let mut rng = XorShift64(0x5EC0_D0B1_E500_0001);

    let seed_states = [
        doubles_state_text(),
        singles_state_text(),
        mixed_state_text(),
        doubles_state_text().replacen("/false", "/true", 1),
    ];

    let mut ok_states = 0usize;
    let mut err_states = 0usize;
    for iter in 0..1000 {
        let base = &seed_states[iter % seed_states.len()];
        let mutated = if iter % 3 == 0 {
            // Field-level numeric/volatile mutation so many cases stay structurally valid
            let mut parts: Vec<String> = base.split('=').map(str::to_string).collect();
            let idx = rng.usize(parts.len());
            let sub_sep = if parts[idx].contains(',') {
                ','
            } else if parts[idx].contains(';') {
                ';'
            } else {
                '\0'
            };
            if sub_sep != '\0' {
                let mut sub: Vec<String> = parts[idx].split(sub_sep).map(str::to_string).collect();
                let sidx = rng.usize(sub.len());
                sub[sidx] = FUZZ_TOKENS[rng.usize(FUZZ_TOKENS.len())].to_string();
                parts[idx] = sub.join(&sub_sep.to_string());
            } else {
                parts[idx] = FUZZ_TOKENS[rng.usize(FUZZ_TOKENS.len())].to_string();
            }
            parts.join("=")
        } else {
            mutate_string(&mut rng, base)
        };
        let parsed = no_panic(
            &format!("fuzz state iter={} input={:?}", iter, &mutated),
            || State::try_deserialize(&mutated),
        );
        if let Ok(mut state) = parsed {
            ok_states += 1;
            assert!(
                state.validate().is_ok(),
                "fuzz iter={}: try_deserialize accepted state failing validate()",
                iter
            );
            let (o1, o2) = no_panic(&format!("fuzz options iter={}", iter), || {
                let _ = root_get_all_side_options(&state);
                get_all_side_options(&state)
            });
            if !o1.is_empty() && !o2.is_empty() {
                let a1 = o1[rng.usize(o1.len())];
                let a2 = o2[rng.usize(o2.len())];
                let branch_dmg = iter % 4 == 0;
                let branches = no_panic(&format!("fuzz turn iter={}", iter), || {
                    generate_instructions_from_side_actions(&mut state, &a1, &a2, branch_dmg)
                });
                assert_branches_valid(&mut state, &branches);
            }
        } else {
            err_states += 1;
        }
    }
    assert!(
        ok_states > 20,
        "fuzzer exercised too few Ok states: {}",
        ok_states
    );
    assert!(
        err_states > 200,
        "fuzzer exercised too few Err states: {}",
        err_states
    );

    let base_doubles = make_doubles_state();
    let mut empty_slot_doubles = make_doubles_state();
    for idx in [P1, P2, P3, P4, P5] {
        empty_slot_doubles.side_one.pokemon[idx].hp = 0;
    }
    let mut singles_state = State::default();
    singles_state.side_one.pokemon.pkmn[0] =
        make_pkmn(PokemonName::VENUSAUR, &[Choices::TACKLE], 100);

    let seed_actions = [
        "tackle,0;protect",
        "tackle,-2;switch blastoise",
        "tackle-mega,1;none",
        "tackle-tera,0;protect",
        "venusaur,charizard,blastoise,pikachu",
        "none;none",
        "tackle",
        "switch charizard;none",
    ];
    let target_states: [&State; 3] = [&base_doubles, &empty_slot_doubles, &singles_state];

    let mut ok_actions = 0usize;
    let mut err_actions = 0usize;
    for iter in 0..1200 {
        let base_action = seed_actions[iter % seed_actions.len()];
        let mutated = if iter % 10 == 0 {
            base_action.to_string()
        } else {
            mutate_string(&mut rng, base_action)
        };
        let st = target_states[iter % target_states.len()];
        let parsed = no_panic(
            &format!("fuzz action iter={} input={:?}", iter, &mutated),
            || side_action_from_string(&mutated, &st.side_one),
        );
        if let Ok(action) = parsed {
            ok_actions += 1;
            let _ = no_panic(&format!("fuzz action to_string iter={}", iter), || {
                side_action_to_string(&action, &st.side_one)
            });
            // Only resolve on doubles states (legacy singles path has documented mega/preview panics)
            if st.side_one.slot_b.is_some() {
                let mut cloned = st.clone();
                let branches = no_panic(
                    &format!("fuzz action turn iter={} input={:?}", iter, &mutated),
                    || {
                        generate_instructions_from_side_actions(
                            &mut cloned,
                            &action,
                            &[SlotChoice::NONE, SlotChoice::NONE],
                            false,
                        )
                    },
                );
                assert_branches_valid(&mut cloned, &branches);
            }
        } else {
            err_actions += 1;
        }
    }
    assert!(
        ok_actions > 20,
        "fuzzer exercised too few Ok actions: {}",
        ok_actions
    );
    assert!(
        err_actions > 200,
        "fuzzer exercised too few Err actions: {}",
        err_actions
    );
}
