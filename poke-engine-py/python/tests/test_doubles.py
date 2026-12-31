import os

import pytest

import poke_engine
from poke_engine import (
    Move,
    Pokemon,
    Side,
    SideConditions,
    State,
    battle_is_over,
    calculate_damage,
    generate_instructions,
    get_options,
    iterative_deepening_expectiminimax,
    monte_carlo_tree_search,
)

pytestmark = pytest.mark.skipif(
    not poke_engine.DOUBLES_ENABLED and os.getenv("POKE_ENGINE_EXPECT_DOUBLES") != "1",
    reason="requires poke-engine built with doubles feature",
)


def _pad_team(pokemon: list[Pokemon]) -> list[Pokemon]:
    team = list(pokemon)
    while len(team) < 6:
        team.append(Pokemon(id="none", hp=0, maxhp=1, types=("normal", "typeless")))
    return team


def _integration_api_style_state() -> State:
    types = ("normal", "typeless")
    ally_pokemon = _pad_team(
        [
            Pokemon(
                id="incineroar",
                level=50,
                types=types,
                base_types=types,
                hp=175,
                maxhp=175,
                ability="Intimidate",
                base_ability="",
                item="Sitrus Berry",
                nature="Careful",
                evs=(32, 0, 2, 0, 32, 0),
                attack=135,
                defense=111,
                special_attack=90,
                special_defense=156,
                speed=80,
                status="none",
                moves=[
                    Move(id="fakeout", pp=32),
                    Move(id="flareblitz", pp=32),
                    Move(id="partingshot", pp=32),
                    Move(id="protect", pp=32),
                ],
                attack_boost=0,
                defense_boost=0,
                special_attack_boost=0,
                special_defense_boost=0,
                speed_boost=0,
                terastallized=False,
                tera_type="typeless",
            ),
            Pokemon(
                id="rillaboom",
                level=50,
                types=types,
                base_types=types,
                hp=175,
                maxhp=175,
                ability="Grassy Surge",
                base_ability="",
                item="Assault Vest",
                nature="Adamant",
                evs=(32, 32, 0, 0, 2, 0),
                attack=194,
                defense=110,
                special_attack=72,
                special_defense=91,
                speed=105,
                status="none",
                moves=[
                    Move(id="fakeout", pp=32),
                    Move(id="grassyglide", pp=32),
                    Move(id="woodhammer", pp=32),
                    Move(id="uturn", pp=32),
                ],
                attack_boost=0,
                defense_boost=0,
                special_attack_boost=0,
                special_defense_boost=0,
                speed_boost=0,
                terastallized=False,
                tera_type="typeless",
            ),
        ]
    )
    rival_pokemon = _pad_team(
        [
            Pokemon(
                id="tornadus",
                level=50,
                types=types,
                base_types=types,
                hp=155,
                maxhp=155,
                ability="none",
                base_ability="",
                item="none",
                nature="serious",
                evs=(0, 0, 0, 0, 0, 0),
                attack=135,
                defense=90,
                special_attack=145,
                special_defense=100,
                speed=131,
                status="none",
                moves=[
                    Move(id="tailwind", pp=32),
                    Move(id="bleakwindstorm", pp=32),
                ],
                attack_boost=0,
                defense_boost=0,
                special_attack_boost=0,
                special_defense_boost=0,
                speed_boost=0,
            ),
            Pokemon(
                id="urshifu-rapid-strike",
                level=50,
                types=types,
                base_types=types,
                hp=175,
                maxhp=175,
                ability="none",
                base_ability="",
                item="none",
                nature="serious",
                evs=(0, 0, 0, 0, 0, 0),
                attack=100,
                defense=100,
                special_attack=100,
                special_defense=100,
                speed=100,
                status="none",
                moves=[
                    Move(id="surgingstrikes", pp=32),
                    Move(id="closecombat", pp=32),
                ],
                attack_boost=0,
                defense_boost=0,
                special_attack_boost=0,
                special_defense_boost=0,
                speed_boost=0,
            ),
        ]
    )
    return State(
        side_one=Side(
            pokemon=ally_pokemon,
            active_indices=["0", "1"],
            side_conditions=SideConditions(),
        ),
        side_two=Side(
            pokemon=rival_pokemon,
            active_indices=["0", "1"],
            side_conditions=SideConditions(),
        ),
        weather="none",
        terrain="none",
        trick_room=False,
    )


