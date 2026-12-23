//! Maximum weight matching in a general graph (Edmonds' blossom algorithm, O(n^3)).
//!
//! It finds the set of pairs with the largest total weight, where nobody is in two pairs. Every
//! vertex has a "dual" value and a pair can only be used when its slack (sum of the two duals
//! minus twice the weight) is zero. The algorithm lowers the duals little by little and grows
//! trees of usable pairs until it can improve the matching. Odd cycles found on the way are
//! shrunk into a single node called blossom.
//!
//! Vertices are numbered from 1 inside the algorithm, 0 means "none". Blossoms use the numbers
//! after the vertices.

use std::cmp::Ordering;
use std::collections::VecDeque;

use super::weight::Weight;

/// Pairs that can be made and what each one is worth.
pub struct Graph {
    size: usize,
    /// Number of i128 in each weight
    weight_len: usize,
    /// All the weights one after another. A pair that cannot be made has all zeros.
    weights: Vec<i128>,
    allowed: Vec<bool>,
}

impl Graph {
    pub fn new(size: usize) -> Self {
        Graph {
            size,
            weight_len: 0,
            weights: Vec::new(),
            allowed: vec![false; size * size],
        }
    }

    /// The weight must be greater than zero and as long as the others.
    pub fn add_pair(&mut self, a: usize, b: usize, weight: &Weight) {
        debug_assert!(
            weight
                .iter()
                .find(|&&part| part != 0)
                .is_some_and(|&part| part > 0)
        );
        if self.weights.is_empty() {
            self.weight_len = weight.len();
            self.weights = vec![0; self.size * self.size * weight.len()];
        }
        debug_assert_eq!(self.weight_len, weight.len());
        for (from, to) in [(a, b), (b, a)] {
            let index = from * self.size + to;
            self.allowed[index] = true;
            let start = index * self.weight_len;
            self.weights[start..start + self.weight_len].copy_from_slice(weight);
        }
    }

    fn weight(&self, a: usize, b: usize) -> &[i128] {
        let start = (a * self.size + b) * self.weight_len;
        &self.weights[start..start + self.weight_len]
    }
}

/// Returns the partner of every vertex.
pub fn maximum_weight_matching(graph: &Graph) -> Vec<Option<usize>> {
    if graph.weights.is_empty() {
        return vec![None; graph.size];
    }
    let mut solver = Solver::new(graph);
    while solver.improve() {}
    (1..=graph.size)
        .map(|v| solver.mate[v].checked_sub(1))
        .collect()
}

/// Position of a node in the trees of the current search.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Free,
    /// At even distance from the root, it can look for new pairs
    Outer,
    /// At odd distance from the root
    Inner,
}

/// A pair between two real vertices, used to connect two nodes. (0, 0) = no connection.
type Edge = (usize, usize);
const NO_EDGE: Edge = (0, 0);

struct Solver<'a> {
    graph: &'a Graph,
    vertices: usize,
    /// Last node number in use
    last_node: usize,
    capacity: usize,

    duals: Vec<Weight>,
    /// For each node, the vertex at the other end of its pair
    mate: Vec<usize>,
    /// Outermost blossom that contains the node (itself if it is not inside another)
    top: Vec<usize>,
    /// Vertex through which the node was reached in the search
    parent: Vec<usize>,
    label: Vec<Label>,
    /// Outer vertex with the smallest slack towards each node
    best_neighbor: Vec<usize>,
    /// Best edge between each two nodes
    edges: Vec<Edge>,
    /// Nodes that form each blossom, starting with its base
    children: Vec<Vec<usize>>,
    /// Child of the blossom that contains each vertex
    child_with: Vec<usize>,
    visited: Vec<usize>,
    visit_mark: usize,
    queue: VecDeque<usize>,
}

