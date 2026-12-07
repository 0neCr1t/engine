from poke_engine import IterativeDeepeningResult


def test_get_safest_move_preserves_singles_result():
    result = IterativeDeepeningResult(
        side_one=["tackle", "protect"],
        side_two=["tackle", "sandattack"],
        matrix=[0.0, -1.0, 1.0, 1.0],
        depth_searched=1,
    )

    assert result.get_safest_move() == "tackle"