def _preview_team() -> list[Pokemon]:
    specs = [
        ("incineroar", ("fire", "dark"), ["fakeout", "flareblitz", "protect"]),
        ("rillaboom", ("grass", "typeless"), ["grassyglide", "woodhammer"]),
        ("fluttermane", ("ghost", "fairy"), ["moonblast", "shadowball"]),
        ("amoonguss", ("grass", "poison"), ["spore", "pollenpuff", "protect"]),
        ("garchomp", ("dragon", "ground"), ["dragonclaw", "protect"]),
        ("tornadus", ("flying", "typeless"), ["tailwind", "bleakwindstorm"]),
    ]
    return [
        Pokemon(
            id=species,
            level=50,
            types=types,
            base_types=types,
            hp=160,
            maxhp=160,
            attack=130,
            defense=100,
            special_attack=130,
            special_defense=100,
            speed=110 + i * 5,
            moves=[Move(id=m, pp=16) for m in moves],
        )
        for i, (species, types, moves) in enumerate(specs)
    ]


def test_contract_build_enables_doubles_api():
    assert poke_engine.DOUBLES_ENABLED is True
    assert Side(active_indices=["0", "1"]).active_indices == ["0", "1"]


def test_active_indices_two_and_one_fill_rules():
    alive = lambda name: Pokemon(
        id=name, level=50, hp=100, maxhp=100, moves=[Move(id="tackle", pp=16)]
    )
    fainted = lambda name: Pokemon(
        id=name, level=50, hp=0, maxhp=100, moves=[Move(id="tackle", pp=16)]
    )

    side_two_idx = Side(
        pokemon=[alive("incineroar"), alive("rillaboom"), alive("garchomp")],
        active_index="0",
        active_indices=["2", "1"],
    )
    assert side_two_idx.active_index == "2"
    assert side_two_idx.active_indices == ["2", "1"]

    side_one_idx_living = Side(
        pokemon=[
            fainted("incineroar"),
            alive("rillaboom"),
            alive("garchomp"),
            alive("tornadus"),
        ],
        active_indices=["2"],
    )
    assert side_one_idx_living.active_index == "2"
    assert side_one_idx_living.active_indices == ["2", "1"]

    side_one_idx_no_alive = Side(
        pokemon=[fainted("incineroar"), fainted("rillaboom"), alive("garchomp")],
        active_indices=["2"],
    )
    assert side_one_idx_no_alive.active_index == "2"
    assert side_one_idx_no_alive.active_indices == ["2", "0"]

    side_one_idx_slot0_only_alive = Side(
        pokemon=[alive("incineroar")],
        active_indices=["0"],
    )
    assert side_one_idx_slot0_only_alive.active_indices == ["0", "1"]

    singles_side = Side(pokemon=[alive("incineroar"), alive("rillaboom")])
    assert singles_side.active_indices is None
    st = State(side_one=singles_side, side_two=singles_side)
    assert len(st.to_string().split("/")[0].split("=")) == 29


