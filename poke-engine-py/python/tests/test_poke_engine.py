import os

import pytest

import poke_engine
from poke_engine import (
    State,
    Side,
    Move,
    Pokemon,
    VolatileStatusDurations,
    monte_carlo_tree_search,
    generate_instructions,
    calculate_damage,
    iterative_deepening_expectiminimax,
    Weather,
    Terrain,
)

state = State(
    side_one=Side(
        pokemon=[
            Pokemon(
                id="squirtle",
                level=100,
                types=("water", "typeless"),
                base_types=("water", "rock"),
                hp=100,
                maxhp=100,
                attack=100,
                defense=100,
                special_attack=100,
                special_defense=100,
                speed=100,
                status="none",
                moves=[
                    Move(id="watergun", pp=32),
                    Move(id="tackle", pp=32),
                    Move(id="quickattack", pp=32),
                    Move(id="leer", pp=32),
                ],
            ),
        ]
    ),
    side_two=Side(
        pokemon=[
            Pokemon(
                id="charmander",
                level=100,
                types=("fire", "typeless"),
                hp=100,
                maxhp=100,
                attack=100,
                defense=100,
                special_attack=100,
                special_defense=100,
                speed=100,
                status="none",
                moves=[
                    Move(id="ember", pp=32),
                    Move(id="tackle", pp=32),
                    Move(id="quickattack", pp=32),
                    Move(id="leer", pp=32),
                ],
            ),
        ]
    ),
    weather="none",
    weather_turns_remaining=-1,
    terrain="none",
    terrain_turns_remaining=-1,
    trick_room=False,
    trick_room_turns_remaining=-1,
)


def test_state_can_be_converted_to_and_from_a_string():
    serialized = state.to_string()
    State.from_string(serialized)
    serialized_again = state.to_string()
    assert serialized == serialized_again


def test_timed_volatiles_round_trip():
    timed = [0x12, 2, 5, 5, 5, 5, 0]
    assert VolatileStatusDurations().timed == [0] * 7
    assert ";t:" not in state.to_string()
    blocked = State(
        side_one=Side(
            pokemon=state.side_one.pokemon,
            volatile_statuses={"disable", "throatchop", "partiallytrapped"},
            volatile_status_durations=VolatileStatusDurations(timed=timed),
        ),
        side_two=state.side_two,
    )
    serialized = blocked.to_string()
    assert "=0;0;0;0;0;0;t:18:2:5:5:5:5=" in serialized
    restored = State.from_string(serialized)
    assert restored.side_one.volatile_status_durations.timed == timed
    after = restored.apply_instructions(
        generate_instructions(restored, "watergun", "leer")[0]
    )
    assert after.side_one.volatile_status_durations.timed == [0x11, 1, 5, 5, 5, 4, 0]


def test_timed_volatiles_need_seven_values():
    with pytest.raises(ValueError):
        VolatileStatusDurations(timed=[0] * 6)


@pytest.mark.parametrize(
    "timed",
    [
        [0, 0, 0, 0, 0, -128, 0],
        [0, 0, 0, 0, 0, 100, 0],
        [0x41, 0, 0, 0, 0, 0, 0],
        [0x10, 0, 0, 0, 0, 0, 0],
        [0, 9, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 13],
    ],
)
def test_out_of_range_timed_volatiles_raise_value_error(timed):
    with pytest.raises(ValueError):
        VolatileStatusDurations(timed=timed)
    serialized = state.to_string()
    suffix = ":".join(str(value) for value in timed)
    invalid = serialized.replace("=0;0;0;0;0;0=", f"=0;0;0;0;0;0;t:{suffix}=", 1)
    assert invalid != serialized
    with pytest.raises(ValueError):
        State.from_string(invalid)


@pytest.mark.parametrize(
    "suffix",
    [";t:", ";t:1", ";t:0:0:0:0:0:300", ";t:0:0:x:0:0:0", ";t:0:0:0:0:0:0:0:0"],
)
def test_malformed_timed_volatile_text_raises_value_error(suffix):
    serialized = state.to_string()
    malformed = serialized.replace("=0;0;0;0;0;0=", f"=0;0;0;0;0;0{suffix}=", 1)
    assert malformed != serialized
    with pytest.raises(ValueError):
        State.from_string(malformed)


def test_monte_carlo_search():
    monte_carlo_tree_search(state, 10)


def test_iterative_deepening_search():
    iterative_deepening_expectiminimax(state, 10)


def test_get_instructions():
    generate_instructions(state, "watergun", "ember")


def test_calculate_damage():
    calculate_damage(state, "watergun", "ember", True)


def test_generate_instructions_errors_when_move_does_not_exist():
    with pytest.raises(ValueError):
        generate_instructions(state, "not_a_move", "ember")


