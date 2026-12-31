from poke_engine import IterativeDeepeningResult


def test_get_safest_move_returns_the_best_worst_case():
    result = IterativeDeepeningResult(
        side_one=["tackle", "protect"],
        side_two=["tackle", "sandattack"],
        matrix=[0.0, -1.0, 1.0, 1.0],
        depth_searched=1,
    )

    assert result.get_safest_move() == "protect"


def test_get_safest_move_ignores_pruned_entries_like_pick_safest():
    pruned = float("nan")
    result = IterativeDeepeningResult(
        side_one=["tackle", "surf", "growl", "protect"],
        side_two=["tackle", "sandattack", "growl"],
        matrix=[1.0, 2.0, 3.0, 1.0, pruned, pruned, 2.0, 3.0, 4.0, 5.0, 4.0, 6.0],
        depth_searched=1,
    )

    assert result.get_safest_move() == "protect"
