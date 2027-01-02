Reference
=========

.. currentmodule:: poke_engine

The module is compiled with the generation and battle format features of the
Python crate. Enable the doubles API with:

.. code-block:: bash

    maturin develop --no-default-features --features "champions,doubles"

:code:`--features poke-engine/doubles` on its own does not activate the Python
doubles API.

.. data:: DOUBLES_ENABLED
   :type: bool

   Whether the module was compiled with the doubles API.

Search
------

.. autofunction:: monte_carlo_tree_search

   Perform monte-carlo-tree-search on the given state and for the given duration

   A very small duration_ms can return total_visits == 0. If neither side has more
   than one option, the search stops after about 1,000 iterations even if time
   remains.

   :param state: the state to search through
   :type state: State
   :param duration_ms: time in milliseconds to run the search. ignored if iterations > 0
   :type duration_ms: int
   :param iterations: Number of Monte Carlo iterations shared across all threads,
       capped at 10,000,000 per tree or 100 when neither side has more than one
       option.
   :type iterations: int
   :param threads: number of threads. Doubles builds accept values from 1 through the
       lower of 64 and the available parallelism.
   :type threads: int
   :return: the result of the search
   :rtype: MctsResult

.. autofunction:: iterative_deepening_expectiminimax

   Perform an iterative-deepening expectiminimax search on the given state and for
   the given duration

   :param state: the state to search through
   :type state: State
   :param duration_ms: time in milliseconds to run the search
   :type duration_ms: int
   :return: the result of the search
   :rtype: IterativeDeepeningResult

.. autoclass:: MctsResult

   Result of a Monte Carlo Tree Search

   :param side_one: Result for side one
   :type side_one: list[MctsSideResult]
   :param side_two: Result for side two
   :type side_two: list[MctsSideResult]
   :param total_visits: Total number of monte carlo iterations
   :type total_visits: int

.. autoclass:: MctsSideResult

   Result of a Monte Carlo Tree Search for a single side

   :param move_choice: The move that was chosen
   :type move_choice: str
   :param total_score: The total score of the chosen move
   :type total_score: float
   :param visits: The number of times the move was chosen
   :type visits: int

.. autoclass:: IterativeDeepeningResult

   Result of an Iterative Deepening Expectiminimax Search

   :param side_one: The moves for side_one
   :type side_one: list[str]
   :param side_two: The moves for side_two
   :type side_two: list[str]
   :param matrix: A vector representing the payoff matrix of the search.
       Pruned branches are represented by None
   :type matrix: list[float]
   :param depth_searched: The depth that was searched to. 0 means that no full depth
       completed within the budget and the matrix contains the root evaluation.
   :type depth_searched: int

   .. automethod:: get_safest_move

      Get the safest move for side_one
      The safest move is the move that minimizes the loss for the turn

      :return: The safest move
      :rtype: str

Battle state
------------

`State text format <https://github.com/0neCr1t/engine/blob/main/docs/state-format.md>`_
describes the text that :code:`State.to_string` and :code:`State.from_string` use,
and the range of each value.

.. autoclass:: State

   Battle state passed to and returned from poke-engine.

   `weather_turns_remaining`, `terrain_turns_remaining`, and
   `trick_room_turns_remaining` default to `-1` (unknown duration): weather
   keeps `-1` (indefinite), while terrain and Trick Room normalize `-1` to `5`
   when active and `0` when inactive. An active weather, terrain, or Trick Room
   with `0` turns raises `ValueError` when validated. `apply_instructions` and
   `reverse_instructions` validate the resulting state and raise `ValueError` if
   it is invalid.

   :param side_one: The first side of the battle
   :type side_one: Side
   :param side_two: The second side of the battle
   :type side_two: Side
   :param weather: The current weather condition
   :type weather: Weather
   :param weather_turns_remaining: The number of turns remaining for the current weather condition
   :type weather_turns_remaining: int
   :param terrain: The current terrain condition
   :type terrain: Terrain
   :param terrain_turns_remaining: The number of turns remaining for the current terrain condition
   :type terrain_turns_remaining: int
   :param trick_room: Whether Trick Room is active
   :type trick_room: bool
   :param trick_room_turns_remaining: The number of turns remaining for Trick Room
   :type trick_room_turns_remaining: int
   :param team_preview: Whether the battle is in team preview
   :type team_preview: bool

   .. attribute:: end_of_turn_pending

      Read-only boolean. In gen2 and gen3 it marks a battle waiting for a
      replacement before the end of turn. It is carried by the state text and
      by the results of applying and reversing instructions.

.. autoclass:: Side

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
   :param future_sight: Future Sight status (turns, roster index of the user)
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
   :param last_used_move: Last used move (``move:0`` through ``move:3``, ``move:none``, or ``switch:0`` through ``switch:5``). Singles states from gen3 can use ``move:none;attempted`` after a flinched first move attempt.
   :type last_used_move: str
   :param switch_out_move_second_saved_move: A move waiting to be used after another Pokemon completes its pivot move
   :type switch_out_move_second_saved_move: str

.. autoclass:: Pokemon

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
   :param evs: Effort values (0-32 stat points per stat in Champions, defaulting to 11 each; 85 each in other generations)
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
   :param rest_turns: Rest turns remaining. Rest sets it to 3, or to 2 in gen1.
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