def test_transform_snapshot_survives_text_objects_and_reverse():
    def side(species, move):
        pokemon = Pokemon(id=species, hp=100, maxhp=100, moves=[Move(id=move, pp=10)])
        return Side(pokemon=[pokemon])

    before = State(
        side_one=side("ditto", "transform"), side_two=side("squirtle", "splash")
    )
    assert before.side_one.pokemon[0].transform_original is None
    branches = generate_instructions(before, "transform", "splash")
    assert sum(branch.percentage for branch in branches) == pytest.approx(100)
    after = before.apply_instructions(branches[0])
    transformed = after.side_one.pokemon[0]
    assert transformed.id == "SQUIRTLE"
    snapshot = transformed.transform_original
    assert snapshot.split(",")[0] == "DITTO"
    assert len(snapshot.split(",")) == 29

    text = after.to_string()
    assert State.from_string(text).to_string() == text
    rebuilt = Pokemon(
        id="squirtle",
        hp=100,
        maxhp=100,
        moves=[Move(id="splash", pp=5)],
        transform_original=snapshot,
    )
    assert rebuilt.transform_original == snapshot
    rebuilt_text = State(
        side_one=Side(pokemon=[rebuilt]), side_two=side("squirtle", "splash")
    ).to_string()
    assert ",t:" + snapshot.replace(",", "~") in rebuilt_text
    reverted = after.reverse_instructions(branches[0])
    assert reverted.to_string() == before.to_string()


def test_malformed_transform_snapshots_raise_value_error():
    def state_with(snapshot):
        pokemon = Pokemon(id="squirtle", hp=100, maxhp=100, transform_original=snapshot)
        return State(side_one=Side(pokemon=[pokemon]), side_two=state.side_two)

    valid = state_with(None).to_string().split("=")[0]
    fields = valid.split(",")
    assert len(fields) == 29
    text = state_with(valid).to_string()
    assert State.from_string(text).to_string() == text
    wire = text.split(",t:")[1].split("=")[0]
    assert len(wire.split("~")) == 29
    with pytest.raises(ValueError):
        State.from_string(text.replace("~", ","))

    def replaced(index, value):
        return ",".join(fields[:index] + [value] + fields[index + 1 :])

    for snapshot in [
        "",
        "ditto",
        "\0",
        ",".join(fields[:-1]),
        valid + ",0",
        valid + ",t:" + wire,
        replaced(0, "notapokemon"),
        replaced(1, "x"),
        replaced(1, "0"),
        replaced(6, "200"),
        replaced(8, "notanability"),
        replaced(13, "-5"),
        replaced(21, "NaN"),
        replaced(22, "NONE;true;120"),
        replaced(22, "notamove;true;5"),
    ]:
        with pytest.raises(ValueError):
            state_with(snapshot).to_string()
        for separator in ["~", ","]:
            bad = text.replace(wire, snapshot.replace(",", separator), 1)
            with pytest.raises(ValueError):
                State.from_string(bad)


def _side(pokemon=None, **kwargs):
    return Side(pokemon=[pokemon or Pokemon(moves=[Move(id="tackle")])], **kwargs)


def _state(side_one=None, side_two=None, **kwargs):
    return State(side_one=side_one or _side(), side_two=side_two or _side(), **kwargs)


INVALID_INPUTS = {
    "status": lambda: _state(_side(Pokemon(status="par"))).to_string(),
    "weather": lambda: _state(weather="sunny").to_string(),
    "terrain": lambda: _state(terrain="grassy").to_string(),
    "empty-text": lambda: State.from_string(""),
    "truncated-text": lambda: State.from_string(_state().to_string()[:200]),
    "boost": lambda: monte_carlo_tree_search(_state(_side(attack_boost=7)), 10),
    "rest-turns": lambda: generate_instructions(
        _state(_side(Pokemon(status="sleep", rest_turns=9))), "none", "tackle"
    ),
    "pending-move": lambda: monte_carlo_tree_search(
        _state(
            _side(force_switch=True), _side(switch_out_move_second_saved_move="surf")
        ),
        10,
    ),
    "species": lambda: _state(_side(Pokemon(id="nidoran"))).to_string(),
    "type": lambda: _state(_side(Pokemon(types=("fuego", "typeless")))).to_string(),
    "ability": lambda: _state(_side(Pokemon(ability="roughskinn"))).to_string(),
    "item": lambda: _state(_side(Pokemon(item="lifeorbb"))).to_string(),
    "move": lambda: _state(_side(Pokemon(moves=[Move(id="fakeoutt")]))).to_string(),
    "damage-move": lambda: calculate_damage(State(), "tackel", "tackle", True),
    "empty-team-preview": lambda: monte_carlo_tree_search(
        State(side_one=Side(pokemon=[Pokemon(hp=0)] * 6), team_preview=True), 10
    ),
    "zero-turn-weather": lambda: _state(
        weather="rain", weather_turns_remaining=0
    ).to_string(),
    "zero-turn-terrain": lambda: _state(
        terrain="electricterrain", terrain_turns_remaining=0
    ).to_string(),
    "zero-turn-trick-room": lambda: _state(
        trick_room=True, trick_room_turns_remaining=0
    ).to_string(),
    "seven-pokemon": lambda: Side(pokemon=[Pokemon()] * 7),
    "five-moves": lambda: Pokemon(moves=[Move()] * 5),
}


@pytest.mark.parametrize("call", INVALID_INPUTS.values(), ids=INVALID_INPUTS.keys())
def test_invalid_input_raises_value_error(call):
    with pytest.raises(ValueError):
        call()


