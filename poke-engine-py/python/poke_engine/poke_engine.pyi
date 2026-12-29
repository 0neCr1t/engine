"""Bindings compiled with the Python crate's generation and battle format features.

Enable the doubles API with
`maturin develop --no-default-features --features "champions,doubles"`.
`--features poke-engine/doubles` on its own does not activate the Python doubles API.
"""

from typing import List, Optional, Set, Tuple

from poke_engine import PokemonIndex, Terrain, Weather

DOUBLES_ENABLED: bool

class VolatileStatusDurations:
    """
    Durations for volatile statuses on a SideSlot.

    :param confusion: Confusion turns remaining
    :type confusion: int
    :param encore: Encore turns remaining
    :type encore: int
    :param lockedmove: Locked move turns remaining
    :type lockedmove: int
    :param slowstart: Slow Start turns remaining
    :type slowstart: int
    :param taunt: Taunt turns remaining
    :type taunt: int
    :param yawn: Yawn turns remaining
    :type yawn: int
    :param timed: Seven values: Disable, Throat Chop, Heal Block, Magnet Rise, Embargo and
        partial trap turns, then the doubles trap source. Disable packs the move slot (0-3)
        in the high nibble and the turns (1-8) in the low one. The other turns are 0-8 and
        the source is 0-12.
    :type timed: List[int]
    """

    confusion: int
    encore: int
    lockedmove: int
    slowstart: int
    taunt: int
    yawn: int
    timed: List[int]

    def __init__(
        self,
        confusion: int = 0,
        encore: int = 0,
        lockedmove: int = 0,
        slowstart: int = 0,
        taunt: int = 0,
        yawn: int = 0,
        timed: Optional[List[int]] = None,
    ) -> None: ...

class SideConditions:
    """
    Side conditions affecting a Side.

    :param aurora_veil: Aurora Veil turns remaining
    :type aurora_veil: int
    :param crafty_shield: Crafty Shield turns remaining
    :type crafty_shield: int
    :param healing_wish: Healing Wish turns remaining
    :type healing_wish: int
    :param light_screen: Light Screen turns remaining
    :type light_screen: int
    :param lucky_chant: Lucky Chant turns remaining
    :type lucky_chant: int
    :param lunar_dance: Lunar Dance turns remaining
    :type lunar_dance: int
    :param mat_block: Mat Block turns remaining
    :type mat_block: int
    :param mist: Mist turns remaining
    :type mist: int
    :param protect: Protect turns remaining
    :type protect: int
    :param quick_guard: Quick Guard turns remaining
    :type quick_guard: int
    :param reflect: Reflect turns remaining
    :type reflect: int
    :param safeguard: Safeguard turns remaining
    :type safeguard: int
    :param spikes: Number of Spikes layers
    :type spikes: int
    :param stealth_rock: Stealth Rock present
    :type stealth_rock: int
    :param sticky_web: Sticky Web present
    :type sticky_web: int
    :param tailwind: Tailwind turns remaining
    :type tailwind: int
    :param toxic_count: Toxic counter
    :type toxic_count: int
    :param toxic_spikes: Number of Toxic Spikes layers
    :type toxic_spikes: int
    :param wide_guard: Wide Guard turns remaining
    :type wide_guard: int
    """

    aurora_veil: int
    crafty_shield: int
    healing_wish: int
    light_screen: int
    lucky_chant: int
    lunar_dance: int
    mat_block: int
    mist: int
    protect: int
    quick_guard: int
    reflect: int
    safeguard: int
    spikes: int
    stealth_rock: int
    sticky_web: int
    tailwind: int
    toxic_count: int
    toxic_spikes: int
    wide_guard: int

    def __init__(
        self,
        spikes: int = 0,
        toxic_spikes: int = 0,
        stealth_rock: int = 0,
        sticky_web: int = 0,
        tailwind: int = 0,
        lucky_chant: int = 0,
        lunar_dance: int = 0,
        reflect: int = 0,
        light_screen: int = 0,
        aurora_veil: int = 0,
        crafty_shield: int = 0,
        safeguard: int = 0,
        mist: int = 0,
        protect: int = 0,
        healing_wish: int = 0,
        mat_block: int = 0,
        quick_guard: int = 0,
        toxic_count: int = 0,
        wide_guard: int = 0,
    ) -> None: ...