def test_pokemon_boosts_applied_to_active_slots_and_roundtrip():
    p0 = Pokemon(
        id="incineroar",
        level=50,
        hp=175,
        maxhp=175,
        attack_boost=4,
        defense_boost=-2,
        speed_boost=1,
        moves=[Move(id="flareblitz", pp=16)],
    )
    p1 = Pokemon(
        id="rillaboom",
        level=50,
        hp=175,
        maxhp=175,
        attack_boost=-8,
        special_attack_boost=3,
        special_defense_boost=2,
        speed_boost=7,
        moves=[Move(id="woodhammer", pp=16)],
    )
    bench = Pokemon(
        id="garchomp",
        level=50,
        hp=175,
        maxhp=175,
        attack_boost=5,
        speed_boost=5,
        moves=[Move(id="dragonclaw", pp=16)],
    )
    side_one = Side(
        pokemon=[p0, p1, bench],
        active_indices=["0", "1"],
        attack_boost=4,
        defense_boost=-1,
    )
    side_two = Side(
        pokemon=[
            Pokemon(id="tornadus", level=50, moves=[Move(id="tailwind", pp=16)]),
            Pokemon(id="amoonguss", level=50, moves=[Move(id="protect", pp=16)]),
        ],
        active_indices=["0", "1"],
    )
    state = State(side_one=side_one, side_two=side_two)

    assert state.side_one.attack_boost == 6
    assert state.side_one.defense_boost == -3
    assert state.side_one.speed_boost == 1
    assert state.side_one.pokemon[0].attack_boost == 6
    assert state.side_one.pokemon[1].attack_boost == -6
    assert state.side_one.pokemon[1].special_attack_boost == 3
    assert state.side_one.pokemon[1].special_defense_boost == 2
    assert state.side_one.pokemon[1].speed_boost == 6

    serialized = state.to_string()
    s1_fields = serialized.split("/")[0].split("=")
    assert len(s1_fields) == 55
    assert s1_fields[11:16] == ["6", "-3", "0", "0", "1"]
    assert s1_fields[33:38] == ["-6", "0", "3", "2", "6"]

    restored = State.from_string(serialized)
    assert restored.to_string() == serialized
    assert restored.side_one.active_indices == ["0", "1"]
    assert restored.side_one.attack_boost == 6
    assert restored.side_one.pokemon[0].attack_boost == 6
    assert restored.side_one.pokemon[1].attack_boost == -6
    assert restored.side_one.pokemon[1].speed_boost == 6
    assert restored.side_one.pokemon[2].attack_boost == 0


def test_integration_api_state_options_instructions_and_search():
    state = _integration_api_style_state()
    before = state.to_string()
    pokemon_fields = [
        pokemon.split(",")
        for side in before.split("/")[:2]
        for pokemon in side.split("=")[:2]
    ]
    assert [p[0] for p in pokemon_fields] == [
        "INCINEROAR",
        "RILLABOOM",
        "TORNADUS",
        "URSHIFURAPIDSTRIKE",
    ]
    assert [p[2:6] for p in pokemon_fields] == [["NORMAL", "TYPELESS"] * 2] * 4
    assert [p[8:12] for p in pokemon_fields] == [
        ["INTIMIDATE", "INTIMIDATE", "SITRUSBERRY", "CAREFUL"],
        ["GRASSYSURGE", "GRASSYSURGE", "ASSAULTVEST", "ADAMANT"],
        ["NONE", "NONE", "NONE", "SERIOUS"],
        ["NONE", "NONE", "NONE", "SERIOUS"],
    ]
    assert [p[12:18] for p in pokemon_fields] == [
        ["32;0;2;0;32;0", "135", "111", "90", "156", "80"],
        ["32;32;0;0;2;0", "194", "110", "72", "91", "105"],
        ["0;0;0;0;0;0", "135", "90", "145", "100", "131"],
        ["0;0;0;0;0;0", "100", "100", "100", "100", "100"],
    ]
    assert [[move.split(";")[0] for move in p[22:26]] for p in pokemon_fields] == [
        ["FAKEOUT", "FLAREBLITZ", "PARTINGSHOT", "PROTECT"],
        ["FAKEOUT", "GRASSYGLIDE", "WOODHAMMER", "UTURN"],
        ["TAILWIND", "BLEAKWINDSTORM", "NONE", "NONE"],
        ["SURGINGSTRIKES", "CLOSECOMBAT", "NONE", "NONE"],
    ]
    s1_opts, s2_opts = get_options(state)
    assert len(s1_opts) > 0
    assert len(s2_opts) > 0
    assert all(";" in opt for opt in s1_opts)
    assert all(";" in opt for opt in s2_opts)

    branches = generate_instructions(state, s1_opts[0], s2_opts[0])
    assert len(branches) > 0
    total_pct = sum(b.percentage for b in branches)
    assert abs(total_pct - 100.0) < 1e-2

    applied = state.apply_instructions(branches[0])
    assert applied.to_string() != ""
    reversed_state = applied.reverse_instructions(branches[0])
    assert reversed_state.to_string() == before

    mcts_res = monte_carlo_tree_search(state, duration_ms=50, iterations=50)
    assert mcts_res.total_visits > 0
    assert len(mcts_res.side_one) > 0
    assert len(mcts_res.side_two) > 0
    s1_opt_set = set(s1_opts)
    s2_opt_set = set(s2_opts)
    for entry in mcts_res.side_one:
        assert ";" in entry.move_choice
        assert len(entry.move_choice.split(";")) == 2
        assert entry.move_choice in s1_opt_set
    for entry in mcts_res.side_two:
        assert ";" in entry.move_choice
        assert len(entry.move_choice.split(";")) == 2
        assert entry.move_choice in s2_opt_set

    if (getattr(os, "process_cpu_count", os.cpu_count)() or 1) >= 2:
        mcts_threaded = monte_carlo_tree_search(
            state, duration_ms=50, iterations=20, threads=2
        )
        assert mcts_threaded.total_visits > 0
        assert all(e.move_choice in s1_opt_set for e in mcts_threaded.side_one)

    id_res = iterative_deepening_expectiminimax(state, duration_ms=50)
    assert len(id_res.side_one) > 0
    width = len(id_res.side_two)
    safest = max(
        range(len(id_res.side_one)),
        key=lambda i: min(id_res.matrix[i * width : (i + 1) * width]),
    )
    assert id_res.get_safest_move() == id_res.side_one[safest]


