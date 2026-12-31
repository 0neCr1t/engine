use crate::decision::{
    generate_instructions_from_side_actions, get_all_side_options, is_none_action, SideAction,
};
use crate::engine::evaluate::evaluate;
use crate::instruction::StateInstructions;
use crate::state::State;
use rand::prelude::*;
use rand::rng;
use std::collections::HashMap;
use std::ops::Range;
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(feature = "doubles"))]
pub type ChoiceIndex = u8;

#[cfg(feature = "doubles")]
pub type ChoiceIndex = u16;

pub(crate) const MCTS_MAX_ITERATIONS_PER_TREE: u32 = 10_000_000;
const SINGLE_OPTION_MAX_ITERATIONS: u32 = 1000;
const DAMAGE_BRANCH_DEPTH: usize = 2;
const ROOT_INDEX: usize = 0;
pub(crate) const NO_WEIGHT_ERROR: &str =
    "the engine generated no outcome with a positive probability for a pair of actions";

type ChildMap = HashMap<(usize, ChoiceIndex, ChoiceIndex), Range<usize>>;

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-0.0125 * x).exp())
}

struct Node {
    times_visited: u32,
    instructions: StateInstructions,
    s1_options: Option<Vec<MoveNode>>,
    s2_options: Option<Vec<MoveNode>>,
}

impl Node {
    fn new(instructions: StateInstructions) -> Node {
        Node {
            times_visited: 0,
            instructions,
            s1_options: None,
            s2_options: None,
        }
    }
    fn populate(&mut self, s1_options: Vec<SideAction>, s2_options: Vec<SideAction>) {
        let s1_options_vec: Vec<MoveNode> = s1_options
            .iter()
            .map(|x| MoveNode {
                move_choice: x.clone(),
                total_score: 0.0,
                visits: 0,
            })
            .collect();
        let s2_options_vec: Vec<MoveNode> = s2_options
            .iter()
            .map(|x| MoveNode {
                move_choice: x.clone(),
                total_score: 0.0,
                visits: 0,
            })
            .collect();

        self.s1_options = Some(s1_options_vec);
        self.s2_options = Some(s2_options_vec);
    }

    fn maximize_ucb_for_side(&self, side_map: &[MoveNode]) -> ChoiceIndex {
        let mut choice = 0;
        let mut best_ucb1 = f32::MIN;
        for (index, node) in side_map.iter().enumerate() {
            let this_ucb1 = node.ucb1(self.times_visited);
            if this_ucb1 > best_ucb1 {
                best_ucb1 = this_ucb1;
                choice = index;
            }
        }
        choice as ChoiceIndex
    }
}

fn sample_node(nodes: &[Node], rng: &mut impl Rng) -> usize {
    let total_weight: f32 = nodes
        .iter()
        .map(|n| n.instructions.percentage.max(0.0))
        .sum();
    assert!(total_weight > 0.0, "{}", NO_WEIGHT_ERROR);

    let mut threshold = rng.random_range(0.0..total_weight);

    for (index, node) in nodes.iter().enumerate() {
        threshold -= node.instructions.percentage.max(0.0);
        if threshold <= 0.0 {
            return index;
        }
    }

    nodes.len() - 1
}

fn rollout(state: &State, root_eval: f32) -> f32 {
    let battle_is_over = state.battle_is_over();
    if battle_is_over == 0.0 {
        let eval = evaluate(state);
        sigmoid(eval - root_eval)
    } else if battle_is_over == -1.0 {
        0.0
    } else {
        battle_is_over
    }
}

struct PathStep {
    parent: usize,
    child: usize,
    s1_choice: ChoiceIndex,
    s2_choice: ChoiceIndex,
}

struct Tree {
    nodes: Vec<Node>,
    children: ChildMap,
    path: Vec<PathStep>,
}

impl Tree {
    fn new(s1_options: Vec<SideAction>, s2_options: Vec<SideAction>) -> Tree {
        let mut root_node = Node::new(StateInstructions::default());
        root_node.populate(s1_options, s2_options);
        Tree {
            nodes: vec![root_node],
            children: HashMap::new(),
            path: Vec::new(),
        }
    }