class Move:
    """
    Represents a Pokemon move.

    :param id: Move name
    :type id: str
    :param disabled: Whether the move is disabled
    :type disabled: bool
    :param pp: Remaining PP
    :type pp: int
    """

    id: str
    disabled: bool
    pp: int

    def __init__(
        self,
        id: str = "none",
        pp: int = 16,
        disabled: bool = False,
    ) -> None: ...

class Pokemon:
    """
    Represents a Pokemon with all its battle properties.

    :param id: Pokemon name
    :type id: str
    :param level: Pokemon level
    :type level: int
    :param types: Current types
    :type types: tuple[str, str]
    :param base_types: Base types. Different from types if the Pokemon had its types changed by a move or ability.
    :type base_types: tuple[str, str]
    :param hp: Current HP
    :type hp: int
    :param maxhp: Maximum HP
    :type maxhp: int
    :param ability: Current ability
    :type ability: str
    :param base_ability: Base ability. Different from ability if the Pokemon had its ability changed by a move or ability.
    :type base_ability: str
    :param item: Held item
    :type item: str
    :param nature: Nature
    :type nature: str
    :param evs: Effort values
    :type evs: tuple[int, int, int, int, int, int]
    :param attack: Attack stat
    :type attack: int
    :param defense: Defense stat
    :type defense: int
    :param special_attack: Special Attack stat
    :type special_attack: int
    :param special_defense: Special Defense stat
    :type special_defense: int
    :param speed: Speed stat
    :type speed: int
    :param status: Status condition
    :type status: str
    :param rest_turns: Rest turns remaining. Decrements from 2.
    :type rest_turns: int
    :param sleep_turns: Turns spent asleep. Increments from 0.
    :type sleep_turns: int
    :param weight_kg: Weight in kilograms
    :type weight_kg: float
    :param mega_evolved: if the Pokemon is mega-evolved
    :type mega_evolved: bool
    :param terastallized: if the Pokemon is terastallized
    :type terastallized: bool
    :param tera_type: Tera type
    :type tera_type: str
    :param moves: List of moves
    :type moves: list[Move]
    :param attack_boost: Attack boost (doubles builds; applied to the active slot)
    :type attack_boost: int
    :param defense_boost: Defense boost (doubles builds; applied to the active slot)
    :type defense_boost: int
    :param special_attack_boost: Special Attack boost (doubles builds; applied to the active slot)
    :type special_attack_boost: int
    :param special_defense_boost: Special Defense boost (doubles builds; applied to the active slot)
    :type special_defense_boost: int
    :param speed_boost: Speed boost (doubles builds; applied to the active slot)
    :type speed_boost: int
    :param transform_original: The 29 comma-separated Pokemon fields restored when a transformed Pokemon leaves the field. None when it is not transformed.
    :type transform_original: str or None
    """

    id: str
    level: int
    types: Tuple[str, str]
    base_types: Tuple[str, str]
    hp: int
    maxhp: int
    ability: str
    base_ability: str
    item: str
    nature: str
    evs: Tuple[int, int, int, int, int, int]
    attack: int
    defense: int
    special_attack: int
    special_defense: int
    speed: int
    status: str
    rest_turns: int
    sleep_turns: int
    weight_kg: float
    mega_evolved: bool
    terastallized: bool
    tera_type: str
    moves: List[Move]
    attack_boost: int
    defense_boost: int
    special_attack_boost: int
    special_defense_boost: int
    speed_boost: int
    transform_original: Optional[str]

    def __init__(
        self,
        id: str = "pikachu",
        level: int = 50,
        types: Tuple[str, str] = ("normal", "typeless"),
        base_types: Tuple[str, str] = ("normal", "typeless"),
        hp: int = 100,
        maxhp: int = 100,
        ability: str = "none",
        base_ability: str = "",
        item: str = "none",
        nature: str = "serious",
        evs: Tuple[int, int, int, int, int, int] = (85, 85, 85, 85, 85, 85),
        attack: int = 100,
        defense: int = 100,
        special_attack: int = 100,
        special_defense: int = 100,
        speed: int = 100,
        status: str = "none",
        rest_turns: int = 0,
        sleep_turns: int = 0,
        weight_kg: float = 0.0,
        moves: Optional[List[Move]] = None,
        mega_evolved: bool = False,
        terastallized: bool = False,
        tera_type: str = "typeless",
        attack_boost: int = 0,
        defense_boost: int = 0,
        special_attack_boost: int = 0,
        special_defense_boost: int = 0,
        speed_boost: int = 0,
        transform_original: Optional[str] = None,
    ) -> None: ...
    @staticmethod
    def create_fainted() -> Pokemon: ...