def test_vgc_team_preview_and_battle_is_over():
    state = State(
        side_one=Side(pokemon=_preview_team(), active_indices=["0", "1"]),
        side_two=Side(pokemon=_preview_team(), active_indices=["0", "1"]),
        team_preview=True,
    )
    assert battle_is_over(state) == 0.0

    s1_opts, s2_opts = get_options(state)
    assert len(s1_opts) == 90
    assert len(s2_opts) == 90
    assert all(len(opt.split(",")) == 4 and ";" not in opt for opt in s1_opts)

    branches = generate_instructions(state, s1_opts[0], s2_opts[0])
    assert abs(sum(b.percentage for b in branches) - 100.0) < 1e-2
    after_preview = state.apply_instructions(branches[0])
    assert after_preview.team_preview is False
    assert after_preview.side_one.active_indices is not None
    assert len(after_preview.side_one.active_indices) == 2

    alive_side = Side(
        pokemon=[Pokemon(id="incineroar", level=50, hp=100, maxhp=100)],
        active_indices=["0"],
    )
    fainted_side = Side(
        pokemon=[Pokemon(id="tornadus", level=50, hp=0, maxhp=100)],
        active_indices=["0"],
    )
    assert battle_is_over(State(side_one=alive_side, side_two=fainted_side)) == 1.0
    assert battle_is_over(State(side_one=fainted_side, side_two=alive_side)) == -1.0


@pytest.mark.parametrize("threads", [-1, 0, 65, 1 << 100])
def test_invalid_mcts_thread_count(threads):
    with pytest.raises(ValueError, match=r"threads must be in 1\.\.="):
        monte_carlo_tree_search(State(), iterations=1, threads=threads)


def test_mcts_thread_count_cannot_exceed_logical_cpu_count():
    cpu_count = os.cpu_count()
    if cpu_count is None or cpu_count >= 64:
        pytest.skip("the available-parallelism limit cannot be isolated on this host")
    with pytest.raises(ValueError, match=r"threads must be in 1\.\.="):
        monte_carlo_tree_search(State(), iterations=1, threads=cpu_count + 1)


