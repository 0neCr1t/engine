import os
import sys
import threading
import time
from functools import partial

import pytest

from poke_engine import (
    Move,
    Pokemon,
    Side,
    State,
    iterative_deepening_expectiminimax,
    monte_carlo_tree_search,
)
from .test_poke_engine import state

CPU_COUNT = getattr(os, "process_cpu_count", os.cpu_count)() or 1
THREADS = [1, 2] if CPU_COUNT >= 2 else [1]
SEARCHES = [iterative_deepening_expectiminimax] + [
    partial(monte_carlo_tree_search, threads=threads) for threads in THREADS
]
SEARCH_IDS = ["id"] + [f"mcts-{threads}" for threads in THREADS]
ONE_CHOOSING_SIDE = [(("tackle",), ()), ((), ("tackle",))]


def _splash_side(*extra_moves: str, speed: int = 100) -> Side:
    return Side(
        pokemon=[
            Pokemon(
                id="pikachu",
                types=("electric", "typeless"),
                hp=100,
                maxhp=100,
                speed=speed,
                terastallized=True,
                moves=[Move(id=move, pp=32) for move in ("splash", *extra_moves)],
            )
        ]
    )


@pytest.mark.parametrize("search", SEARCHES, ids=SEARCH_IDS)
def test_timed_search_releases_gil(search):
    ready = threading.Event()
    begin = threading.Event()
    progressed = threading.Event()

    def worker():
        ready.set()
        begin.wait()
        progressed.set()

    thread = threading.Thread(target=worker)
    thread.start()
    ready.wait()
    interval = sys.getswitchinterval()
    try:
        sys.setswitchinterval(1.0)
        begin.set()
        search(state, duration_ms=150)
        assert progressed.is_set()
    finally:
        sys.setswitchinterval(interval)
        begin.set()
        thread.join()


@pytest.mark.parametrize("threads", THREADS)
def test_single_option_timed_search_stops_early(threads):
    single_options = State(side_one=_splash_side(), side_two=_splash_side())
    start = time.monotonic()
    result = monte_carlo_tree_search(
        single_options, duration_ms=60_000, threads=threads
    )
    assert time.monotonic() - start < 30
    assert len(result.side_one) == len(result.side_two) == 1
    assert 1000 <= result.total_visits <= 1000 + threads - 1


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize("iterations", [1, 128, 1001])
def test_fixed_iteration_search_respects_the_shared_budget(iterations, threads):
    battle = State(side_one=_splash_side("tackle"), side_two=_splash_side("tackle"))
    result = monte_carlo_tree_search(
        battle, duration_ms=0, iterations=iterations, threads=threads
    )
    assert result.total_visits == iterations
    assert sum(option.visits for option in result.side_one) == iterations
    assert sum(option.visits for option in result.side_two) == iterations


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize(("iterations", "expected"), [(1, 1), (1_000_000, 100)])
def test_fixed_iteration_search_with_one_option(iterations, expected, threads):
    battle = State(side_one=_splash_side(), side_two=_splash_side())
    result = monte_carlo_tree_search(battle, iterations=iterations, threads=threads)
    assert len(result.side_one) == len(result.side_two) == 1
    assert result.total_visits == expected


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize(("side_one_moves", "side_two_moves"), ONE_CHOOSING_SIDE)
def test_fixed_iterations_are_kept_while_one_side_chooses(
    side_one_moves, side_two_moves, threads
):
    battle = State(
        side_one=_splash_side(*side_one_moves),
        side_two=_splash_side(*side_two_moves),
    )
    result = monte_carlo_tree_search(battle, iterations=20_000, threads=threads)
    assert result.total_visits == 20_000


@pytest.mark.parametrize("threads", THREADS)
def test_single_option_search_respects_an_exhausted_budget(threads):
    single_option = State(side_one=_splash_side(), side_two=_splash_side("tackle"))
    result = monte_carlo_tree_search(single_option, duration_ms=0, threads=threads)
    assert len(result.side_one) == 1
    assert result.total_visits == 0


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize(("side_one_moves", "side_two_moves"), ONE_CHOOSING_SIDE)
def test_one_choosing_side_keeps_the_time_budget(
    side_one_moves, side_two_moves, threads
):
    battle = State(
        side_one=_splash_side(*side_one_moves),
        side_two=_splash_side(*side_two_moves),
    )
    start = time.monotonic()
    result = monte_carlo_tree_search(battle, duration_ms=200, threads=threads)
    assert time.monotonic() - start >= 0.19
    assert len(result.side_one) == 1 + len(side_one_moves)
    assert len(result.side_two) == 1 + len(side_two_moves)


@pytest.mark.parametrize("search", SEARCHES, ids=SEARCH_IDS)
def test_largest_duration_is_accepted(search):
    single_options = State(side_one=_splash_side(), side_two=_splash_side(speed=50))
    result = search(single_options, duration_ms=2**64 - 1)
    assert len(result.side_one) == len(result.side_two) == 1
