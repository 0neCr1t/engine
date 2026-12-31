import os

import pytest

from poke_engine import (
    Move,
    Pokemon,
    Side,
    State,
    VolatileStatusDurations,
    generate_instructions,
)


def fighter(move, speed):
    return Pokemon(hp=400, maxhp=400, speed=speed, moves=[Move(id=move, pp=20)])


@pytest.mark.skipif(
    os.environ.get("POKE_ENGINE_EXPECT_GEN1") != "1", reason="requires a gen1 build"
)
def test_partial_trap_lock_survives_python_state_round_trip():
    state = State(
        side_one=Side(
            pokemon=[fighter("wrap", 200)],
            volatile_status_durations=VolatileStatusDurations(
                partial_trap_lock=(0, 1, 14)
            ),
        ),
        side_two=Side(
            pokemon=[fighter("tackle", 100)], volatile_statuses={"partiallytrapped"}
        ),
    )
    initial = state.to_string()
    assert ";p:0:1:14=" in initial
    reloaded = State.from_string(initial)
    durations = reloaded.side_one.volatile_status_durations
    assert durations.partial_trap_lock == (0, 1, 14)

    branches = generate_instructions(reloaded, "wrap", "none")
    assert [branch.percentage for branch in branches] == [37.5, 62.5]
    locks = []
    for branch in branches:
        after = reloaded.apply_instructions(branch)
        locks.append(after.side_one.volatile_status_durations.partial_trap_lock)
        assert after.side_two.pokemon[0].hp == 386
        assert after.reverse_instructions(branch).to_string() == reloaded.to_string()
    assert locks == [None, (0, 2, 14)]

    with pytest.raises(ValueError):
        State.from_string(initial.replace(";p:0:1:14=", ";p:0:5:14="))


@pytest.mark.parametrize("lock", [(4, 1, 14), (0, 0, 14), (0, 5, 14), (0, 1, -1)])
def test_out_of_range_partial_trap_lock_raises_value_error(lock):
    assert VolatileStatusDurations().partial_trap_lock is None
    with pytest.raises(ValueError):
        VolatileStatusDurations(partial_trap_lock=lock)