@pytest.mark.parametrize(
    ("kwargs", "field"),
    [
        ({"id": "missing-species"}, "species"),
        ({"ability": "missing ability"}, "ability"),
        ({"base_ability": "missing ability"}, "base ability"),
        ({"item": "missing item"}, "item"),
        ({"moves": [Move(id="missing move")]}, "move"),
        ({"nature": "missing nature"}, "nature"),
        ({"types": ("normal", "missing-type")}, "type"),
        ({"base_types": ("normal", "missing-type")}, "type"),
        ({"tera_type": "missing-type"}, "type"),
        ({"status": "missing status"}, "status"),
    ],
)
def test_unknown_pokemon_identifier_raises_value_error(kwargs, field):
    state = State(side_one=Side(pokemon=[Pokemon(**kwargs)], active_indices=["0"]))
    with pytest.raises(ValueError, match=f"invalid {field}:"):
        state.to_string()


def test_normalized_field_and_move_identifiers():
    state = State(
        side_one=Side(
            pokemon=[
                Pokemon(
                    id="Rotom-Wash",
                    types=("ELECTRIC", "Wa ter"),
                    base_types=("Electric", "Water"),
                    status="Para-lyze",
                    nature="Mo-dest",
                    tera_type="Type less",
                    moves=[Move(id="Volt-Switch"), Move(id="Hydro Pump")],
                )
            ],
            active_indices=["0"],
        ),
        weather="Heavy Rain",
        terrain="Grassy-Terrain",
    )
    serialized = state.to_string()
    pokemon_fields = serialized.split("=")[0].split(",")
    assert pokemon_fields[0] == "ROTOMWASH"
    assert pokemon_fields[2:6] == ["ELECTRIC", "WATER"] * 2
    assert pokemon_fields[11] == "MODEST"
    assert pokemon_fields[18] == "PARALYZE"
    assert pokemon_fields[22].startswith("VOLTSWITCH;")
    assert pokemon_fields[23].startswith("HYDROPUMP;")
    assert pokemon_fields[-1] == "TYPELESS"
    assert serialized.endswith("/HEAVYRAIN;-1/GRASSYTERRAIN;5/false;0/false")
    assert calculate_damage(state, "Volt-Switch", "none", True) == calculate_damage(
        state, "voltswitch", "none", True
    )


@pytest.mark.parametrize("doubles_side", [None, "s1", "s2"])
def test_one_slot_pass_and_switch_options_round_trip(doubles_side):
    switch_team = [Pokemon(), Pokemon(id="none")]
    if doubles_side == "s1":
        switch_team.append(Pokemon(id="magikarp"))
    switching = Side(
        pokemon=switch_team,
        active_indices=["0", "2"] if doubles_side == "s1" else None,
        force_switch=True,
    )
    passing = Side(
        pokemon=[
            Pokemon(moves=[Move(id="tackle")]),
            Pokemon(moves=[Move(id="tackle")]),
        ],
        active_indices=["0", "1"] if doubles_side == "s2" else None,
    )
    state = State(side_one=switching, side_two=passing)
    options = get_options(state)
    assert options == (
        ["switch none;none" if doubles_side == "s1" else "switch none"],
        ["none;none" if doubles_side == "s2" else "none"],
    )
    result = monte_carlo_tree_search(state, iterations=1)
    for moves, expected in zip((result.side_one, result.side_two), options):
        assert [move.move_choice for move in moves] == expected

    switch, wait = (choices[0] for choices in options)
    branch = generate_instructions(state, switch, wait)[0]
    assert state.apply_instructions(branch).side_one.active_index == "1"
    if doubles_side != "s2":
        assert repr(generate_instructions(state, switch, "No Move")) == repr([branch])


