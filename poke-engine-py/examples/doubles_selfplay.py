"""Champions VGC Regulation M-D self-play with random legal actions.

Requires poke-engine built with champions + doubles features:
    maturin develop --no-default-features --features "champions,doubles"
"""

import random

from poke_engine import (
    Side,
    State,
    battle_is_over,
    generate_instructions,
    get_options,
)
from doubles_mcts import build_champions_team


def main() -> None:
    rng = random.Random(42)
    team = build_champions_team()
    state = State(
        side_one=Side(pokemon=team, active_indices=["0", "1"]),
        side_two=Side(pokemon=team, active_indices=["0", "1"]),
        team_preview=True,
    )

    step = 0
    max_steps = 100
    while battle_is_over(state) == 0.0 and step < max_steps:
        s1_opts, s2_opts = get_options(state)
        a1 = rng.choice(s1_opts)
        a2 = rng.choice(s2_opts)
        branches = generate_instructions(state, a1, a2)
        chosen = rng.choices(branches, weights=[b.percentage for b in branches], k=1)[0]
        phase = "preview" if state.team_preview else f"step {step}"
        print(f"[{phase}] s1={a1} | s2={a2} (branches={len(branches)})")
        state = state.apply_instructions(chosen)
        step += 1

    outcome = battle_is_over(state)
    print(f"Finished in {step} decisions, battle_is_over={outcome}")


if __name__ == "__main__":
    main()