    fn selection(
        &mut self,
        state: &mut State,
        rng: &mut impl Rng,
    ) -> (usize, ChoiceIndex, ChoiceIndex) {
        self.path.clear();
        let mut current = ROOT_INDEX;
        loop {
            let node = &mut self.nodes[current];
            if node.s1_options.is_none() {
                let (s1_options, s2_options) = get_all_side_options(state);
                node.populate(s1_options, s2_options);
            }

            let s1_choice = node.maximize_ucb_for_side(node.s1_options.as_ref().unwrap());
            let s2_choice = node.maximize_ucb_for_side(node.s2_options.as_ref().unwrap());
            match self.children.get(&(current, s1_choice, s2_choice)).cloned() {
                Some(branch) => {
                    current = self.descend(current, s1_choice, s2_choice, branch, state, rng);
                }
                None => return (current, s1_choice, s2_choice),
            }
        }
    }

    fn descend(
        &mut self,
        parent: usize,
        s1_choice: ChoiceIndex,
        s2_choice: ChoiceIndex,
        branch: Range<usize>,
        state: &mut State,
        rng: &mut impl Rng,
    ) -> usize {
        let child = branch.start + sample_node(&self.nodes[branch], rng);
        state.apply_instructions(&self.nodes[child].instructions.instruction_list);
        self.path.push(PathStep {
            parent,
            child,
            s1_choice,
            s2_choice,
        });
        child
    }

    fn expand(
        &mut self,
        parent: usize,
        s1_choice: ChoiceIndex,
        s2_choice: ChoiceIndex,
        state: &mut State,
        rng: &mut impl Rng,
    ) {
        let node = &self.nodes[parent];
        let s1_move = &node.s1_options.as_ref().unwrap()[s1_choice as usize].move_choice;
        let s2_move = &node.s2_options.as_ref().unwrap()[s2_choice as usize].move_choice;
        if (state.battle_is_over() != 0.0 && parent != ROOT_INDEX)
            || (is_none_action(s1_move) && is_none_action(s2_move))
        {
            return;
        }
        let should_branch_on_damage = self.path.len() < DAMAGE_BRANCH_DEPTH;
        let new_instructions = generate_instructions_from_side_actions(
            state,
            s1_move,
            s2_move,
            should_branch_on_damage,
        );

        let branch_start = self.nodes.len();
        self.nodes
            .extend(new_instructions.into_iter().map(Node::new));
        let branch = branch_start..self.nodes.len();
        self.children
            .insert((parent, s1_choice, s2_choice), branch.clone());
        self.descend(parent, s1_choice, s2_choice, branch, state, rng);
    }

    fn backpropagate(&mut self, score: f32, state: &mut State) {
        let leaf = self.path.last().map_or(ROOT_INDEX, |step| step.child);
        self.nodes[leaf].times_visited += 1;

        for step in self.path.iter().rev() {
            state.reverse_instructions(&self.nodes[step.child].instructions.instruction_list);

            let parent = &mut self.nodes[step.parent];
            parent.times_visited += 1;

            parent.s1_options.as_mut().unwrap()[step.s1_choice as usize].add_result(score);
            parent.s2_options.as_mut().unwrap()[step.s2_choice as usize].add_result(1.0 - score);
        }
    }

    fn iterate(&mut self, state: &mut State, root_eval: f32, rng: &mut impl Rng) {
        let (leaf, s1_choice, s2_choice) = self.selection(state, rng);
        self.expand(leaf, s1_choice, s2_choice, state, rng);
        let score = rollout(state, root_eval);
        self.backpropagate(score, state);
    }
}

struct MoveNode {
    move_choice: SideAction,
    total_score: f64,
    visits: u32,
}

impl MoveNode {
    fn add_result(&mut self, score: f32) {
        self.total_score += f64::from(score);
        self.visits += 1;
    }

    fn ucb1(&self, parent_visits: u32) -> f32 {
        if self.visits == 0 {
            return f32::INFINITY;
        }
        let score = (self.total_score / f64::from(self.visits)) as f32
            + (2.0 * (parent_visits as f32).ln() / self.visits as f32).sqrt();
        score
    }

    fn to_result(&self) -> MctsSideResult {
        MctsSideResult {
            move_choice: self.move_choice.clone(),
            total_score: self.total_score as f32,
            visits: self.visits,
        }
    }
}

#[derive(Clone)]
pub struct MctsSideResult {
    pub move_choice: SideAction,
    pub total_score: f32,
    pub visits: u32,
}

impl MctsSideResult {
    pub fn average_score(&self) -> f32 {
        if self.visits == 0 {
            return 0.0;
        }
        let score = self.total_score / self.visits as f32;
        score
    }
}