@pytest.mark.parametrize("attacker_slot", [0, 1])
def test_damage_dealt_survives_pivot_continuation(attacker_slot):
    def pokemon(species, move, speed):
        return Pokemon(
            id=species, moves=[Move(id=move)], speed=speed, hp=300, maxhp=300
        )

    pivot_slot = 1 - attacker_slot
    attackers = [pokemon("scizor", "uturn", 120)] * 2
    attackers[attacker_slot] = pokemon("kangaskhan", "tackle", 130)
    defenders = [pokemon("magikarp", "splash", 40)] * 2
    defenders[attacker_slot] = pokemon("blastoise", "counter", 50)
    state = State(
        side_one=Side(
            pokemon=[*attackers, Pokemon(id="snorlax")], active_indices=["0", "1"]
        ),
        side_two=Side(pokemon=defenders, active_indices=["0", "1"]),
    )
    attacks = [f"uturn,{pivot_slot}"] * 2
    attacks[attacker_slot] = f"tackle,{attacker_slot}"
    responses = ["splash"] * 2
    responses[attacker_slot] = "counter"
    pivot = generate_instructions(state, ";".join(attacks), ";".join(responses))[0]
    pending = state.apply_instructions(pivot)
    dealt = 300 - pending.side_two.pokemon[attacker_slot].hp
    assert dealt > 0
    assert pending.side_one.pokemon[attacker_slot].hp == 300

    options = get_options(pending)
    assert options[0] == [
        "switch snorlax;none" if pivot_slot == 0 else "none;switch snorlax"
    ]
    continuation = generate_instructions(pending, options[0][0], options[1][0])[0]
    resumed = pending.apply_instructions(continuation)
    assert resumed.side_one.pokemon[attacker_slot].hp == 300 - 2 * dealt


def test_invalid_inputs_raise_value_error_never_panic():
    p0 = Pokemon(id="incineroar", level=50, moves=[Move(id="fakeout", pp=16)])
    p1 = Pokemon(id="rillaboom", level=50, moves=[Move(id="protect", pp=16)])

    for bad_indices in [[], ["0", "1", "2"], ["0", "0"], ["6"], ["-1"], ["abc"]]:
        with pytest.raises(ValueError):
            Side(pokemon=[p0, p1], active_indices=bad_indices)

    with pytest.raises(ValueError):
        Side(pokemon=[p0] * 7, active_indices=["0", "1"])

    with pytest.raises(ValueError):
        Pokemon(id="incineroar", moves=[Move(id="tackle", pp=16)] * 5)

    state = _integration_api_style_state()
    _, s2_opts = get_options(state)
    valid_s2 = s2_opts[0]

    for bad_action in [
        "foo;bar",
        "fakeout,2;protect",
        "fakeout,-3;protect",
        "protect,0;fakeout,0",
        "incineroar,rillaboom,none,none",
        "",
    ]:
        with pytest.raises(ValueError):
            generate_instructions(state, bad_action, valid_s2)

    with pytest.raises(ValueError):
        calculate_damage(state, "notamove", "tailwind", True)

    with pytest.raises(ValueError):
        calculate_damage(state, "fakeout", "notamove", True)

    parts = state.to_string().split("/")
    s1_fields = parts[0].split("=")
    s1_fields[11] = "99"
    bad_boost_serialized = "/".join(["=".join(s1_fields)] + parts[1:])

    for bad_serialized in [
        "",
        "corrupt",
        "a/b/c/d/e/f",
        bad_boost_serialized,
    ]:
        with pytest.raises(ValueError):
            State.from_string(bad_serialized)

    for invalid_state in [
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            weather="bogus_weather",
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            terrain="bogus_terrain",
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            weather="sun",
            weather_turns_remaining=40,
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            weather="sun",
            weather_turns_remaining=-2,
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            terrain="electricterrain",
            terrain_turns_remaining=40,
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            terrain_turns_remaining=-2,
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            trick_room=True,
            trick_room_turns_remaining=40,
        ),
        State(
            side_one=state.side_one,
            side_two=state.side_two,
            trick_room_turns_remaining=-2,
        ),
        State(
            side_one=Side(
                pokemon=[Pokemon(id="incineroar", level=50, hp=200, maxhp=100)],
                active_indices=["0"],
            ),
            side_two=state.side_two,
        ),
        State(
            side_one=Side(
                pokemon=[Pokemon(id="incineroar", level=0, hp=100, maxhp=100)],
                active_indices=["0"],
            ),
            side_two=state.side_two,
        ),
        State(
            side_one=Side(
                pokemon=[Pokemon(id="incineroar", nature="notanature")],
                active_indices=["0"],
            ),
            side_two=state.side_two,
        ),
        State(
            side_one=Side(
                pokemon=[Pokemon(id="incineroar", status="notastatus")],
                active_indices=["0"],
            ),
            side_two=state.side_two,
        ),
    ]:
        with pytest.raises(ValueError):
            get_options(invalid_state)


