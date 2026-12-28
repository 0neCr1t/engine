import pytest

from poke_engine import (
    State,
    Side,
    Move,
    Pokemon,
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