class Side:
    """
    Represents a Side

    In doubles builds, Pokemon and Side boosts are added together for slot 0.

    :param pokemon: Roster of up to 6 Pokemon
    :type pokemon: list[Pokemon]
    :param side_conditions: Side conditions
    :type side_conditions: SideConditions
    :param active_index: Index of the active Pokemon (slot 0)
    :type active_index: str
    :param active_indices: Active slot indices in doubles builds (1 or 2 indices "0".."5")
    :type active_indices: Optional[list[str]]
    :param baton_passing: Whether Baton Pass is active
    :type baton_passing: bool
    :param shed_tailing: Whether Shed Tail is active
    :type shed_tailing: bool
    :param volatile_status_durations: Durations for volatile statuses
    :type volatile_status_durations: VolatileStatusDurations
    :param wish: Wish status (turns, HP)
    :type wish: tuple[int, int]
    :param future_sight: Future Sight status (turns, target)
    :type future_sight: tuple[int, str]
    :param force_switch: Whether forced to switch
    :type force_switch: bool
    :param force_trapped: Whether trapped
    :type force_trapped: bool
    :param slow_uturn_move: Whether slow U-turn is active
    :type slow_uturn_move: bool
    :param volatile_statuses: Set of volatile status names
    :type volatile_statuses: set[str]
    :param substitute_health: Substitute HP
    :type substitute_health: int
    :param attack_boost: Attack boost
    :type attack_boost: int
    :param defense_boost: Defense boost
    :type defense_boost: int
    :param special_attack_boost: Special Attack boost
    :type special_attack_boost: int
    :param special_defense_boost: Special Defense boost
    :type special_defense_boost: int
    :param speed_boost: Speed boost
    :type speed_boost: int
    :param accuracy_boost: Accuracy boost
    :type accuracy_boost: int
    :param evasion_boost: Evasion boost
    :type evasion_boost: int
    :param last_used_move: Last used move
    :type last_used_move: str
    :param switch_out_move_second_saved_move: A move waiting to be used after another Pokemon completes its pivot move
    :type switch_out_move_second_saved_move: str
    """

    pokemon: List[Pokemon]
    side_conditions: SideConditions
    active_index: PokemonIndex
    active_indices: Optional[List[str]]
    baton_passing: bool
    shed_tailing: bool
    volatile_status_durations: VolatileStatusDurations
    wish: Tuple[int, int]
    future_sight: Tuple[int, str]
    force_switch: bool
    force_trapped: bool
    slow_uturn_move: bool
    volatile_statuses: Set[str]
    substitute_health: int
    attack_boost: int
    defense_boost: int
    special_attack_boost: int
    special_defense_boost: int
    speed_boost: int
    accuracy_boost: int
    evasion_boost: int
    last_used_move: str
    switch_out_move_second_saved_move: str

    def __init__(
        self,
        pokemon: Optional[List[Pokemon]] = None,
        side_conditions: Optional[SideConditions] = None,
        active_index: PokemonIndex = PokemonIndex.P0,
        baton_passing: bool = False,
        shed_tailing: bool = False,
        volatile_status_durations: Optional[VolatileStatusDurations] = None,
        wish: Tuple[int, int] = (0, 0),
        future_sight: Tuple[int, str] = (0, "0"),
        force_switch: bool = False,
        force_trapped: bool = False,
        slow_uturn_move: bool = False,
        volatile_statuses: Optional[Set[str]] = None,
        substitute_health: int = 0,
        attack_boost: int = 0,
        defense_boost: int = 0,
        special_attack_boost: int = 0,
        special_defense_boost: int = 0,
        speed_boost: int = 0,
        accuracy_boost: int = 0,
        evasion_boost: int = 0,
        last_used_move: str = "move:none",
        switch_out_move_second_saved_move: str = "none",
        active_indices: Optional[List[str]] = None,
    ) -> None: ...

class StateInstructions:
    """State instructions with percentage and instruction list."""

    percentage: float
    instruction_list: List["Instruction"]

    def __repr__(self) -> str: ...

class Instruction:
    """Represents a single instruction."""

    def __repr__(self) -> str: ...

