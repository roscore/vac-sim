//! Local, deterministic floor model. All distances in millimetres.
#[cfg(target_arch = "wasm32")]
mod browser;
mod simulation;
#[cfg(test)]
mod tests;
use serde::{Deserialize, Serialize};
pub use simulation::*;

pub const LIMIT: (i32, i32) = (12000, 9000);
pub const MAX_ITEMS: usize = 80;
pub const MAX_BYTES: usize = 65536;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Room,
    Wall,
    Sofa,
    Bed,
    Table,
    Chair,
    Tv,
    Threshold,
    Rug,
    Cable,
    NoGo,
    Plant,
}
use Kind::*;
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Room => "방",
            Wall => "벽",
            Sofa => "소파",
            Bed => "침대",
            Table => "식탁",
            Chair => "의자",
            Tv => "TV장",
            Threshold => "문턱",
            Rug => "러그",
            Cable => "전선",
            NoGo => "금지 구역",
            Plant => "화분",
        }
    }
    pub fn furniture(self) -> bool {
        matches!(self, Sofa | Bed | Table | Chair | Tv)
    }
    pub fn raised(self) -> bool {
        matches!(self, Threshold | Rug)
    }
    pub fn size(self) -> (i32, i32, i32) {
        match self {
            Room => (2500, 2000, 0),
            Wall => (1500, 100, 0),
            Sofa => (2300, 900, 75),
            Bed => (1600, 2100, 120),
            Table => (1350, 800, 650),
            Chair => (450, 450, 390),
            Tv => (1800, 450, 60),
            Threshold => (900, 100, 15),
            Rug => (2600, 1750, 8),
            Cable => (750, 200, 0),
            NoGo => (800, 700, 0),
            Plant => (450, 450, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub mm: i32,
    pub turn: u8,
}
impl Item {
    pub fn new(kind: Kind, x: i32, y: i32) -> Self {
        let (w, h, mm) = kind.size();
        Self {
            kind,
            x,
            y,
            w,
            h,
            mm,
            turn: 0,
        }
    }
    pub fn rect(kind: Kind, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            ..Self::new(kind, x, y)
        }
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn rotate(&mut self) {
        self.x += (self.w - self.h) / 2;
        self.y += (self.h - self.w) / 2;
        std::mem::swap(&mut self.w, &mut self.h);
        self.turn = (self.turn + 1) % 4;
        self.fit()
    }
    pub fn fit(&mut self) {
        self.w = self.w.clamp(50, LIMIT.0);
        self.h = self.h.clamp(50, LIMIT.1);
        self.x = self.x.clamp(0, LIMIT.0 - self.w);
        self.y = self.y.clamp(0, LIMIT.1 - self.h);
    }
    fn excluded(self) -> bool {
        matches!(self.kind, Wall | Cable | NoGo | Plant) || (self.kind.furniture() && self.mm == 0)
    }
    pub fn blocks(self, r: Robot) -> bool {
        self.excluded()
            || (self.kind.furniture() && self.mm < r.height)
            || (self.kind.raised() && self.mm > r.climb)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub items: Vec<Item>,
}
impl Plan {
    /// Exposed segments of the room union as [x, y, width, height].
    /// Shared edges are open unless an explicit wall closes them.
    pub(crate) fn boundary(&self) -> Vec<[i32; 4]> {
        let rooms: Vec<_> = self.items.iter().filter(|o| o.kind == Room).collect();
        let mut edges = Vec::new();
        for horizontal in [false, true] {
            let axes = |o: &Item| {
                if horizontal {
                    (o.x, o.x + o.w, o.y, o.y + o.h)
                } else {
                    (o.y, o.y + o.h, o.x, o.x + o.w)
                }
            };
            for room in &rooms {
                let (start, end, lo, hi) = axes(room);
                for (edge, probe) in [(lo, lo - 1), (hi, hi)] {
                    let mut intervals = vec![(start, end)];
                    for other in &rooms {
                        let (from, to, a, b) = axes(other);
                        if probe < a || probe >= b {
                            continue;
                        }
                        intervals = intervals
                            .into_iter()
                            .flat_map(|(l, r)| [(l, r.min(from)), (l.max(to), r)])
                            .filter(|(l, r)| l < r)
                            .collect();
                    }
                    for (l, r) in intervals {
                        edges.push(if horizontal {
                            [l, edge, r - l, 0]
                        } else {
                            [edge, l, 0, r - l]
                        });
                    }
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        edges
    }
    pub fn sample() -> Self {
        use Item as I;
        Self {
            items: vec![
                I::rect(Room, 0, 0, 5000, 5700),
                I::rect(Room, 5000, 0, 3500, 3250),
                I::rect(Room, 5000, 3250, 3500, 2450),
                I::rect(Wall, 4950, 0, 100, 1900),
                I::rect(Wall, 4950, 2900, 100, 1200),
                I::rect(Wall, 4950, 5100, 100, 600),
                I::rect(Wall, 5050, 3200, 3450, 100),
                I::rect(Threshold, 4950, 1900, 100, 1000),
                I::rect(Threshold, 4950, 4100, 100, 1000),
                I::rect(Rug, 950, 1550, 2900, 2050),
                I::new(Sofa, 1150, 400),
                I::new(Plant, 3950, 600),
                Item {
                    turn: 2,
                    ..I::new(Tv, 1450, 5150)
                },
                I::new(Bed, 6400, 300),
                I::new(Plant, 5450, 350),
                I::new(Table, 6250, 4100),
                I::new(Chair, 6400, 3575),
                I::new(Chair, 7000, 3575),
                Item {
                    turn: 2,
                    ..I::new(Chair, 6400, 4975)
                },
                Item {
                    turn: 2,
                    ..I::new(Chair, 7000, 4975)
                },
                I::new(NoGo, 250, 4400),
                I::new(Cable, 350, 4650),
            ],
        }
    }
    pub fn validate(&self) -> bool {
        self.items.len() <= MAX_ITEMS
            && self.items.iter().any(|i| i.kind == Room)
            && self.items.iter().all(|i| {
                (50..=LIMIT.0).contains(&i.w)
                    && (50..=LIMIT.1).contains(&i.h)
                    && (0..=LIMIT.0 - i.w).contains(&i.x)
                    && (0..=LIMIT.1 - i.h).contains(&i.y)
                    && (0..=1000).contains(&i.mm)
                    && i.turn < 4
            })
    }
    pub fn from_json(data: &str) -> Option<Self> {
        if data.len() > MAX_BYTES {
            return None;
        }
        serde_json::from_str::<Self>(data)
            .ok()
            .filter(Self::validate)
    }
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Zigzag,
    WallFollow,
    Random,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Robot {
    pub diameter: i32,
    pub height: i32,
    pub climb: i32,
    pub width: i32,
    pub d_shape: bool,
}
impl Robot {
    pub const PRESETS: [Self; 3] = [
        Self {
            diameter: 350,
            height: 95,
            climb: 20,
            width: 330,
            d_shape: false,
        },
        Self {
            diameter: 340,
            height: 90,
            climb: 18,
            width: 340,
            d_shape: true,
        },
        Self {
            diameter: 280,
            height: 80,
            climb: 15,
            width: 270,
            d_shape: false,
        },
    ];
    pub const RANGES: [(i32, i32); 4] = [(150, 600), (40, 250), (0, 100), (100, 600)];
    pub fn from_inputs(values: [f64; 4], d_shape: bool) -> Option<Self> {
        if values
            .iter()
            .zip(Self::RANGES)
            .any(|(&v, (a, b))| !v.is_finite() || v < a as f64 || v > b as f64)
        {
            return None;
        }
        let [diameter, height, climb, width] = values.map(|v| v.round() as i32);
        Some(Self {
            diameter,
            height,
            climb,
            width,
            d_shape,
        })
    }
    pub fn values(self) -> [i32; 4] {
        [self.diameter, self.height, self.climb, self.width]
    }
}