def test_default_state_kwargs_with_field_conditions_and_mcts():
    base = _integration_api_style_state()

    doubles_field_state = State(
        side_one=base.side_one,
        side_two=base.side_two,
        terrain="electricterrain",
        trick_room=True,
    )
    assert doubles_field_state.terrain_turns_remaining == 5
    assert doubles_field_state.trick_room_turns_remaining == 5
    serialized = doubles_field_state.to_string()
    assert serialized.endswith("/NONE;-1/ELECTRICTERRAIN;5/true;5/false")
    assert State.from_string(serialized).to_string() == serialized
    s1_opts, _ = get_options(doubles_field_state)
    doubles_res = monte_carlo_tree_search(
        doubles_field_state, duration_ms=50, iterations=20
    )
    assert doubles_res.total_visits > 0
    assert all(entry.move_choice in set(s1_opts) for entry in doubles_res.side_one)

    with_weather = State(
        side_one=base.side_one,
        side_two=base.side_two,
        weather="sun",
        terrain="electricterrain",
        terrain_turns_remaining=-1,
        trick_room=True,
        trick_room_turns_remaining=-1,
    )
    assert with_weather.weather_turns_remaining == -1
    assert with_weather.terrain_turns_remaining == 5
    assert with_weather.trick_room_turns_remaining == 5
    assert with_weather.to_string().endswith("/SUN;-1/ELECTRICTERRAIN;5/true;5/false")
    assert (
        monte_carlo_tree_search(
            with_weather, duration_ms=50, iterations=10
        ).total_visits
        > 0
    )

    explicit_turns = State(
        side_one=base.side_one,
        side_two=base.side_two,
        weather="rain",
        weather_turns_remaining=3,
        terrain="grassyterrain",
        terrain_turns_remaining=3,
        trick_room=True,
        trick_room_turns_remaining=2,
    )
    assert explicit_turns.to_string().endswith("/RAIN;3/GRASSYTERRAIN;3/true;2/false")

    explicit_zero = State(
        side_one=base.side_one,
        side_two=base.side_two,
        terrain="electricterrain",
        terrain_turns_remaining=0,
        trick_room=True,
        trick_room_turns_remaining=0,
    )
    assert explicit_zero.terrain_turns_remaining == 0
    assert explicit_zero.trick_room_turns_remaining == 0
    with pytest.raises(ValueError, match="turns_remaining"):
        explicit_zero.to_string()

    legacy_inactive = State(
        side_one=base.side_one,
        side_two=base.side_two,
        weather="none",
        weather_turns_remaining=-1,
        terrain="none",
        terrain_turns_remaining=-1,
        trick_room=False,
        trick_room_turns_remaining=-1,
    )
    legacy_serialized = legacy_inactive.to_string()
    assert legacy_serialized.endswith("/NONE;-1/NONE;0/false;0/false")
    assert State.from_string(legacy_serialized).to_string() == legacy_serialized
    legacy_res = monte_carlo_tree_search(legacy_inactive, duration_ms=50, iterations=20)
    assert legacy_res.total_visits > 0


@pytest.mark.parametrize(
    "suffix",
    [";t:", ";t:1", ";t:0:0:0:0:0:300", ";t:0:0:x:0:0:0", ";t:0:0:0:0:0:0:0:0"],
)
@pytest.mark.parametrize("active_indices", [["0"], ["0", "1"]])
def test_malformed_timed_volatiles_raise_value_error(active_indices, suffix):
    base = _integration_api_style_state()
    side = Side(pokemon=base.side_one.pokemon, active_indices=active_indices)
    serialized = State(side_one=side, side_two=side).to_string()
    malformed = serialized.replace("=0;0;0;0;0;0=", f"=0;0;0;0;0;0{suffix}=")
    assert malformed != serialized
    with pytest.raises(ValueError):
        State.from_string(malformed)