impl<'a> Solver<'a> {
    fn new(graph: &'a Graph) -> Self {
        let vertices = graph.size;
        let capacity = 2 * vertices + 1;
        let largest: Weight = (0..vertices * vertices)
            .map(|index| graph.weight(index / vertices, index % vertices).to_vec())
            .max()
            .unwrap_or_default();

        let mut edges = vec![NO_EDGE; capacity * capacity];
        let mut child_with = vec![0; capacity * capacity];
        for a in 1..=vertices {
            child_with[a * capacity + a] = a;
            for b in 1..=vertices {
                if graph.allowed[(a - 1) * vertices + b - 1] {
                    edges[a * capacity + b] = (a, b);
                }
            }
        }

        let no_dual = vec![0; graph.weight_len];
        let mut duals = vec![largest; vertices + 1];
        duals.resize(capacity, no_dual);
        let mut top = vec![0; capacity];
        for (vertex, node) in top.iter_mut().enumerate().take(vertices + 1) {
            *node = vertex;
        }

        Solver {
            graph,
            vertices,
            last_node: vertices,
            capacity,
            duals,
            mate: vec![0; capacity],
            top,
            parent: vec![0; capacity],
            label: vec![Label::Free; capacity],
            best_neighbor: vec![0; capacity],
            edges,
            children: vec![Vec::new(); capacity],
            child_with,
            visited: vec![0; capacity],
            visit_mark: 0,
            queue: VecDeque::new(),
        }
    }

    fn edge(&self, a: usize, b: usize) -> Edge {
        self.edges[a * self.capacity + b]
    }

    fn slack_part(&self, (a, b): Edge, part: usize) -> i128 {
        self.duals[a][part] + self.duals[b][part] - 2 * self.graph.weight(a - 1, b - 1)[part]
    }

    fn slack(&self, edge: Edge) -> Weight {
        (0..self.graph.weight_len)
            .map(|part| self.slack_part(edge, part))
            .collect()
    }

    fn is_tight(&self, edge: Edge) -> bool {
        (0..self.graph.weight_len).all(|part| self.slack_part(edge, part) == 0)
    }

    fn has_less_slack(&self, a: Edge, b: Edge) -> bool {
        for part in 0..self.graph.weight_len {
            match self.slack_part(a, part).cmp(&self.slack_part(b, part)) {
                Ordering::Less => return true,
                Ordering::Greater => return false,
                Ordering::Equal => {}
            }
        }
        false
    }

    fn update_best_neighbor(&mut self, vertex: usize, node: usize) {
        let current = self.best_neighbor[node];
        if current == 0 || self.has_less_slack(self.edge(vertex, node), self.edge(current, node)) {
            self.best_neighbor[node] = vertex;
        }
    }

    fn find_best_neighbor(&mut self, node: usize) {
        self.best_neighbor[node] = 0;
        for vertex in 1..=self.vertices {
            let other = self.top[vertex];
            if self.edge(vertex, node) != NO_EDGE
                && other != node
                && self.label[other] == Label::Outer
            {
                self.update_best_neighbor(vertex, node);
            }
        }
    }

    /// Queues all the vertices inside the node.
    fn enqueue(&mut self, node: usize) {
        if node <= self.vertices {
            self.queue.push_back(node);
            return;
        }
        for child in self.children[node].clone() {
            self.enqueue(child);
        }
    }

    fn set_top(&mut self, node: usize, top: usize) {
        self.top[node] = top;
        for child in self.children[node].clone() {
            self.set_top(child, top);
        }
    }

    /// Position of a child in the blossom, walking the cycle in the direction where that
    /// position is even.
    fn even_position(&mut self, blossom: usize, child: usize) -> usize {
        let children = &mut self.children[blossom];
        let position = children.iter().position(|&c| c == child).unwrap_or(0);
        if position % 2 == 0 {
            return position;
        }
        children[1..].reverse();
        children.len() - position
    }

