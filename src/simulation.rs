use super::*;
use std::collections::VecDeque;

pub const STEP: i32 = 50;
pub const COLS: usize = (LIMIT.0 / STEP) as usize;
const CELLS: usize = COLS * (LIMIT.1 / STEP) as usize;
const NEVER: usize = usize::MAX;
pub fn point(i: usize) -> (i32, i32) {
    (
        (i % COLS) as i32 * STEP + STEP / 2,
        (i / COLS) as i32 * STEP + STEP / 2,
    )
}
fn adjacent(i: usize) -> impl Iterator<Item = usize> {
    [i.wrapping_sub(COLS), i + 1, i + COLS, i.wrapping_sub(1)]
        .into_iter()
        .filter(move |&n| n < CELLS && (n.abs_diff(i) == COLS || n / COLS == i / COLS))
}
pub fn percentage(clean: usize, area: usize) -> f64 {
    if area == 0 {
        0.
    } else {
        100. * clean.min(area) as f64 / area as f64
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Good,
    Missed,
    Blocked,
}
pub struct Report {
    pub verdict: Verdict,
    pub reason: String,
    pub remedy: String,
}
pub struct Simulation {
    pub path: Vec<usize>,
    pub first: Vec<usize>,
    pub area: usize,
    pub clean: usize,
    pub report: Report,
}
impl Simulation {
    pub fn coverage(&self) -> f64 {
        percentage(self.clean, self.area)
    }
    pub fn seconds(&self) -> f64 {
        self.path.len() as f64 * 0.25
    }
    pub fn run(plan: &Plan, r: Robot, mode: Mode) -> Option<Self> {
        if !plan.validate() {
            return None;
        }
        Robot::from_inputs(r.values().map(f64::from), r.d_shape)?;
        let mut floor = vec![false; CELLS];
        let mut free = vec![false; CELLS];
        let rooms: Vec<_> = plan.items.iter().filter(|i| i.kind == Room).collect();
        let obstacles: Vec<_> = plan
            .items
            .iter()
            .filter(|i| {
                i.blocks(r)
                    && rooms.iter().any(|room| {
                        i.x < room.x + room.w
                            && i.x + i.w > room.x
                            && i.y < room.y + room.h
                            && i.y + i.h > room.y
                    })
            })
            .collect();
        let mut barriers = plan.boundary();
        barriers.extend(obstacles.iter().map(|o| [o.x, o.y, o.w, o.h]));
        let mut area = 0;
        for i in 0..CELLS {
            let (x, y) = point(i);
            if !rooms.iter().any(|room| room.contains(x, y)) {
                continue;
            }
            floor[i] = !obstacles.iter().any(|o| o.excluded() && o.contains(x, y));
            if !floor[i] {
                continue;
            }
            area += 1;
            // Exact millimetre tests at grid centres. A D-shaped robot uses
            // a conservative square envelope so its flat edge can turn.
            free[i] = barriers.iter().all(|&[bx, by, w, h]| {
                let dx = (bx - x).max(x - bx - w).max(0);
                let dy = (by - y).max(y - by - h).max(0);
                let dist2 = if r.d_shape {
                    dx.max(dy).pow(2)
                } else {
                    dx * dx + dy * dy
                };
                4 * dist2 >= r.diameter * r.diameter
            });
        }
        let radius = (r.diameter + STEP - 1) / (2 * STEP);
        let mut walker = Walker::new(&free);
        if let Some(start) = (0..CELLS)
            .find(|&i| free[i] && rooms[0].contains(point(i).0, point(i).1))
            .or_else(|| free.iter().position(|&v| v))
        {
            walker.path.push(start);
            walker.connect(start);
            match mode {
                Mode::Zigzag => walker.sweep(r.width),
                Mode::WallFollow => walker.contours(r.width),
                Mode::Random => walker.bounce(),
            }
        }
        let path = walker.path;
        let mut first = vec![NEVER; CELLS];
        let mut clean = 0;
        let brush = (r.width / (2 * STEP)).min(radius + 1);
        let mut seen = vec![false; CELLS];
        for (time, &cell) in path.iter().enumerate() {
            if seen[cell] {
                continue;
            }
            seen[cell] = true;
            let (x, y) = point(cell);
            for dy in -brush..=brush {
                for dx in -brush..=brush {
                    let n = (cell as i32 + dy * COLS as i32 + dx) as usize;
                    if n >= CELLS
                        || first[n] != NEVER
                        || !floor[n]
                        || point(n).0.abs_diff(x) > (brush * STEP) as u32
                    {
                        continue;
                    }
                    let (px, py) = (x + dx * STEP, y + dy * STEP);
                    if obstacles.iter().any(|o| o.contains(px, py)) {
                        continue;
                    }
                    first[n] = time;
                    clean += 1;
                }
            }
        }
        let blocked = path.is_empty()
            || rooms.iter().any(|room| {
                !(0..CELLS).any(|i| walker.reachable[i] && room.contains(point(i).0, point(i).1))
            });
        let report = diagnose(
            r,
            mode,
            &obstacles,
            blocked,
            percentage(clean, area),
            path.is_empty(),
        );
        Some(Self {
            path,
            first,
            area,
            clean,
            report,
        })
    }
}
fn diagnose(
    r: Robot,
    mode: Mode,
    items: &[&Item],
    blocked: bool,
    coverage: f64,
    no_start: bool,
) -> Report {
    let verdict = if blocked {
        Verdict::Blocked
    } else if coverage < 95. {
        Verdict::Missed
    } else {
        Verdict::Good
    };

    let raised = items.iter().find(|o| o.kind.raised());
    let low = items
        .iter()
        .filter(|o| o.kind.furniture() && o.mm > 0)
        .max_by_key(|o| o.w * o.h);
    let (reason, remedy) = if verdict == Verdict::Good {
        (
            format!("폭 {} mm 로봇이 모든 방에 진입해요.", r.diameter),
            "현재 통로 폭을 유지하세요.".into(),
        )
    } else if let Some(o) = raised
        && (blocked || low.is_none())
    {
        (
            format!("{} {} mm > 등반 한계 {} mm", o.kind.label(), o.mm, r.climb),
            format!(
                "{} 높이를 {} mm 이하로 낮춰 보세요.",
                o.kind.label(),
                r.climb
            ),
        )
    } else if blocked && !(no_start && low.is_some()) {
        (
            format!("폭 {} mm 로봇이 못 들어가는 방이 있어요.", r.diameter),
            format!("방 사이 통로를 {} mm 이상 확보하세요.", r.diameter),
        )
    } else if let Some(o) = low {
        (
            format!(
                "{} 하부 {} mm < 로봇 높이 {} mm",
                o.kind.label(),
                o.mm,
                r.height
            ),
            format!(
                "{} 하부를 {} mm 이상으로 높여 보세요.",
                o.kind.label(),
                r.height
            ),
        )
    } else if mode == Mode::Random {
        (
            "무작위 주행으로 빈 곳이 남아요.".into(),
            "지그재그 주행을 선택해 보세요.".into(),
        )
    } else {
        (
            format!("청소 폭 {} mm로 가장자리가 남아요.", r.width),
            "가구 사이의 간격을 넓혀 보세요.".into(),
        )
    };
    Report {
        verdict,
        reason,
        remedy,
    }
}

// All jumps between sweep segments are expanded into a shortest walk.
// Bounds keep adversarial imported layouts from monopolizing the UI thread.
struct Walker<'a> {
    free: &'a [bool],
    reachable: Vec<bool>,
    path: Vec<usize>,
    parent: Vec<usize>,
    queue: VecDeque<usize>,
    budget: usize,
}
impl<'a> Walker<'a> {
    fn new(free: &'a [bool]) -> Self {
        Self {
            free,
            reachable: vec![false; CELLS],
            path: vec![],
            parent: vec![NEVER; CELLS],
            queue: VecDeque::new(),
            budget: 8_000_000,
        }
    }
    fn connect(&mut self, start: usize) {
        self.queue.push_back(start);
        self.reachable[start] = true;
        while let Some(i) = self.queue.pop_front() {
            for n in adjacent(i) {
                if self.free[n] && !self.reachable[n] {
                    self.reachable[n] = true;
                    self.queue.push_back(n)
                }
            }
        }
    }
    fn walk(&mut self, target: usize) -> bool {
        let start = *self.path.last().unwrap();
        if self.path.len() >= 100_000 || self.budget == 0 {
            return false;
        }
        if start == target {
            return true;
        }
        if adjacent(start).any(|i| i == target) {
            self.path.push(target);
            return true;
        }
        self.parent.fill(NEVER);
        self.queue.clear();
        self.queue.push_back(start);
        self.parent[start] = start;
        while let Some(i) = self.queue.pop_front() {
            if self.budget == 0 {
                return false;
            }
            self.budget -= 1;
            if i == target {
                break;
            }
            for n in adjacent(i) {
                if self.reachable[n] && self.parent[n] == NEVER {
                    self.parent[n] = i;
                    self.queue.push_back(n)
                }
            }
        }
        let begin = self.path.len();
        let mut n = target;
        while n != start {
            self.path.push(n);
            n = self.parent[n]
        }
        self.path[begin..].reverse();
        true
    }
    fn sweep(&mut self, width: i32) {
        let span = (width / STEP) as usize;
        let mut reverse = false;
        let mut next = 0;
        for x in 0..COLS {
            let edge = (x..CELLS).step_by(COLS).any(|i| {
                self.reachable[i]
                    && (x + 1 == COLS || !self.reachable[i + 1] || x == 0 || !self.reachable[i - 1])
            });
            if x < next && !edge {
                continue;
            }
            let mut lane: Vec<_> = (x..CELLS)
                .step_by(COLS)
                .filter(|&i| self.reachable[i])
                .collect();
            if lane.is_empty() {
                continue;
            }
            if reverse {
                lane.reverse()
            }
            for i in lane {
                if !self.walk(i) {
                    return;
                }
            }
            next = x + span;
            reverse = !reverse;
        }
    }
    fn contours(&mut self, width: i32) {
        // Distance from obstacles ranks successive inward wall-following contours.
        let mut depth = vec![NEVER; CELLS];
        for (i, d) in depth.iter_mut().enumerate() {
            if self.reachable[i] && adjacent(i).any(|j| !self.reachable[j]) {
                *d = 0;
                self.queue.push_back(i)
            }
        }
        while let Some(i) = self.queue.pop_front() {
            for n in adjacent(i) {
                if self.reachable[n] && depth[n] == NEVER {
                    depth[n] = depth[i] + 1;
                    self.queue.push_back(n)
                }
            }
        }
        let span = (width / STEP) as usize;
        let mut targets: Vec<_> = (0..CELLS)
            .filter(|&i| depth[i] != NEVER && depth[i].is_multiple_of(span))
            .collect();
        targets.sort_by_key(|&i| depth[i]);
        for mut i in targets {
            while depth[i] != NEVER {
                let level = depth[i];
                depth[i] = NEVER;
                if !self.walk(i) {
                    return;
                }
                let Some(next) = adjacent(i).find(|&j| depth[j] == level) else {
                    break;
                };
                i = next;
            }
        }
    }
    fn bounce(&mut self) {
        let mut seed = 9173u32;
        let mut delta = 1;
        for _ in 0..self.reachable.iter().filter(|&&v| v).count() / 3 + 1 {
            let i = *self.path.last().unwrap();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut options: Vec<_> = adjacent(i).filter(|&j| self.reachable[j]).collect();
            if options.is_empty() {
                break;
            }
            if options.len() > 1 {
                options.retain(|&n| n != i.wrapping_sub(delta))
            }
            let straight = i.wrapping_add(delta);
            let n = if !seed.is_multiple_of(31) && options.contains(&straight) {
                straight
            } else {
                options[(seed >> 8) as usize % options.len()]
            };
            delta = n.wrapping_sub(i);
            self.path.push(n);
        }
    }
}