def test_trap_source_survives_serialization():
    def mon(species, move):
        return Pokemon(
            id=species, level=50, hp=300, maxhp=300, speed=100, moves=[Move(id=move)]
        )

    state = State(
        side_one=Side(
            pokemon=[mon("charizard", "firespin")]
            + [mon(name, "splash") for name in ("snorlax", "pikachu", "eevee")],
            active_indices=["0", "1"],
        ),
        side_two=Side(
            pokemon=[mon("snorlax", "splash"), mon("pikachu", "splash")],
            active_indices=["0", "1"],
        ),
    )
    trapped = next(
        after
        for branch in generate_instructions(state, "firespin,0;splash", "splash;splash")
        for after in [state.apply_instructions(branch)]
        if after.side_two.volatile_status_durations.timed[5]
    )
    assert trapped.side_two.volatile_status_durations.timed[6] == 1
    for action, active in [
        ("firespin,1;switch pikachu", True),
        ("switch eevee;splash", False),
    ]:
        trapped = State.from_string(trapped.to_string())
        trapped = trapped.apply_instructions(
            generate_instructions(trapped, action, "splash;splash")[0]
        )
        assert bool(trapped.side_two.volatile_status_durations.timed[6]) == active


def test_doubles_effects_round_trip():
    def mon(species, move):
        return Pokemon(
            id=species, level=50, hp=100, maxhp=100, speed=100, moves=[Move(id=move)]
        )

    state = State(
        side_one=Side(
            pokemon=[
                mon("clefairy", "healingwish"),
                mon("kadabra", "allyswitch"),
                mon("snorlax", "tackle"),
            ],
            active_indices=["0", "1"],
        ),
        side_two=Side(
            pokemon=[mon("snorlax", "splash"), mon("snorlax", "splash")],
            active_indices=["0", "1"],
        ),
    )
    branch = generate_instructions(state, "healingwish;allyswitch", "splash;splash")[0]
    after = state.apply_instructions(branch)
    serialized = after.to_string()
    assert ";d:" in serialized
    assert State.from_string(serialized).to_string() == serialized


def test_ally_switch_streak_round_trip():
    side = Side(
        pokemon=[Pokemon(hp=100, maxhp=100), Pokemon(hp=100, maxhp=100)],
        active_indices=["0", "1"],
    )
    first, rest = State(side_one=side, side_two=side).to_string().split("/", 1)
    fields = first.split("=")
    fields[9] = "0;0;0;0;0;0;1"
    serialized = "/".join(["=".join(fields), rest])
    assert State.from_string(serialized).to_string() == serialized


def test_double_ko_is_terminal():
    fainted = Side(
        pokemon=[Pokemon(id="snorlax", hp=0, maxhp=100)] * 2, active_indices=["0", "1"]
    )
    assert battle_is_over(State(side_one=fainted, side_two=fainted)) != 0.0


@pytest.mark.skipif(
    Pokemon().evs != (11, 11, 11, 11, 11, 11),
    reason="requires poke-engine built with champions feature",
)
def test_champions_stat_points_above_32_raise_value_error():
    base = _integration_api_style_state()
    serialized = base.to_string()

    invalid_serialized = serialized.replace("32;0;2;0;32;0", "0;252;0;0;0;252", 1)
    assert invalid_serialized != serialized
    with pytest.raises(ValueError, match="Champions stat points"):
        State.from_string(invalid_serialized)

    invalid_state = State(
        side_one=Side(
            pokemon=[Pokemon(id="starmie", evs=(0, 252, 0, 0, 0, 252))],
            active_indices=["0"],
        ),
        side_two=base.side_two,
    )
    with pytest.raises(ValueError, match="Champions stat points"):
        get_options(invalid_state)