    /// Matches `node` with `other`, rearranging the pairs inside the blossoms.
    fn set_mate(&mut self, node: usize, other: usize) {
        let edge = self.edge(node, other);
        self.mate[node] = edge.1;
        if node <= self.vertices {
            return;
        }
        let entry = self.child_with[node * self.capacity + edge.0];
        let position = self.even_position(node, entry);
        for i in 0..position {
            let (child, neighbor) = (self.children[node][i], self.children[node][i ^ 1]);
            self.set_mate(child, neighbor);
        }
        self.set_mate(entry, other);
        self.children[node].rotate_left(position);
    }

    /// Flips the pairs from `node` up to the root of its tree.
    fn flip_path(&mut self, mut node: usize, mut other: usize) {
        loop {
            let previous = self.top[self.mate[node]];
            self.set_mate(node, other);
            if previous == 0 {
                return;
            }
            let next = self.top[self.parent[previous]];
            self.set_mate(previous, next);
            node = next;
            other = previous;
        }
    }

    /// First common node of the two paths to the root. 0 if they are in different trees.
    fn common_ancestor(&mut self, mut a: usize, mut b: usize) -> usize {
        self.visit_mark += 1;
        while a != 0 || b != 0 {
            if a != 0 {
                if self.visited[a] == self.visit_mark {
                    return a;
                }
                self.visited[a] = self.visit_mark;
                a = self.top[self.mate[a]];
                if a != 0 {
                    a = self.top[self.parent[a]];
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
        0
    }

    /// Nodes from `start` to just before `ancestor`.
    fn path_to(&mut self, start: usize, ancestor: usize) -> Vec<usize> {
        let mut path = Vec::new();
        let mut node = start;
        while node != ancestor {
            let inner = self.top[self.mate[node]];
            path.push(node);
            path.push(inner);
            self.enqueue(inner);
            node = self.top[self.parent[inner]];
        }
        path
    }

    fn shrink_blossom(&mut self, a: usize, ancestor: usize, b: usize) {
        let mut blossom = self.vertices + 1;
        while blossom <= self.last_node && self.top[blossom] != 0 {
            blossom += 1;
        }
        self.last_node = self.last_node.max(blossom);

        let mut children = self.path_to(a, ancestor);
        children.push(ancestor);
        children.reverse();
        children.extend(self.path_to(b, ancestor));

        self.duals[blossom].fill(0);
        self.label[blossom] = Label::Outer;
        self.mate[blossom] = self.mate[ancestor];
        self.children[blossom] = children.clone();
        self.set_top(blossom, blossom);

        for node in 1..=self.last_node {
            self.edges[blossom * self.capacity + node] = NO_EDGE;
            self.edges[node * self.capacity + blossom] = NO_EDGE;
        }
        for vertex in 1..=self.vertices {
            self.child_with[blossom * self.capacity + vertex] = 0;
        }
        for child in children {
            for node in 1..=self.last_node {
                let candidate = self.edge(child, node);
                let current = self.edge(blossom, node);
                if candidate != NO_EDGE
                    && (current == NO_EDGE || self.has_less_slack(candidate, current))
                {
                    self.edges[blossom * self.capacity + node] = candidate;
                    self.edges[node * self.capacity + blossom] = (candidate.1, candidate.0);
                }
            }
            for vertex in 1..=self.vertices {
                if self.child_with[child * self.capacity + vertex] != 0 {
                    self.child_with[blossom * self.capacity + vertex] = child;
                }
            }
        }
        self.find_best_neighbor(blossom);
    }

    /// Undoes an inner blossom whose dual reached zero, keeping its children in the tree.
    fn expand_blossom(&mut self, blossom: usize) {
        for child in self.children[blossom].clone() {
            self.set_top(child, child);
        }
        let entry_vertex = self.edge(blossom, self.parent[blossom]).0;
        let entry = self.child_with[blossom * self.capacity + entry_vertex];
        let position = self.even_position(blossom, entry);
        let children = std::mem::take(&mut self.children[blossom]);

        for pair in children[..position].chunks(2) {
            let (inner, outer) = (pair[0], pair[1]);
            self.parent[inner] = self.edge(outer, inner).0;
            self.label[inner] = Label::Inner;
            self.label[outer] = Label::Outer;
            self.best_neighbor[inner] = 0;
            self.find_best_neighbor(outer);
            self.enqueue(outer);
        }
        self.label[entry] = Label::Inner;
        self.parent[entry] = self.parent[blossom];
        for &child in &children[position + 1..] {
            self.label[child] = Label::Free;
            self.find_best_neighbor(child);
        }
        self.top[blossom] = 0;
    }

    /// Uses a tight edge that starts in an outer node. Returns true if the matching improved.
    fn use_edge(&mut self, edge: Edge) -> bool {
        let (from, to) = (self.top[edge.0], self.top[edge.1]);
        match self.label[to] {
            Label::Free => {
                self.parent[to] = edge.0;
                self.label[to] = Label::Inner;
                let next = self.top[self.mate[to]];
                self.best_neighbor[to] = 0;
                self.best_neighbor[next] = 0;
                self.label[next] = Label::Outer;
                self.enqueue(next);
                false
            }
            Label::Outer => {
                let ancestor = self.common_ancestor(from, to);
                if ancestor == 0 {
                    self.flip_path(from, to);
                    self.flip_path(to, from);
                    return true;
                }
                self.shrink_blossom(from, ancestor, to);
                false
            }
            Label::Inner => false,
        }
    }

    fn is_top_node(&self, node: usize) -> bool {
        self.top[node] == node
    }

    /// One search. Returns false when the matching cannot be improved any more.
    fn improve(&mut self) -> bool {
        self.label.fill(Label::Free);
        self.best_neighbor.fill(0);
        self.queue.clear();
        for node in 1..=self.last_node {
            if self.is_top_node(node) && self.mate[node] == 0 {
                self.parent[node] = 0;
                self.label[node] = Label::Outer;
                self.enqueue(node);
            }
        }
        if self.queue.is_empty() {
            return false;
        }

        loop {
            if self.grow_trees() {
                return true;
            }
            if !self.lower_duals() {
                return false;
            }
            for node in 1..=self.last_node {
                let neighbor = self.best_neighbor[node];
                if self.is_top_node(node) && neighbor != 0 && self.top[neighbor] != node {
                    let edge = self.edge(neighbor, node);
                    if self.is_tight(edge) && self.use_edge(edge) {
                        return true;
                    }
                }
            }
            for blossom in self.vertices + 1..=self.last_node {
                if self.is_top_node(blossom)
                    && self.label[blossom] == Label::Inner
                    && self.duals[blossom].iter().all(|&part| part == 0)
                {
                    self.expand_blossom(blossom);
                }
            }
        }
    }

    fn grow_trees(&mut self) -> bool {
        while let Some(vertex) = self.queue.pop_front() {
            if self.label[self.top[vertex]] == Label::Inner {
                continue;
            }
            for other in 1..=self.vertices {
                let edge = self.edge(vertex, other);
                if edge == NO_EDGE || self.top[vertex] == self.top[other] {
                    continue;
                }
                if !self.is_tight(edge) {
                    self.update_best_neighbor(vertex, self.top[other]);
                } else if self.use_edge(edge) {
                    return true;
                }
            }
        }
        false
    }

    /// Changes the duals as much as possible without breaking any rule. Returns false when an
    /// unmatched vertex reaches zero, which means that the matching is already the best one.
    fn lower_duals(&mut self) -> bool {
        // An unmatched vertex always has the lowest dual among the outer ones
        let mut step: Option<Weight> = None;
        for vertex in 1..=self.vertices {
            if self.label[self.top[vertex]] == Label::Outer {
                keep_smallest(&mut step, self.duals[vertex].clone());
            }
        }
        let limit = step.clone();

        for node in 1..=self.last_node {
            if !self.is_top_node(node) {
                continue;
            }
            if node > self.vertices && self.label[node] == Label::Inner {
                keep_smallest(&mut step, halved(self.duals[node].clone()));
            }
            let neighbor = self.best_neighbor[node];
            if neighbor != 0 {
                match self.label[node] {
                    Label::Free => {
                        keep_smallest(&mut step, self.slack(self.edge(neighbor, node)));
                    }
                    Label::Outer => {
                        keep_smallest(&mut step, halved(self.slack(self.edge(neighbor, node))));
                    }
                    Label::Inner => {}
                }
            }
        }
        if step == limit {
            return false;
        }
        let Some(step) = step else {
            return false;
        };

        for vertex in 1..=self.vertices {
            match self.label[self.top[vertex]] {
                Label::Outer => add_multiple(&mut self.duals[vertex], &step, -1),
                Label::Inner => add_multiple(&mut self.duals[vertex], &step, 1),
                Label::Free => {}
            }
        }
        for blossom in self.vertices + 1..=self.last_node {
            if self.is_top_node(blossom) {
                match self.label[blossom] {
                    Label::Outer => add_multiple(&mut self.duals[blossom], &step, 2),
                    Label::Inner => add_multiple(&mut self.duals[blossom], &step, -2),
                    Label::Free => {}
                }
            }
        }
        true
    }
}

fn keep_smallest(smallest: &mut Option<Weight>, candidate: Weight) {
    if smallest.as_ref().is_none_or(|current| candidate < *current) {
        *smallest = Some(candidate);
    }
}

/// The values halved here are always even, because all the outer duals have the same parity.
fn halved(mut weight: Weight) -> Weight {
    for part in &mut weight {
        debug_assert!(*part % 2 == 0);
        *part /= 2;
    }
    weight
}

fn add_multiple(target: &mut Weight, amount: &Weight, times: i128) {
    for (part, change) in target.iter_mut().zip(amount) {
        *part += times * change;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tries every matching. Only for tiny graphs.
    fn best_by_brute_force(weights: &[Vec<Option<Weight>>], free: &mut Vec<usize>) -> Weight {
        let Some(first) = free.pop() else {
            return vec![0, 0];
        };
        let mut best = best_by_brute_force(weights, free);
        for index in 0..free.len() {
            let other = free[index];
            if let Some(weight) = &weights[first][other] {
                let mut rest = free.clone();
                rest.remove(index);
                let mut total = best_by_brute_force(weights, &mut rest);
                add_multiple(&mut total, weight, 1);
                best = best.max(total);
            }
        }
        free.push(first);
        best
    }

    #[test]
    fn matches_brute_force_on_random_graphs() {
        let mut state: u64 = 12345;
        let mut random = |limit: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % limit
        };

        for _ in 0..3000 {
            let size = 2 + random(8) as usize;
            let mut graph = Graph::new(size);
            let mut weights = vec![vec![None; size]; size];
            for a in 0..size {
                for b in 0..a {
                    if random(4) == 0 {
                        continue;
                    }
                    // The second part can be negative, the first one keeps the weight positive
                    let weight = vec![1 + i128::from(random(4)), i128::from(random(9)) - 4];
                    graph.add_pair(a, b, &weight);
                    weights[a][b] = Some(weight.clone());
                    weights[b][a] = Some(weight);
                }
            }

            let mates = maximum_weight_matching(&graph);
            let mut total = vec![0, 0];
            for (a, mate) in mates.iter().enumerate() {
                if let Some(b) = *mate {
                    assert_eq!(mates[b], Some(a));
                    if a < b {
                        add_multiple(&mut total, weights[a][b].as_ref().unwrap(), 1);
                    }
                }
            }
            assert_eq!(
                total,
                best_by_brute_force(&weights, &mut (0..size).collect())
            );
        }
    }
}
