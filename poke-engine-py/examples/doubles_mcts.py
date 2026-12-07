"""Run MCTS on a Champions VGC Regulation M-D doubles battle state.

Requires poke-engine built with champions + doubles features:
    maturin develop --no-default-features --features "champions,doubles"
"""

from poke_engine import Move, Pokemon, Side, State, monte_carlo_tree_search


def _pokemon(species, types, ability, item, nature, evs, stats, weight_kg, moves):
    hp, attack, defense, special_attack, special_defense, speed = stats
    return Pokemon(
        id=species,
        level=50,
        types=types,
        base_types=types,
        hp=hp,
        maxhp=hp,
        ability=ability,
        item=item,
        nature=nature,
        evs=evs,
        attack=attack,
        defense=defense,
        special_attack=special_attack,
        special_defense=special_defense,
        speed=speed,
        weight_kg=weight_kg,
        moves=[Move(id=move, pp=pp) for move, pp in moves],
    )


def build_champions_team() -> list[Pokemon]:
    return [
        _pokemon(
            "incineroar",
            ("fire", "dark"),
            "intimidate",
            "sitrusberry",
            "adamant",
            (32, 14, 2, 0, 16, 2),
            (202, 163, 112, 90, 126, 82),
            83.0,
            [
                ("fakeout", 12),
                ("flareblitz", 16),
                ("darkestlariat", 12),
                ("partingshot", 20),
            ],
        ),
        _pokemon(
            "rillaboom",
            ("grass", "typeless"),
            "grassysurge",
            "assaultvest",
            "adamant",
            (32, 16, 2, 0, 14, 2),
            (207, 177, 112, 72, 104, 107),
            90.0,
            [("fakeout", 12), ("grassyglide", 20), ("woodhammer", 16), ("uturn", 20)],
        ),
        _pokemon(
            "whimsicott",
            ("grass", "fairy"),
            "prankster",
            "focussash",
            "timid",
            (1, 0, 1, 32, 0, 32),
            (136, 78, 106, 129, 95, 184),
            6.6,
            [("tailwind", 16), ("moonblast", 16), ("energyball", 12), ("protect", 8)],
        ),
        _pokemon(
            "garchomp",
            ("dragon", "ground"),
            "roughskin",
            "lifeorb",
            "jolly",
            (1, 32, 1, 0, 0, 32),
            (184, 182, 116, 90, 105, 169),
            95.0,
            [("earthquake", 12), ("rockslide", 12), ("dragonclaw", 16), ("protect", 8)],
        ),
        _pokemon(
            "dragonite",
            ("dragon", "flying"),
            "multiscale",
            "choiceband",
            "adamant",
            (1, 32, 1, 0, 0, 32),
            (167, 204, 116, 108, 120, 132),
            210.0,
            [
                ("extremespeed", 8),
                ("dragonclaw", 16),
                ("earthquake", 12),
                ("rockslide", 12),
            ],
        ),
        _pokemon(
            "charizard",
            ("fire", "flying"),
            "blaze",
            "charcoal",
            "timid",
            (1, 0, 1, 32, 0, 32),
            (154, 93, 99, 161, 105, 167),
            90.5,
            [("heatwave", 12), ("airslash", 16), ("flamethrower", 16), ("protect", 8)],
        ),
    ]


def build_champions_doubles_state() -> State:
    team = build_champions_team()
    return State(
        side_one=Side(pokemon=team[:4], active_indices=["0", "1"]),
        side_two=Side(pokemon=team[2:], active_indices=["1", "0"]),
        terrain="grassyterrain",
    )


def main() -> None:
    state = build_champions_doubles_state()
    result = monte_carlo_tree_search(state, iterations=200)
    print(f"Total iterations: {result.total_visits}")
    top_s1 = sorted(result.side_one, key=lambda r: r.visits, reverse=True)[:5]
    top_s2 = sorted(result.side_two, key=lambda r: r.visits, reverse=True)[:5]
    print("Top Side 1 actions:")
    for r in top_s1:
        avg = r.total_score / r.visits if r.visits else 0.0
        print(f"  {r.move_choice:<32} visits={r.visits:<4} avg={avg:.3f}")
    print("Top Side 2 actions:")
    for r in top_s2:
        avg = r.total_score / r.visits if r.visits else 0.0
        print(f"  {r.move_choice:<32} visits={r.visits:<4} avg={avg:.3f}")


if __name__ == "__main__":
    main()
