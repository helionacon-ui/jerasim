//! Wire routing on a grid: every wire goes in straight horizontal and vertical runs around the
//! parts, leaves its output to the right and reaches its input from the left. Wires of the same
//! output share their way and part at a joint (drawn as a dot); wires of different outputs may
//! cross but never run on top of each other.

use std::collections::{BinaryHeap, HashMap, HashSet};

pub type Cell = (i32, i32);

pub struct Job {
    /// Which output the wire carries: wires of the same net may share cells.
    pub net: u32,
    pub from: Cell,
    /// The way the wire leaves each pin: 0 right, 1 left, 2 down, 3 up.
    pub from_dir: u8,
    pub to: Cell,
    pub to_dir: u8,
}

#[derive(Default, Clone, Debug)]
pub struct Routed {
    /// For each job, the corners of its way from output to input. Empty when there is none.
    pub paths: Vec<Vec<Cell>>,
    /// Where wires of one net part: (net, cell).
    pub joints: Vec<(u32, Cell)>,
}

const DIRS: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const STEP: u32 = 10;
const SHARED: u32 = 2;
const TURN: u32 = 25;
const CROSS: u32 = 12;
const OVERLAP: u32 = 150;
const CLOSE: u32 = 6;

/// `obstacles` are the parts as (x0, y0, x1, y1), edges included; pins sit on the edges.
pub fn route(obstacles: &[(i32, i32, i32, i32)], jobs: &[Job]) -> Routed {
    let mut out = Routed { paths: vec![Vec::new(); jobs.len()], joints: Vec::new() };
    if jobs.is_empty() {
        return out;
    }
    let xs = obstacles.iter().flat_map(|o| [o.0, o.2]).chain(jobs.iter().flat_map(|j| [j.from.0, j.to.0]));
    let ys = obstacles.iter().flat_map(|o| [o.1, o.3]).chain(jobs.iter().flat_map(|j| [j.from.1, j.to.1]));
    let (x0, x1) = (xs.clone().min().unwrap_or(0) - 5, xs.max().unwrap_or(0) + 5);
    let (y0, y1) = (ys.clone().min().unwrap_or(0) - 5, ys.max().unwrap_or(0) + 5);
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    if w * h > 400_000 {
        return out;
    }
    let idx = |c: Cell| (c.1 - y0) as usize * w + (c.0 - x0) as usize;
    let inside = |c: Cell| c.0 >= x0 && c.0 <= x1 && c.1 >= y0 && c.1 <= y1;
    let mut blocked = vec![false; w * h];
    for o in obstacles {
        for y in o.1..=o.3 {
            for x in o.0..=o.2 {
                blocked[idx((x, y))] = true;
            }
        }
    }
    // Cells right next to a part: wires keep off them when they can.
    let mut near = vec![false; w * h];
    for o in obstacles {
        for y in o.1 - 1..=o.3 + 1 {
            for x in o.0 - 1..=o.2 + 1 {
                if inside((x, y)) {
                    near[idx((x, y))] = true;
                }
            }
        }
    }
    // Who runs through each cell, horizontally [0] and vertically [1] (net + 1; 0 is nobody).
    let mut used = vec![[0u32; 2]; w * h];
    // The cell in front of every pin belongs to its wire.
    for j in jobs {
        let (f, t) = (DIRS[j.from_dir as usize % 4], DIRS[j.to_dir as usize % 4]);
        for c in [(j.from.0 + f.0, j.from.1 + f.1), (j.to.0 + t.0, j.to.1 + t.1)] {
            if inside(c) && used[idx(c)][0] == 0 {
                used[idx(c)][0] = j.net + 1;
            }
        }
    }
    let mut edges: HashMap<u32, HashSet<(Cell, Cell)>> = HashMap::new();
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|&i| (jobs[i].from.0 - jobs[i].to.0).abs() + (jobs[i].from.1 - jobs[i].to.1).abs());
    for i in order {
        let j = &jobs[i];
        if !inside(j.from) || !inside(j.to) || j.from == j.to {
            continue;
        }
        let me = j.net + 1;
        let guess = |c: Cell| ((c.0 - j.to.0).abs() + (c.1 - j.to.1).abs()) as u32 * SHARED;
        // The cells right and left of a pin that points up or down are open to its own wire.
        let beside =
            |c: Cell| [(j.from, j.from_dir), (j.to, j.to_dir)].iter().any(|(pin, d)| *d % 4 >= 2 && c.1 == pin.1 && (c.0 - pin.0).abs() == 1);
        let mut best = vec![u32::MAX; w * h * 4];
        let mut came = vec![u32::MAX; w * h * 4];
        let mut heap = BinaryHeap::new();
        let start = idx(j.from) * 4 + j.from_dir as usize % 4;
        best[start] = 0;
        heap.push((std::cmp::Reverse(guess(j.from)), 0u32, j.from, j.from_dir as usize % 4));
        let mut goal = None;
        while let Some((_, cost, cell, dir)) = heap.pop() {
            let state = idx(cell) * 4 + dir;
            if cost > best[state] {
                continue;
            }
            if cell == j.to {
                goal = Some(state);
                break;
            }
            for (nd, d) in DIRS.iter().enumerate() {
                // No turning back; and out of the pin never into its own part. Leaving sideways
                // is allowed (it counts as a turn): it saves a wire a needless jog.
                // Only pins that point up or down (the ends of an upright part) take a wire from
                // the side: there it reads as the usual T.
                let (fd, td) = (j.from_dir as usize % 4, j.to_dir as usize % 4);
                let from_side = fd >= 2 && nd < 2;
                if (nd == (dir ^ 1) && cell != j.from) || (cell == j.from && nd != fd && !from_side) {
                    continue;
                }
                let next = (cell.0 + d.0, cell.1 + d.1);
                if !inside(next) {
                    continue;
                }
                let ni = idx(next);
                // Into a pin from the front or from a side, never through its part.
                let mut sideways = false;
                if next == j.to {
                    sideways = td >= 2 && nd < 2;
                    if nd != td ^ 1 && !sideways {
                        continue;
                    }
                } else if blocked[ni] && !beside(next) {
                    continue;
                }
                let o = nd / 2;
                let (along, across) = (used[ni][o], used[ni][1 - o]);
                let mut c = if along == me { SHARED } else { STEP };
                if along != 0 && along != me {
                    c += OVERLAP;
                }
                if across != 0 && across != me {
                    c += CROSS;
                }
                if along != me {
                    if near[ni] {
                        c += CLOSE;
                    }
                    // Running side by side with another wire, one cell apart, reads badly.
                    let side = if o == 0 { [(next.0, next.1 - 1), (next.0, next.1 + 1)] } else { [(next.0 - 1, next.1), (next.0 + 1, next.1)] };
                    if side.iter().any(|s| inside(*s) && used[idx(*s)][o] != 0 && used[idx(*s)][o] != me) {
                        c += CLOSE;
                    }
                }
                if nd != dir {
                    c += TURN;
                    // A corner on someone else's wire would read as a joint.
                    let here = used[idx(cell)];
                    if here.iter().any(|&u| u != 0 && u != me) {
                        c += OVERLAP;
                    }
                }
                if sideways {
                    c += TURN;
                }
                let total = cost + c;
                let ns = ni * 4 + nd;
                if total < best[ns] {
                    best[ns] = total;
                    came[ns] = state as u32;
                    heap.push((std::cmp::Reverse(total + guess(next)), total, next, nd));
                }
            }
        }
        let Some(mut state) = goal else { continue };
        let mut cells = Vec::new();
        loop {
            let ci = state / 4;
            cells.push(((ci % w) as i32 + x0, (ci / w) as i32 + y0));
            if came[state] == u32::MAX {
                break;
            }
            state = came[state] as usize;
        }
        cells.reverse();
        let net_edges = edges.entry(j.net).or_default();
        for pair in cells.windows(2) {
            let o = if pair[0].1 == pair[1].1 { 0 } else { 1 };
            for c in pair {
                let u = &mut used[idx(*c)][o];
                if *u == 0 {
                    *u = me;
                }
            }
            net_edges.insert((pair[0].min(pair[1]), pair[0].max(pair[1])));
        }
        // Only the corners.
        let mut corners = vec![cells[0]];
        for k in 1..cells.len() - 1 {
            let (a, b, c) = (cells[k - 1], cells[k], cells[k + 1]);
            if (b.0 - a.0, b.1 - a.1) != (c.0 - b.0, c.1 - b.1) {
                corners.push(b);
            }
        }
        corners.push(cells[cells.len() - 1]);
        out.paths[i] = corners;
    }
    for (net, set) in &edges {
        let mut degree: HashMap<Cell, u32> = HashMap::new();
        for (a, b) in set {
            *degree.entry(*a).or_default() += 1;
            *degree.entry(*b).or_default() += 1;
        }
        out.joints.extend(degree.into_iter().filter(|(_, d)| *d >= 3).map(|(c, _)| (*net, c)));
    }
    out.joints.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cell a path goes through, from its corners.
    fn cells(path: &[Cell]) -> Vec<Cell> {
        let mut v = vec![path[0]];
        for p in path.windows(2) {
            let (mut c, to) = (p[0], p[1]);
            while c != to {
                c = (c.0 + (to.0 - c.0).signum(), c.1 + (to.1 - c.1).signum());
                v.push(c);
            }
        }
        v
    }

    #[test]
    fn goes_around_parts_and_enters_from_the_left() {
        // A part in the way between the output at (0,0) and the input at (20,0).
        let r = route(&[(8, -3, 12, 3)], &[Job { net: 0, from_dir: 0, to_dir: 1, from: (0, 0), to: (20, 0) }]);
        let path = cells(&r.paths[0]);
        assert_eq!((path[0], path[1]), ((0, 0), (1, 0)));
        assert_eq!(path[path.len() - 2], (19, 0));
        assert!(path.iter().all(|c| !(c.0 >= 8 && c.0 <= 12 && c.1 >= -3 && c.1 <= 3)));
        // Straight when nothing is in the way; back to the left when the input is behind.
        assert_eq!(route(&[], &[Job { net: 0, from_dir: 0, to_dir: 1, from: (0, 0), to: (9, 0) }]).paths[0], vec![(0, 0), (9, 0)]);
        let back = route(&[], &[Job { net: 0, from_dir: 0, to_dir: 1, from: (10, 0), to: (0, 4) }]);
        assert_eq!(cells(&back.paths[0])[1], (11, 0));
    }

    #[test]
    fn leaves_and_arrives_the_way_the_pins_point() {
        // Out of a pin at (0,0) that points up, into one at (6,0) that points down.
        let r = route(&[], &[Job { net: 0, from: (0, 0), from_dir: 3, to: (6, 0), to_dir: 2 }]);
        // Both point up or down: a level wire from one end to the other is the short way.
        assert_eq!(r.paths[0], vec![(0, 0), (6, 0)]);
        // With a part in between it has to leave upwards, as the pin points.
        let r = route(&[(2, -1, 4, 6)], &[Job { net: 0, from: (0, 0), from_dir: 3, to: (6, 0), to_dir: 3 }]);
        assert_eq!(cells(&r.paths[0])[1], (0, -1));
        // An upright part between two level wires takes them from the side, with no jog.
        let r = route(&[(-1, 0, 1, 6)], &[Job { net: 0, from: (-8, 0), from_dir: 0, to: (0, 0), to_dir: 3 }]);
        assert_eq!(r.paths[0], vec![(-8, 0), (0, 0)]);
    }

    #[test]
    fn one_output_shares_its_way_and_others_never_overlap() {
        let jobs = [
            Job { net: 0, from_dir: 0, to_dir: 1, from: (0, 0), to: (20, -4) },
            Job { net: 0, from_dir: 0, to_dir: 1, from: (0, 0), to: (20, 6) },
            Job { net: 1, from_dir: 0, to_dir: 1, from: (0, 2), to: (20, -2) },
            Job { net: 1, from_dir: 0, to_dir: 1, from: (0, 2), to: (20, 8) },
        ];
        let r = route(&[], &jobs);
        assert!(r.paths.iter().all(|p| !p.is_empty()));
        // Each output parts once.
        assert_eq!(r.joints.iter().filter(|j| j.0 == 0).count(), 1);
        assert_eq!(r.joints.iter().filter(|j| j.0 == 1).count(), 1);
        // Wires of different outputs share no stretch (two cells in a row).
        let stretches = |p: &Vec<Cell>| cells(p).windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))).collect::<HashSet<_>>();
        for a in 0..2 {
            for b in 2..4 {
                assert!(stretches(&r.paths[a]).is_disjoint(&stretches(&r.paths[b])), "{a} over {b}");
            }
        }
    }
}