class State:
    """
    Represents a Pokemon battle state

    :param side_one: The first side of the battle
    :type side_one: Side
    :param side_two: The second side of the battle
    :type side_two: Side
    :param weather: The current weather condition
    :type weather: Weather
    :param weather_turns_remaining: The number of turns remaining for the current weather condition
        (in doubles builds, defaults to -1 for indefinite duration)
    :type weather_turns_remaining: int
    :param terrain: The current terrain condition
    :type terrain: str
    :param terrain_turns_remaining: The number of turns remaining for the current terrain condition
        (in doubles builds, defaults to -1; -1 resolves to 5 when terrain is not "none" and 0 when "none")
    :type terrain_turns_remaining: int
    :param trick_room: Whether Trick Room is active
    :type trick_room: bool
    :param trick_room_turns_remaining: The number of turns remaining for Trick Room
        (in doubles builds, defaults to -1; -1 resolves to 5 when trick_room is True and 0 when False)
    :type trick_room_turns_remaining: int
    :param team_preview: Whether the battle is in team preview
    :type team_preview: bool
    """

    side_one: Side
    side_two: Side
    weather: str
    weather_turns_remaining: int
    terrain: str
    terrain_turns_remaining: int
    trick_room: bool
    trick_room_turns_remaining: int
    team_preview: bool

    def __init__(
        self,
        side_one: Optional[Side] = None,
        side_two: Optional[Side] = None,
        weather: Weather = Weather.NONE,
        weather_turns_remaining: int = 0,
        terrain: Terrain = Terrain.NONE,
        terrain_turns_remaining: int = 0,
        trick_room: bool = False,
        trick_room_turns_remaining: int = 0,
        team_preview: bool = False,
    ) -> None: ...
    def apply_instructions(self, instructions: StateInstructions) -> State: ...
    def reverse_instructions(self, instructions: StateInstructions) -> State: ...
    @classmethod
    def from_string(cls, state_str: str) -> State: ...
    def to_string(self) -> str: ...

class PyMctsSideResult:
    """Result for one side from MCTS."""

    move_choice: str
    total_score: float
    visits: int

class PyMctsResult:
    """Result from MCTS algorithm."""

    s1: List[PyMctsSideResult]
    s2: List[PyMctsSideResult]
    iteration_count: int

class PyIterativeDeepeningResult:
    """Result from iterative deepening expectiminimax."""

    s1: List[str]
    s2: List[str]
    matrix: List[float]
    depth_searched: int

def mcts(
    py_state: State, duration_ms: int, iterations: int, threads: int
) -> PyMctsResult:
    """
    Perform Monte Carlo Tree Search on the given state.

    :param py_state: The game state to analyze
    :param duration_ms: Duration in milliseconds to run MCTS. ignored if iterations > 0.
        If side one has at most one option, the search stops after about 1,000
        iterations even if time remains.
    :param iterations: Number of monte-carlo iterations to run, in batches of 1,000 per
        thread. If side one has at most one option, only one batch per thread runs.
    :param threads: Number of threads. Doubles builds accept values from 1 through the lower of 64 and the available parallelism.
    :return: MCTS results for both sides. A very small duration_ms can return an
        iteration_count of 0 (total_visits in MctsResult) with no visits on any option.
    """
    ...

def id(py_state: State, duration_ms: int) -> PyIterativeDeepeningResult:
    """
    Perform Iterative Deepening Expectiminimax on the given state.

    :param py_state: The game state to analyze
    :param duration_ms: Duration in milliseconds to run search
    :return: Expectiminimax results for both sides. A depth of 0 means no full
        depth completed within the budget and the matrix contains the root evaluation.
    """
    ...

def get_options(py_state: State) -> Tuple[List[str], List[str]]:
    """
    Return the legal root actions as action text for both sides.

    :param py_state: The current game state
    :return: Tuple of legal action lists for side one and side two
    """
    ...

def battle_is_over(py_state: State) -> float:
    """
    Check whether the battle has ended.

    :param py_state: The current game state
    :return: 0.0 if in progress, 1.0 if side one won, -1.0 if side two won
    """
    ...

def generate_instructions(
    py_state: State,
    side_one_move: str,
    side_two_move: str,
) -> List[StateInstructions]:
    """
    Generate instructions for a turn given moves for both sides.

    :param py_state: The current game state
    :param side_one_move: Move or doubles action text for side one
    :param side_two_move: Move or doubles action text for side two
    :return: List of state instructions
    """
    ...

def calculate_damage(
    py_state: State,
    side_one_move: str,
    side_two_move: str,
    side_one_moves_first: bool,
) -> Tuple[List[int], List[int]]:
    """
    Calculate damage rolls for a move.

    :param py_state: The current game state
    :param side_one_move: The move used for side_one
    :param side_two_move: The move used for side_two
    :param side_one_moves_first: if side_one moves first
    :return: Tuple of damage roll lists for side one and side two
    """
    ...
