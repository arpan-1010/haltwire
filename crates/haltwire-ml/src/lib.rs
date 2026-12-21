//! Isolation Forest (Liu, Ting and Zhou, 2008).
use serde::{Deserialize, Serialize};

pub const DIMS: usize = 6;
/// outflow_bps, reentry_depth, price_move_bps, operator_withdrawal, window_outflow_bps, sender_nonce
pub type Sample = [f64; DIMS];

const TREES: usize = 100;
const SAMPLE_SIZE: usize = 256;
const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

/// SplitMix64: small and reproducible.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

#[derive(Serialize, Deserialize)]
enum Node {
    Leaf { size: usize },
    Split { feature: usize, at: f64, left: Box<Node>, right: Box<Node> },
}

/// Expected path length of an unsuccessful binary search tree lookup.
fn average_path(n: usize) -> f64 {
    match n {
        0 | 1 => 0.0,
        2 => 1.0,
        _ => {
            let n = n as f64;
            2.0 * ((n - 1.0).ln() + EULER_GAMMA) - 2.0 * (n - 1.0) / n
        }
    }
}

fn build(rows: Vec<Sample>, depth: usize, limit: usize, rng: &mut Rng) -> Node {
    if depth >= limit || rows.len() <= 1 {
        return Node::Leaf { size: rows.len() };
    }
    let ranges: Vec<(usize, f64, f64)> = (0..DIMS)
        .filter_map(|f| {
            let min = rows.iter().map(|r| r[f]).fold(f64::INFINITY, f64::min);
            let max = rows.iter().map(|r| r[f]).fold(f64::NEG_INFINITY, f64::max);
            (min < max).then_some((f, min, max))
        })
        .collect();
    if ranges.is_empty() {
        return Node::Leaf { size: rows.len() };
    }
    let (feature, min, max) = ranges[rng.below(ranges.len())];
    let at = min + rng.unit() * (max - min);
    let (left, right): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r[feature] <= at);
    Node::Split {
        feature,
        at,
        left: Box::new(build(left, depth + 1, limit, rng)),
        right: Box::new(build(right, depth + 1, limit, rng)),
    }
}

fn path(node: &Node, x: &Sample, depth: f64) -> f64 {
    match node {
        Node::Leaf { size } => depth + average_path(*size),
        Node::Split { feature, at, left, right } => {
            let next = if x[*feature] <= *at { left } else { right };
            path(next, x, depth + 1.0)
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Forest {
    trees: Vec<Node>,
    sample_size: usize,
}

impl Forest {
    pub fn fit(data: &[Sample], seed: u64) -> Self {
        assert!(data.len() >= 2, "need at least two samples");
        let mut rng = Rng(seed);
        let sample_size = data.len().min(SAMPLE_SIZE);
        let limit = (sample_size as f64).log2().ceil() as usize;
        let trees = (0..TREES)
            .map(|_| {
                let mut pool = data.to_vec();
                for i in 0..sample_size {
                    let j = i + rng.below(pool.len() - i);
                    pool.swap(i, j);
                }
                pool.truncate(sample_size);
                build(pool, 0, limit, &mut rng)
            })
            .collect();
        Self { trees, sample_size }
    }

    /// Between 0 and 1. Higher means more unusual.
    pub fn score(&self, x: &Sample) -> f64 {
        let mean = self.trees.iter().map(|t| path(t, x, 0.0)).sum::<f64>() / self.trees.len() as f64;
        2f64.powf(-mean / average_path(self.sample_size))
    }
}

#[derive(Serialize, Deserialize)]
pub struct Model {
    pub forest: Forest,
    pub threshold: f64,
}

impl Model {
    pub fn flags(&self, x: &Sample) -> bool {
        self.forest.score(x) > self.threshold
    }
}

pub fn quantile(mut values: Vec<f64>, q: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let index = (q * values.len() as f64).ceil() as usize;
    values[index.clamp(1, values.len()) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal() -> Vec<Sample> {
        (0..200)
            .map(|i| [(i % 20) as f64, 1.0, 0.0, f64::from(u8::from(i % 7 == 0)), (i % 10) as f64, 0.0])
            .collect()
    }

    fn at(outflow: f64, depth: f64, window: f64) -> Sample {
        [outflow, depth, 0.0, 0.0, window, 0.0]
    }

    #[test]
    fn large_outflow_scores_higher_than_typical() {
        let forest = Forest::fit(&normal(), 1);
        assert!(forest.score(&at(9000.0, 1.0, 5.0)) > forest.score(&at(10.0, 1.0, 5.0)));
    }

    #[test]
    fn window_outflow_is_seen_when_it_varies_in_training() {
        let forest = Forest::fit(&normal(), 1);
        assert!(forest.score(&at(10.0, 1.0, 9000.0)) > forest.score(&at(10.0, 1.0, 5.0)));
    }

    #[test]
    fn values_beyond_training_range_look_like_the_edge() {
        let forest = Forest::fit(&normal(), 1);
        assert_eq!(forest.score(&at(9000.0, 1.0, 5.0)), forest.score(&at(19.0, 1.0, 5.0)));
    }

    #[test]
    fn features_constant_in_training_are_invisible() {
        let forest = Forest::fit(&normal(), 1);
        assert_eq!(forest.score(&at(10.0, 1.0, 5.0)), forest.score(&at(10.0, 9.0, 5.0)));
    }

    #[test]
    fn same_seed_and_reload_give_same_score() {
        let x = at(10.0, 1.0, 5.0);
        let a = Forest::fit(&normal(), 7);
        let b = Forest::fit(&normal(), 7);
        assert_eq!(a.score(&x), b.score(&x));
        let c: Forest = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert!((a.score(&x) - c.score(&x)).abs() < 1e-9);
    }

    #[test]
    fn quantile_picks_expected_value() {
        assert_eq!(quantile(vec![4.0, 1.0, 3.0, 2.0], 0.75), 3.0);
    }
}