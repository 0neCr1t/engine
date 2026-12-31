import os

import pytest

from poke_engine import Move, Pokemon, Side, State, Weather, generate_instructions


@pytest.mark.skipif(
    os.environ.get("POKE_ENGINE_EXPECT_EARLY_RESIDUALS") != "1",
    reason="requires a gen2 or gen3 build",
)
def test_pending_residuals_survive_python_state_round_trip():
    state = State(
        side_one=Side(
            pokemon=[
                Pokemon(id="pikachu", hp=1, moves=[Move(id="splash", pp=20)]),
                Pokemon(id="blissey", hp=80, maxhp=160, item="leftovers"),
            ],
        ),
        side_two=Side(
            pokemon=[
                Pokemon(
                    id="snorlax",
                    hp=80,
                    maxhp=160,
                    speed=200,
                    moves=[Move(id="seismictoss", pp=20)],
                ),
            ],
        ),
        weather=Weather.SAND,
        weather_turns_remaining=3,
    )
    initial = state.to_string()
    assert not state.end_of_turn_pending

    (knockout,) = generate_instructions(state, "splash", "seismictoss")
    pending = state.apply_instructions(knockout)
    assert pending.end_of_turn_pending
    assert pending.weather_turns_remaining == 3
    assert pending.to_string().endswith("/eot")
    assert pending.reverse_instructions(knockout).to_string() == initial

    reloaded = State.from_string(pending.to_string())
    assert reloaded.end_of_turn_pending
    (replacement,) = generate_instructions(reloaded, "blissey", "none")
    finished = reloaded.apply_instructions(replacement)
    assert not finished.end_of_turn_pending
    assert finished.weather_turns_remaining == 2
    assert finished.reverse_instructions(replacement).to_string() == pending.to_string()
