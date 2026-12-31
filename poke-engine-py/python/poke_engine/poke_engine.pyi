from typing import List, Optional, Set, Tuple

from poke_engine import PokemonIndex, Terrain, Weather

DOUBLES_ENABLED: bool

class VolatileStatusDurations:
    confusion: int
    encore: int
    lockedmove: int
    slowstart: int
    taunt: int
    yawn: int
    timed: List[int]
    partial_trap_lock: Optional[Tuple[int, int, int]]

    def __init__(
        self,
        confusion: int = 0,
        encore: int = 0,
        lockedmove: int = 0,
        slowstart: int = 0,
        taunt: int = 0,
        yawn: int = 0,
        timed: Optional[List[int]] = None,
        partial_trap_lock: Optional[Tuple[int, int, int]] = None,
    ) -> None: ...

class SideConditions:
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
        evs: Tuple[int, int, int, int, int, int] = ...,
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
    percentage: float
    instruction_list: List["Instruction"]

    def __repr__(self) -> str: ...

class Instruction:
    def __repr__(self) -> str: ...

class State:
    side_one: Side
    side_two: Side
    weather: str
    weather_turns_remaining: int
    terrain: str
    terrain_turns_remaining: int
    trick_room: bool
    trick_room_turns_remaining: int
    team_preview: bool
    @property
    def end_of_turn_pending(self) -> bool: ...
    def __init__(
        self,
        side_one: Optional[Side] = None,
        side_two: Optional[Side] = None,
        weather: Weather = Weather.NONE,
        weather_turns_remaining: int = -1,
        terrain: Terrain = Terrain.NONE,
        terrain_turns_remaining: int = -1,
        trick_room: bool = False,
        trick_room_turns_remaining: int = -1,
        team_preview: bool = False,
    ) -> None: ...
    def apply_instructions(self, instructions: StateInstructions) -> State: ...
    def reverse_instructions(self, instructions: StateInstructions) -> State: ...
    @classmethod
    def from_string(cls, state_str: str) -> State: ...
    def to_string(self) -> str: ...

class PyMctsSideResult:
    move_choice: str
    total_score: float
    visits: int

class PyMctsResult:
    s1: List[PyMctsSideResult]
    s2: List[PyMctsSideResult]
    iteration_count: int

class PyIterativeDeepeningResult:
    s1: List[str]
    s2: List[str]
    matrix: List[float]
    depth_searched: int

def mcts(
    py_state: State, duration_ms: int, iterations: int, threads: int
) -> PyMctsResult: ...
def id(py_state: State, duration_ms: int) -> PyIterativeDeepeningResult: ...
def get_options(py_state: State) -> Tuple[List[str], List[str]]: ...
def battle_is_over(py_state: State) -> float: ...
def generate_instructions(
    py_state: State,
    side_one_move: str,
    side_two_move: str,
) -> List[StateInstructions]: ...
def calculate_damage(
    py_state: State,
    side_one_move: str,
    side_two_move: str,
    side_one_moves_first: bool,
) -> Tuple[List[int], List[int]]: ...
