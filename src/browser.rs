use super::*;
use std::cell::RefCell;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{
    Document, Element, Event, HtmlAnchorElement, HtmlInputElement, HtmlSelectElement, PointerEvent,
    WheelEvent, js_sys, window as get_window,
};
mod render;
use render::{Renderer, View};

fn window() -> web_sys::Window {
    get_window().unwrap()
}
fn doc() -> Document {
    window().document().unwrap()
}
fn el(id: &str) -> Element {
    doc().get_element_by_id(id).unwrap()
}
fn input(id: &str) -> HtmlInputElement {
    el(id).unchecked_into()
}
fn select(id: &str) -> HtmlSelectElement {
    el(id).unchecked_into()
}
fn text(id: &str, s: &str) {
    el(id).set_text_content(Some(s))
}
fn attr(id: &str, key: &str, v: &str) {
    el(id).set_attribute(key, v).unwrap()
}
fn pressed(id: &str, on: bool) {
    attr(id, "aria-pressed", if on { "true" } else { "false" })
}
fn hide(id: &str, on: bool) {
    if on {
        attr(id, "hidden", "")
    } else {
        el(id).remove_attribute("hidden").unwrap()
    }
}
fn clock(sec: f64) -> String {
    let s = sec as usize;
    format!("{:02}:{:02}", s / 60, s % 60)
}
fn now() -> f64 {
    js_sys::Date::now()
}
const FIELDS: [&str; 4] = ["diameter", "height", "climb", "width"];
const PROPS: [&str; 5] = ["x", "y", "w", "h", "mm"];
const PALETTE: [Kind; 12] = [
    Room, Wall, Threshold, Rug, Sofa, Bed, Table, Chair, Tv, Plant, Cable, NoGo,
];
const MODES: [Mode; 3] = [Mode::Zigzag, Mode::WallFollow, Mode::Random];
struct Drag {
    pointer: i32,
    x: f32,
    y: f32,
    angle: f32,
    tilt: f32,
    initial: Item,
}
struct App {
    renderer: Renderer,
    view: View,
    plan: Plan,
    sim: Simulation,
    robot: Robot,
    mode: Mode,
    preset: usize,
    pin: Option<(f64, usize)>,
    playing: bool,
    speed: f64,
    elapsed: f64,
    editing: bool,
    selected: usize,
    drag: Option<Drag>,
    dirty: bool,
    last: f64,
    notice_until: f64,
}
impl App {
    fn new() -> Self {
        let plan = Plan::sample();
        let robot = Robot::PRESETS[0];
        let mode = Mode::Zigzag;
        let sim = Simulation::run(&plan, robot, mode).unwrap();
        let renderer = Renderer::new();
        let top = renderer.fallback();
        if top {
            attr("perspective", "disabled", "");
            text("top", "2D 캔버스");
            text("hint", "2D 캔버스 · WebGL2 미지원")
        }
        let elapsed = sim.seconds() * 0.32;
        Self {
            renderer,
            view: View {
                top,
                ..View::default()
            },
            plan,
            robot,
            mode,
            sim,
            elapsed,
            preset: 0,
            pin: None,
            playing: true,
            speed: 20.,
            editing: false,
            selected: 0,
            drag: None,
            dirty: true,
            last: now(),
            notice_until: 0.,
        }
    }
    fn frame(&self) -> usize {
        ((self.elapsed * 4.) as usize).min(self.sim.path.len().saturating_sub(1))
    }
    fn minutes(&self) -> usize {
        (self.sim.seconds() / 60.).ceil() as usize
    }
    fn notice(&mut self, s: &str) {
        text("notice", s);
        hide("notice", false);
        self.notice_until = now() + 2800.
    }
    fn recalc(&mut self) {
        self.sim = Simulation::run(&self.plan, self.robot, self.mode).unwrap();
        self.elapsed = 0.;
        if self.sim.path.is_empty() {
            self.playing = false
        }
        self.refresh()
    }
    fn refresh(&mut self) {
        self.dirty = true;
        for (id, v) in FIELDS.into_iter().zip(self.robot.values()) {
            input(id).set_value_as_number(v as f64)
        }
        for (i, mode) in MODES.iter().enumerate() {
            pressed(&format!("p{i}"), i == self.preset);
            pressed(&format!("m{i}"), *mode == self.mode);
        }
        let report = &self.sim.report;
        let (label, class) = match report.verdict {
            Verdict::Good => ("잘 청소돼요", "good"),
            Verdict::Missed => ("일부 미청소", "missed"),
            Verdict::Blocked => ("진입 불가", "blocked"),
        };
        text("verdict", label);
        attr("verdict", "class", class);
        text("reason", &report.reason);
        text("remedy", &report.remedy);
        text("coverage", &format!("{:.1}", self.sim.coverage()));
        attr(
            "arc",
            "stroke-dasharray",
            &format!("{} 100", self.sim.coverage()),
        );
        text("eta", &format!("{}분", self.minutes()));
        text("duration", &clock(self.sim.seconds()));
        text("area", &format!("{:.1} m²", self.sim.area as f64 * 0.0025));
        text(
            "title",
            if self.plan == Plan::sample() {
                "샘플 아파트"
            } else {
                "내 평면도"
            },
        );
        hide("comparison", self.pin.is_none());
        pressed("pinButton", self.pin.is_some());
        if let Some((coverage, time)) = self.pin {
            text("pinText", "고정 해제");
            text(
                "comparison",
                &format!(
                    "A  {coverage:.1}% · {time}분\n현재  {:.1}% · {}분",
                    self.sim.coverage(),
                    self.minutes()
                ),
            )
        } else {
            text("pinText", "A로 고정")
        }
        hide("settings", self.editing);
        hide("editor", !self.editing);
        pressed("edit", self.editing);
        text(
            "editText",
            if self.editing {
                "편집 완료"
            } else {
                "평면도 편집"
            },
        );
        pressed("top", self.view.top);
        pressed("perspective", !self.view.top);
        if self.editing {
            let options: String = self
                .plan
                .items
                .iter()
                .enumerate()
                .map(|(n, o)| {
                    format!(
                        "<option value='{n}'>{:02} · {}</option>",
                        n + 1,
                        o.kind.label()
                    )
                })
                .collect();
            el("selected").set_inner_html(&options);
            self.properties();
        }
        if !self.renderer.fallback() {
            text(
                "hint",
                if self.editing {
                    "대상을 드래그해 이동"
                } else if self.view.top {
                    "위에서 보기 · 휠로 확대"
                } else {
                    "드래그로 회전 · 휠로 확대"
                },
            );
        }
        self.controls()
    }
    fn properties(&self) {
        let o = self.plan.items[self.selected];
        select("selected").set_selected_index(self.selected as i32);
        for (id, v) in PROPS.into_iter().zip([o.x, o.y, o.w, o.h, o.mm]) {
            input(id).set_value_as_number(v as f64)
        }
        hide("mmLabel", !(o.kind.furniture() || o.kind.raised()));
        text(
            "mmText",
            if o.kind.furniture() {
                "하부 높이"
            } else {
                "높이"
            },
        );
    }
    fn controls(&self) {
        let (icon, label, status) = if self.playing {
            ("pause", "일시 정지", "청소 중")
        } else {
            (
                "play",
                "재생",
                if self.editing {
                    "선택 후 드래그"
                } else if self.sim.path.is_empty() {
                    "진입 불가"
                } else if self.elapsed >= self.sim.seconds() {
                    "청소 완료"
                } else {
                    "일시 정지"
                },
            )
        };
        el("playIcon").set_inner_html(&format!("<use href='#{icon}'/>"));
        attr("playButton", "aria-label", label);
        text("playing", status);
        self.update_time()
    }
    fn update_time(&self) {
        text("elapsed", &clock(self.elapsed));
        input("timeline").set_value_as_number(self.elapsed / self.sim.seconds().max(0.25) * 1000.);
    }
    fn tick(&mut self) {
        let t = now();
        if self.notice_until != 0. && t > self.notice_until {
            hide("notice", true);
            self.notice_until = 0.
        }
        if self.playing {
            self.elapsed += ((t - self.last) / 1000.).clamp(0., 0.2) * self.speed;
            if self.elapsed >= self.sim.seconds() {
                self.elapsed = self.sim.seconds();
                self.playing = false;
                self.controls()
            }
            self.update_time();
            self.dirty = true;
        }
        self.last = t;
        if self.dirty {
            if self.drag.is_none() {
                let c = &self.renderer.canvas;
                self.view.frame(
                    &self.plan,
                    c.client_width() as f32,
                    c.client_height() as f32,
                );
            }
            self.renderer.draw(self);
            self.dirty = false;
        }
    }
    fn edit(&mut self, on: bool) {
        self.editing = on;
        self.playing = false;
        self.drag = None;
        self.view = View {
            top: on || self.renderer.fallback(),
            ..View::default()
        };
        self.refresh()
    }
    fn replace(&mut self, p: Plan) {
        self.plan = p;
        self.selected = 0;
        self.pin = None;
        self.playing = false;
        self.drag = None;
        self.view.zoom = 1.;
        self.recalc()
    }
    fn click(&mut self, id: &str) {
        match id {
            "export" => {
                if export(&self.plan).is_err() {
                    self.notice("평면도를 저장하지 못했어요.")
                }
                return;
            }
            "load" => {
                input("file").click();
                return;
            }
            "edit" => {
                self.edit(!self.editing);
                return;
            }
            "playButton" => {
                if self.editing {
                    self.edit(false)
                }
                if self.sim.path.is_empty() {
                    self.notice("로봇을 놓을 공간이 없어요.");
                    return;
                }
                if self.elapsed >= self.sim.seconds() {
                    self.elapsed = 0.
                }
                self.playing = !self.playing;
                self.controls();
                return;
            }
            "restart" => {
                self.playing = false;
                self.elapsed = 0.;
                self.controls();
                self.dirty = true;
                return;
            }
            "pinButton" => {
                self.pin = if self.pin.is_some() {
                    None
                } else {
                    Some((self.sim.coverage(), self.minutes()))
                }
            }
            "perspective" => {
                if self.editing {
                    self.edit(false)
                }
                self.view.top = self.renderer.fallback()
            }
            "top" => self.view.top = true,
            "plus" => {
                self.zoom(1.18);
                return;
            }
            "minus" => {
                self.zoom(1. / 1.18);
                return;
            }
            "fitView" => {
                self.view = View {
                    top: self.editing || self.renderer.fallback(),
                    ..View::default()
                }
            }
            "sample" => {
                self.replace(Plan::sample());
                return;
            }
            "remove" => {
                if self.plan.items[self.selected].kind == Room
                    && self.plan.items.iter().filter(|i| i.kind == Room).count() == 1
                {
                    self.notice("방이 하나 이상 필요해요.");
                    return;
                }
                self.plan.items.remove(self.selected);
                self.selected = self.selected.min(self.plan.items.len() - 1);
                self.recalc();
                return;
            }
            "rotate" => {
                self.plan.items[self.selected].rotate();
                self.recalc();
                return;
            }
            "p0" | "p1" | "p2" => {
                self.preset = id.as_bytes()[1] as usize - 48;
                self.robot = Robot::PRESETS[self.preset];
                self.recalc();
                return;
            }
            "m0" | "m1" | "m2" => {
                self.mode = MODES[id.as_bytes()[1] as usize - 48];
                self.recalc();
                return;
            }
            _ => {
                if let Some(kind) = id
                    .strip_prefix("add")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| PALETTE.get(n))
                {
                    if self.plan.items.len() == MAX_ITEMS {
                        self.notice("최대 80개까지 배치할 수 있어요.");
                        return;
                    }
                    let mut o = Item::new(*kind, 0, 0);
                    o.x = (self.view.center[0] as i32 - o.w / 2) / 50 * 50;
                    o.y = (self.view.center[1] as i32 - o.h / 2) / 50 * 50;
                    o.fit();
                    self.selected = self.plan.items.len();
                    self.plan.items.push(o);
                    self.recalc();
                }
                return;
            }
        }
        self.refresh()
    }
    fn zoom(&mut self, f: f32) {
        self.view.zoom = (self.view.zoom * f).clamp(0.55, 2.8);
        self.dirty = true
    }
    fn change(&mut self, id: &str) {
        if FIELDS.contains(&id) {
            if let Some(r) = Robot::from_inputs(
                FIELDS.map(|key| input(key).value_as_number()),
                self.robot.d_shape,
            ) {
                self.robot = r;
                self.recalc()
            } else {
                self.notice("입력 범위를 확인하세요.");
                self.refresh()
            }
        } else if PROPS.contains(&id) {
            let v = input(id).value_as_number();
            if !v.is_finite() || !input(id).check_validity() {
                self.notice("입력 범위를 확인하세요.");
                self.properties();
                return;
            }
            let o = &mut self.plan.items[self.selected];
            let f = match id {
                "x" => &mut o.x,
                "y" => &mut o.y,
                "w" => &mut o.w,
                "h" => &mut o.h,
                _ => &mut o.mm,
            };
            *f = v.round() as i32;
            o.fit();
            self.recalc()
        } else if id == "selected" {
            self.selected = select(id).selected_index() as usize;
            self.properties();
            self.dirty = true
        } else if id == "speed" {
            self.speed = select(id).value().parse().unwrap_or(20.)
        } else if id == "file" && import().is_err() {
            self.notice("64 KB 이하의 평면도 JSON을 선택하세요.")
        }
    }
    fn pointer(&mut self, e: PointerEvent) {
        let x = e.client_x() as f32;
        let y = e.client_y() as f32;
        let pointer = e.pointer_id();
        if e.type_() == "pointerdown" {
            if self.drag.is_some() {
                return;
            }
            if self.editing {
                let rect = self.renderer.canvas.get_bounding_client_rect();
                let px = self.view.center[0]
                    + (x - rect.x() as f32 - rect.width() as f32 / 2.) / self.view.scale;
                let py = self.view.center[1]
                    + (y - rect.y() as f32 - rect.height() as f32 / 2.) / self.view.scale;
                let items = &self.plan.items;
                let hit = |o: &Item| o.contains(px as i32, py as i32);
                let Some(i) = items
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| hit(o))
                    .max_by_key(|(i, o)| {
                        if *i == self.selected && o.kind != Room {
                            4
                        } else if o.kind == Room {
                            0
                        } else if o.kind == Rug {
                            1
                        } else {
                            2
                        }
                    })
                    .map(|(i, _)| i)
                else {
                    return;
                };
                self.selected = i;
                self.properties();
                self.dirty = true;
            } else if self.view.top {
                return;
            }
            let _ = self.renderer.canvas.set_pointer_capture(pointer);
            self.drag = Some(Drag {
                pointer,
                x,
                y,
                angle: self.view.angle,
                tilt: self.view.tilt,
                initial: self.plan.items[self.selected],
            });
        } else if let Some(d) = &self.drag
            && pointer == d.pointer
        {
            if e.type_() == "pointermove" {
                if self.editing {
                    let o = &mut self.plan.items[self.selected];
                    let snap = |z: f32| (z / self.view.scale / 50.).round() as i32 * 50;
                    o.x = d.initial.x + snap(x - d.x);
                    o.y = d.initial.y + snap(y - d.y);
                    o.fit();
                    self.properties()
                } else {
                    self.view.angle = d.angle + (x - d.x) * 0.008;
                    self.view.tilt = (d.tilt + (y - d.y) * 0.007).clamp(0.25, 1.52);
                }
            } else {
                self.drag = None;
                if self.editing {
                    self.recalc()
                }
            }
            self.dirty = true;
        }
    }
}
fn export(p: &Plan) -> Result<(), JsValue> {
    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(&p.to_json().map_err(|_| JsValue::NULL)?));
    let blob = web_sys::Blob::new_with_str_sequence(&parts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = doc().create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download("vac-sim.json");
    link.click();
    web_sys::Url::revoke_object_url(&url)
}
fn import() -> Result<(), JsValue> {
    let picker = input("file");
    let file = picker
        .files()
        .and_then(|f| f.item(0))
        .ok_or(JsValue::NULL)?;
    picker.set_value("");
    if file.size() > MAX_BYTES as f64 {
        return Err(JsValue::NULL);
    }
    let reader = web_sys::FileReader::new()?;
    let handle = reader.clone();
    let done = Closure::once_into_js(move || {
        let p = handle
            .result()
            .ok()
            .and_then(|v| v.as_string())
            .and_then(|s| Plan::from_json(&s));
        with_app(|a| {
            if let Some(p) = p {
                a.replace(p);
                a.notice("평면도를 불러왔어요.")
            } else {
                a.notice("올바른 평면도 JSON이 아닙니다.")
            }
        })
    });
    reader.set_onloadend(Some(done.unchecked_ref()));
    reader.read_as_text(&file)
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)}}
fn with_app(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(|a| f(a.as_mut().unwrap()))
}
// A click on the import button dispatches a second click on the file input.
// Keep the event trampoline reentrant and borrow state only for button targets.
fn listen(target: &web_sys::EventTarget, name: &str, f: impl Fn(Event) + 'static) {
    let cb = Closure::wrap(Box::new(f) as Box<dyn Fn(Event)>);
    target
        .add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())
        .unwrap();
    cb.forget()
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let palette: String = PALETTE
        .iter()
        .enumerate()
        .map(|(i, k)| format!("<button id='add{i}'>{}</button>", k.label()))
        .collect();
    el("palette").set_inner_html(&palette);
    APP.with_borrow_mut(|a| *a = Some(App::new()));
    with_app(|a| {
        a.refresh();
        a.tick()
    });
    listen(&doc(), "click", |e| {
        if let Some(button) = e
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("button").ok().flatten())
        {
            with_app(|a| a.click(&button.id()))
        }
    });
    listen(&doc(), "change", |e| {
        let target: Element = e.target().unwrap().unchecked_into();
        with_app(|a| a.change(&target.id()))
    });
    listen(&el("timeline"), "input", |_| {
        with_app(|a| {
            let fraction = input("timeline").value_as_number() / 1000.;
            if a.editing {
                a.edit(false)
            }
            a.elapsed = fraction * a.sim.seconds();
            a.dirty = true;
            a.controls()
        })
    });
    listen(&window(), "resize", |_| with_app(|a| a.dirty = true));
    for event in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        listen(&el("scene"), event, |e| {
            with_app(|a| a.pointer(e.unchecked_into()))
        });
    }
    listen(&el("scene"), "wheel", |e| {
        e.prevent_default();
        let e: WheelEvent = e.unchecked_into();
        with_app(|a| a.zoom(if e.delta_y() < 0. { 1.1 } else { 1. / 1.1 }))
    });
    let tick = Closure::wrap(Box::new(|| with_app(App::tick)) as Box<dyn FnMut()>);
    window().set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        40,
    )?;
    tick.forget();
    Ok(())
}