pub struct MctsResult {
    pub s1: Vec<MctsSideResult>,
    pub s2: Vec<MctsSideResult>,
    pub iteration_count: u32,
}

pub(crate) fn timed_iteration_limit(side_one_options: usize, side_two_options: usize) -> u32 {
    if side_one_options <= 1 && side_two_options <= 1 {
        SINGLE_OPTION_MAX_ITERATIONS
    } else {
        MCTS_MAX_ITERATIONS_PER_TREE
    }
}

pub(crate) fn search_rng(seed: Option<u64>) -> StdRng {
    match seed {
        Some(seed) => StdRng::seed_from_u64(seed),
        None => StdRng::from_rng(&mut rng()),
    }
}

enum SearchLimit {
    Time(Duration, u32),
    Iterations(u32),
}

fn run_mcts_loop(
    tree: &mut Tree,
    state: &mut State,
    root_eval: f32,
    limit: SearchLimit,
    start_time: Instant,
    seed: Option<u64>,
) {
    let mut rng = search_rng(seed);
    match limit {
        SearchLimit::Time(max_time, max_iterations) => {
            while start_time.elapsed() < max_time
                && tree.nodes[ROOT_INDEX].times_visited < max_iterations
            {
                tree.iterate(state, root_eval, &mut rng);
            }
        }
        SearchLimit::Iterations(n) => {
            for _ in 0..n.min(MCTS_MAX_ITERATIONS_PER_TREE) {
                tree.iterate(state, root_eval, &mut rng);
            }
        }
    }
}

pub fn perform_mcts(
    state: &mut State,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    max_time: Duration,
    max_iterations: u32,
) -> MctsResult {
    perform_mcts_with_seed(
        state,
        side_one_options,
        side_two_options,
        max_time,
        max_iterations,
        None,
    )
}

pub fn perform_mcts_with_seed(
    state: &mut State,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    max_time: Duration,
    max_iterations: u32,
    seed: Option<u64>,
) -> MctsResult {
    let start_time = Instant::now();
    let search_limit = if max_iterations > 0 {
        SearchLimit::Iterations(max_iterations)
    } else {
        SearchLimit::Time(
            max_time,
            timed_iteration_limit(side_one_options.len(), side_two_options.len()),
        )
    };
    let mut tree = Tree::new(side_one_options, side_two_options);

    let root_eval = evaluate(state);
    run_mcts_loop(&mut tree, state, root_eval, search_limit, start_time, seed);

    let root_node = &tree.nodes[ROOT_INDEX];
    let result = MctsResult {
        s1: root_node
            .s1_options
            .as_ref()
            .unwrap()
            .iter()
            .map(MoveNode::to_result)
            .collect(),
        s2: root_node
            .s2_options
            .as_ref()
            .unwrap()
            .iter()
            .map(MoveNode::to_result)
            .collect(),
        iteration_count: root_node.times_visited,
    };

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "no outcome with a positive probability")]
    fn sampling_without_branches_reports_the_missing_weight() {
        sample_node(&[], &mut rng());
    }

    #[test]
    #[should_panic(expected = "no outcome with a positive probability")]
    fn sampling_branches_without_weight_reports_the_missing_weight() {
        let mut instructions = StateInstructions::default();
        instructions.percentage = 0.0;

        sample_node(&[Node::new(instructions)], &mut rng());
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn ten_million_results_keep_their_average() {
        let mut node = MoveNode {
            move_choice: get_all_side_options(&State::default()).0.swap_remove(0),
            total_score: 0.0,
            visits: 0,
        };

        for _ in 0..10_000_000 {
            node.add_result(0.62);
        }

        let average = node.to_result().average_score();
        assert!((average - 0.62).abs() < 0.0001, "{}", average);
    }

    #[test]
    fn short_search_revisits_expanded_branches_and_restores_state() {
        let mut state = State::default();
        let before = state.serialize();
        let (mut one, mut two) = get_all_side_options(&state);
        one.truncate(2);
        two.truncate(2);
        let iterations = 24;

        let result = perform_mcts(&mut state, one, two, Duration::ZERO, iterations);

        assert_eq!(result.iteration_count, iterations);
        for side in [&result.s1, &result.s2] {
            assert_eq!(side.iter().map(|r| r.visits).sum::<u32>(), iterations);
        }
        assert_eq!(state.serialize(), before);
    }
}