.. autoclass:: Move

   Represents a Pokemon move.

   :param id: Move name
   :type id: str
   :param disabled: Whether the move is disabled
   :type disabled: bool
   :param pp: Remaining PP
   :type pp: int

.. autoclass:: SideConditions

   Side conditions affecting a Side.

   :param aurora_veil: Aurora Veil turns remaining
   :type aurora_veil: int
   :param crafty_shield: Crafty Shield active, 0 or 1
   :type crafty_shield: int
   :param healing_wish: Healing Wish pending, 0 or 1
   :type healing_wish: int
   :param light_screen: Light Screen turns remaining
   :type light_screen: int
   :param lucky_chant: Lucky Chant turns remaining
   :type lucky_chant: int
   :param lunar_dance: Lunar Dance pending, 0 or 1
   :type lunar_dance: int
   :param mat_block: Mat Block active, 0 or 1
   :type mat_block: int
   :param mist: Mist turns remaining
   :type mist: int
   :param protect: Consecutive uses of Protect
   :type protect: int
   :param quick_guard: Quick Guard active, 0 or 1
   :type quick_guard: int
   :param reflect: Reflect turns remaining
   :type reflect: int
   :param safeguard: Safeguard turns remaining
   :type safeguard: int
   :param spikes: Number of Spikes layers
   :type spikes: int
   :param stealth_rock: Stealth Rock present, 0 or 1
   :type stealth_rock: int
   :param sticky_web: Sticky Web present, 0 or 1
   :type sticky_web: int
   :param tailwind: Tailwind turns remaining
   :type tailwind: int
   :param toxic_count: Toxic counter
   :type toxic_count: int
   :param toxic_spikes: Number of Toxic Spikes layers
   :type toxic_spikes: int
   :param wide_guard: Wide Guard active, 0 or 1
   :type wide_guard: int

.. autoclass:: VolatileStatusDurations

   Durations for volatile statuses on a Side.

   :param confusion: Turns spent confused. The engine never increments it.
   :type confusion: int
   :param encore: Moves used during Encore. Increments from 0.
   :type encore: int
   :param lockedmove: Turns spent using a locked move such as Outrage. Increments from 0.
   :type lockedmove: int
   :param slowstart: Slow Start turns remaining
   :type slowstart: int
   :param taunt: Moves used during Taunt. Increments from 0.
   :type taunt: int
   :param yawn: Turns since Yawn. Increments from 0.
   :type yawn: int
   :param timed: Seven values: Disable, Throat Chop, Heal Block, Magnet Rise, Embargo and
       partial trap turns, then the doubles trap source. Disable packs the move slot (0-3)
       in the high nibble and the turns (1-8) in the low one. The other turns are 0-8 and
       the source is 0-12.
   :type timed: List[int]
   :param partial_trap_lock: In gen1, the partial trapping move that this side must repeat
       while the active Pokémon of the other side is `partiallytrapped`: move slot (0-3), uses
       so far (1-4) and damage of each use. `None` when there is no such lock. Other
       generations reject a value.
   :type partial_trap_lock: Optional[Tuple[int, int, int]]

.. autoclass:: PokemonIndex

.. autoclass:: Weather

.. autoclass:: Terrain

Low-level functions
-------------------

.. autofunction:: mcts

   Perform Monte Carlo Tree Search on the given state.
   :func:`monte_carlo_tree_search` wraps this function.

   :param py_state: The game state to analyze
   :param duration_ms: Duration in milliseconds to run MCTS. ignored if iterations > 0
   :param iterations: Number of Monte Carlo iterations shared across all threads,
       capped at 10,000,000 per tree or 100 when neither side has more than one
       option.
   :param threads: Number of threads
   :return: MCTS results for both sides, with the attributes `s1`, `s2` and
       `iteration_count`

.. autofunction:: id

   Perform Iterative Deepening Expectiminimax on the given state.
   :func:`iterative_deepening_expectiminimax` wraps this function.

   :param py_state: The game state to analyze
   :param duration_ms: Duration in milliseconds to run search
   :return: Expectiminimax results for both sides, with the attributes `s1`, `s2`,
       `matrix` and `depth_searched`

.. autofunction:: get_options

   Return the legal root actions as action text for both sides.

   :param py_state: The current game state
   :return: Tuple of legal action lists for side one and side two

.. autofunction:: battle_is_over

   Check whether the battle has ended.

   :param py_state: The current game state
   :return: 0.0 if in progress, 1.0 if side one won, -1.0 if side two won

.. autofunction:: generate_instructions

   Generate instructions for a turn given moves for both sides.

   :param py_state: The current game state
   :param side_one_move: Move or doubles action text for side one
   :param side_two_move: Move or doubles action text for side two
   :return: List of state instructions, each with its `percentage` and
       `instruction_list`

.. autofunction:: calculate_damage

   Calculate damage rolls for a move.

   :param py_state: The current game state
   :param side_one_move: The move used for side_one
   :param side_two_move: The move used for side_two
   :param side_one_moves_first: if side_one moves first
   :return: Tuple of damage roll lists for side one and side two
