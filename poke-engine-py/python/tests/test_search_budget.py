import sys
import threading

import pytest

from poke_engine import iterative_deepening_expectiminimax, monte_carlo_tree_search
from .test_poke_engine import state


@pytest.mark.parametrize(
    "search", [iterative_deepening_expectiminimax, monte_carlo_tree_search]
)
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