@pytest.mark.skipif(
    os.environ.get("POKE_ENGINE_EXPECT_EARLY_RESIDUALS") != "1",
    reason="requires a gen2 or gen3 build",
)
@pytest.mark.parametrize(
    "move",
    [
        "geomancy",
        "meteorbeam",
        "solarblade",
        "freezeshock",
        "iceburn",
        "electroshot",
        "phantomforce",
        "shadowforce",
        "skydrop",
    ],
)
def test_later_charge_moves_raise_value_error(move):
    user = Pokemon(moves=[Move(id=move)])
    for team in ([user], [Pokemon(), user]):
        with pytest.raises(ValueError, match="move"):
            _state(Side(pokemon=team)).to_string()


@pytest.mark.skipif(
    poke_engine.DOUBLES_ENABLED, reason="doubles builds read 55-field sides"
)
def test_doubles_position_raises_value_error_without_doubles():
    fields = _state().to_string().split("/")
    fields[:2] = [side + "=0" * 26 for side in fields[:2]]
    with pytest.raises(ValueError, match="side has 55 fields, expected 29"):
        State.from_string("/".join(fields))


@pytest.mark.skipif(
    os.environ.get("POKE_ENGINE_EXPECT_GEN1") == "1"
    or os.environ.get("POKE_ENGINE_EXPECT_EARLY_RESIDUALS") == "1",
    reason="gen1, gen2 and gen3 lack some of these names",
)
def test_names_with_spaces_and_hyphens_are_normalized():
    pokemon = Pokemon(
        id="Nidoran-F",
        ability="Rough Skin",
        item="Life Orb",
        moves=[Move(id="Fake Out")],
    )
    text = _state(_side(pokemon), terrain="Grassy Terrain").to_string()
    restored = State.from_string(text)
    normalized = restored.side_one.pokemon[0]
    assert (normalized.id, normalized.ability, normalized.item) == (
        "NIDORANF",
        "ROUGHSKIN",
        "LIFEORB",
    )
    assert normalized.moves[0].id == "FAKEOUT"
    assert restored.terrain == "GRASSYTERRAIN"


@pytest.mark.skipif(poke_engine.DOUBLES_ENABLED, reason="singles action text")
@pytest.mark.parametrize("action", ["No Move", "none", "switch charmander"])
def test_calculate_damage_accepts_actions_without_damage(action):
    rolls, _ = calculate_damage(state, action, "ember", True)
    assert rolls == [0, 0]


def test_field_turn_defaults_and_expiry():
    default = State()
    assert default.weather_turns_remaining == -1
    assert default.terrain_turns_remaining == 0
    assert default.trick_room_turns_remaining == 0
    assert State(weather="rain").weather_turns_remaining == -1
    assert State(terrain="electricterrain").terrain_turns_remaining == 5
    assert State(trick_room=True).trick_room_turns_remaining == 5

    splash_side = Side(pokemon=[Pokemon(moves=[Move(id="splash")])])
    active = State(
        side_one=splash_side,
        side_two=splash_side,
        weather="rain",
        weather_turns_remaining=5,
        terrain="electricterrain",
        trick_room=True,
    )
    assert active.terrain_turns_remaining == 5
    assert active.trick_room_turns_remaining == 5

    for _ in range(5):
        branch = generate_instructions(active, "splash", "splash")[0]
        active = active.apply_instructions(branch)
    assert active.weather == "NONE"
    assert active.weather_turns_remaining == 0
    assert active.terrain == "NONE"
    assert active.terrain_turns_remaining == 0
    assert active.trick_room is False
    assert active.trick_room_turns_remaining == 0


def test_apply_and_reverse_instructions_validate_resulting_state():
    one = lambda **kw: Side(pokemon=[Pokemon(moves=[Move(id="swordsdance")])], **kw)
    foe = Side(pokemon=[Pokemon(moves=[Move(id="tackle")])])
    source = State(side_one=one(), side_two=foe)
    branch = generate_instructions(source, "swordsdance", "tackle")[0]

    applied = source.apply_instructions(branch)
    assert applied.reverse_instructions(branch).to_string() == source.to_string()

    boosted = State(side_one=one(attack_boost=6), side_two=foe)
    with pytest.raises(ValueError, match="boosts"):
        boosted.apply_instructions(branch)

    with pytest.raises(ValueError, match="hp"):
        source.reverse_instructions(branch)

    dropped = State(
        side_one=Side(
            pokemon=[Pokemon(hp=50, maxhp=100, moves=[Move(id="swordsdance")])],
            attack_boost=-6,
        ),
        side_two=foe,
    )
    with pytest.raises(ValueError, match="boosts"):
        dropped.reverse_instructions(branch)


def test_empty_team_preview_raises_value_error():
    empty = State(side_one=Side(pokemon=[Pokemon(hp=0)] * 6), team_preview=True)
    with pytest.raises(ValueError, match="team_preview"):
        monte_carlo_tree_search(empty, 10)
    with pytest.raises(ValueError, match="team_preview"):
        iterative_deepening_expectiminimax(empty, 10)
