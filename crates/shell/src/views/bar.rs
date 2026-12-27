//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, Island};
use smooth_core::corner;
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// How wide the islands of an upright bar are; the pill is as wide as it is high elsewhere.
pub const V: f32 = 44.0;
const ICON: f32 = 26.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right, or from the top down. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    /// How far along it has got, and how much room there is across.
    x: f32,
    h: f32,
    down: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = self.part(self.x, w, 0.0);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    /// A stretch of it, with some space left on both sides.
    fn part(&self, from: f32, len: f32, side: f32) -> Rect {
        if self.down {
            rect(side, from, self.h - side * 2.0, len)
        } else {
            rect(from, side, len, self.h - side * 2.0)
        }
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    /// One space where things stand side by side, another where they stand below each other.
    fn space(&mut self, across: f32, down: f32) {
        self.x += if self.down { down } else { across };
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        if self.down {
            return self.add((size * 1.3).ceil(), |ui, r| ui.center(s, r.inset(0.0, -2.0), size, weight, col));
        }
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let down = down(st, ctx, i);
    let h = match i {
        Island::Pill if !down => pill_height(st),
        Island::Pill => PILL_H,
        _ if down => V,
        _ => H,
    };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, down };
    island(&mut f, st, ctx, i);
    if down {
        (h, f.x.ceil())
    } else {
        (f.x.ceil(), h)
    }
}
/// Whether an island is laid out from the top down. What the pill shows for a moment and has to be
/// read lies on its side and reaches into the screen.
fn down(st: &State, ctx: Ctx, i: Island) -> bool {
    ctx.dock.upright() && !(i == Island::Pill && matches!(st.pill(), Pill::Toast | Pill::Shot | Pill::Code) || i == Island::Pill && st.tells_track())
}
fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, a) = (ui.st, ui.ctx, ui.c, ui.p.area());
    let down = down(st, ctx, i);
    let h = if down { a.w } else { a.h };
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let s = ui.spot(a, &whole.0, h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && (down || st.cfg.ai.detail == Detail::Rings)).then(|| s.detail.clone());
        if i == Island::Pill && down {
            s.tip = unsaid(st);
        }
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, down }, st, ctx, i);
}

/// What the pill of an upright bar has no room for: said when it is pointed at.
fn unsaid(st: &State) -> Option<String> {
    match st.pill() {
        Pill::Media => st.track.as_ref().map(|t| if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) }),
        Pill::Next(i) => st.events.get(i).map(|e| e.title.clone()),
        Pill::Agents => match st.busy_agents()[..] {
            [a] => Some(a.title.clone()),
            _ => None,
        },
        Pill::Idle => Some(greeting(st)),
        _ => None,
    }
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => [Some(percent(s.cpu)), s.celsius.map(warmth), s.clock.map(clock)].into_iter().flatten().collect::<Vec<_>>().join(", "),
        Island::Gpu => s.gpu.as_ref().map_or(String::new(), |g| format!("{}, {}, {}", percent(g.load), warmth(g.celsius), clock(g.clock))),
        Island::Disk => s.disks.first().map_or(String::new(), |d| format!("{}: {} {}", d.letter, bytes(d.free), tr("free"))),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(if st.home_in_corner() { What::Music } else { What::Home })),
            // The middle is for music; a timer or an event still leads to Home, by the clock.
            Pill::Idle if st.home_in_corner() => ("Nhạc".into(), Act::Toggle(What::Music)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Gpu | Island::Keyboard | Island::Speakers => Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i)))),
        Island::Status | Island::Apps => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
/// Always Celsius: that is what the makers of the parts write their limits in.
pub fn warmth(celsius: f32) -> String {
    format!("{celsius:.0}°")
}
pub fn clock(mhz: f32) -> String {
    if mhz < 1000.0 {
        return format!("{mhz:.0} MHz");
    }
    let s = format!("{:.2} GHz", mhz / 1000.0);
    if smooth_core::i18n::polish() {
        s.replace('.', ",")
    } else {
        s
    }
}
/// `high` is where a part starts to be warmer than it should be for long.
pub fn warmth_color(c: &Palette, celsius: f32, high: f32) -> Color {
    if celsius > high + 8.0 {
        c.bad
    } else if celsius > high {
        c.warn
    } else {
        c.accent
    }
}
/// What a processor and a graphics card may have under load.
pub const CPU_HIGH: f32 = 82.0;
pub const GPU_HIGH: f32 = 85.0;

/// The newest `n` numbers, with nothing before the first.
pub fn newest(q: &std::collections::VecDeque<f32>, n: usize, of: impl Fn(f32) -> f32) -> Vec<f32> {
    let have = q.len().min(n);
    std::iter::repeat_n(0.0, n - have).chain(q.iter().skip(q.len() - have).map(|v| of(*v))).collect()
}

pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

fn gauge(f: &mut Flow, v: f32, glyph: char, col: Color) {
    let line = load_color(&f.c, v);
    ring(f, v, glyph, col, line);
}
fn ring(f: &mut Flow, v: f32, glyph: char, col: Color, line: Color) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, line, c.track);
        ui.p.icon(glyph, r, 10.0, col);
    });
}
/// How full the ring of a speed is: from 10 KB/s to 100 MB/s, a quarter for ten times as much. As a
/// share of what the connection could do it would always look empty.
fn busy(speed: f64) -> f32 {
    ((speed.max(1.0) / 1e4).log10() / 4.0).clamp(0.0, 1.0) as f32
}
/// A number with its unit, below each other: `1.5 GB`.
fn stacked(f: &mut Flow, s: &str, mark: &str) {
    let c = f.c;
    let (number, unit) = s.split_once(' ').unwrap_or((s, ""));
    f.text(number, 12.5, 600, c.text);
    f.text(&format!("{mark}{unit}"), 10.5, 400, c.dim);
}
/// How busy a part is, the same for all of them. How warm it is stands in its panel; here only its
/// picture changes colour when it gets too warm.
fn meter(f: &mut Flow, v: Option<f32>, glyph: char, warm: Option<(f32, f32)>) {
    let c = f.c;
    let col = warm.filter(|(t, high)| t > high).map_or(c.dim, |(t, high)| warmth_color(&c, t, high));
    gauge(f, v.unwrap_or(0.0), glyph, col);
    f.space(8.0, 3.0);
    f.sized(&v.map_or("–".into(), percent), "88%", 13.0, 600, c.text);
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// One thing of the corner. `ears`: before it, who uses the microphone or the camera.
fn status(f: &mut Flow, st: &State, ctx: Ctx, name: &str, ears: bool) {
    let c = f.c;
    if ears && !st.in_use.microphone.is_empty() {
        f.icon(g::MIC, 13.0, c.warn);
        f.gap(7.0);
    }
    if ears && !st.in_use.camera.is_empty() {
        f.icon(g::CAMERA, 13.0, c.good);
        f.gap(7.0);
    }
    match (name, &st.weather, &st.battery) {
        ("weather", Some(w), _) => {
            f.text(sky_glyph(w.sky, w.day), 15.0, 400, c.text);
            f.space(5.0, 1.0);
            f.text(&degrees(st, w.temp), 13.0, 600, c.text);
        }
        (corner::BACKGROUND, ..) => {
            let away = match ctx.dock {
                Dock::Bottom => g::UP,
                Dock::Top => g::DOWN,
                Dock::Right => g::LEFT,
            };
            f.icon(away, 11.0, c.text)
        }
        ("network", ..) => f.icon(net_glyph(st), 17.0, if st.net.online { c.text } else { c.dim }),
        ("sound", ..) => f.icon(volume_glyph(st), 17.0, if st.sound.muted { c.dim } else { c.text }),
        ("battery", _, Some(b)) => {
            f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
            f.space(3.0, 0.0);
            f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
        }
        (corner::CLOCK, ..) => {
            let day = Date::of(st.now);
            if f.down {
                let time = st.clock(minutes(st.now));
                let (time, half) = time.split_once(' ').unwrap_or((&time, ""));
                f.text(weekday_short(day.weekday()), 11.0, 400, c.dim);
                f.text(&day.d.to_string(), 11.0, 400, c.dim);
                f.gap(4.0);
                f.text(time, 13.0, 600, c.text);
                if !half.is_empty() {
                    f.text(half, 10.5, 400, c.dim);
                }
                return;
            }
            f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
            f.gap(7.0);
            f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
        }
        _ => {
            if let Some(i) = st.tray_at(name) {
                // Pictures fill their box, the glyphs beside them do not.
                f.add(18.0, |ui, r| ui.picture(&IconRef::File(format!("tray:{i}")), r.center(16.0, 16.0)));
            }
        }
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Status => {
            f.gap(6.0);
            let row = st.corner();
            // Whoever listens or watches is told of before the first thing that is always there.
            let ears = row.iter().position(|n| matches!(*n, "network" | "sound" | "battery" | corner::CLOCK));
            for (k, n) in row.iter().enumerate() {
                let close = |o: Option<&&str>| if corner::is_icon(n) && o.is_some_and(|o| corner::is_icon(o)) { 4.0 } else { 9.0 };
                let (before, after) = (close(k.checked_sub(1).and_then(|k| row.get(k))), close(row.get(k + 1)));
                let from = f.x;
                if st.carried.as_deref() == Some(n) && f.ui.is_some() {
                    let mut m = Flow { ui: None, sh: f.sh, c, x: 0.0, h: f.h, down: f.down };
                    m.gap(before + after);
                    status(&mut m, st, ctx, n, ears == Some(k));
                    let r = f.part(from, m.x, if f.down { 4.0 } else { 5.0 });
                    if let Some(ui) = &mut f.ui {
                        ui.p.fill(r, 13.0, c.accent.alpha(0.3));
                    }
                }
                f.gap(before);
                status(f, st, ctx, n, ears == Some(k));
                f.gap(after);
                let r = f.part(from, f.x - from, 4.0);
                if let Some(ui) = &mut f.ui {
                    let i = st.tray_at(n);
                    let (label, detail, act) = match *n {
                        "weather" => (tr("Weather").into(), st.weather.as_ref().map_or(String::new(), |w| degrees(st, w.temp)), Act::Toggle(What::Weather)),
                        corner::BACKGROUND => (tr("In the background").into(), String::new(), Act::Toggle(What::Quick(Quick::Tray))),
                        "network" => (tr("Network").into(), if st.net.name.is_empty() { tr("Not connected").into() } else { st.net.name.clone() }, Act::Toggle(What::Quick(Quick::Main))),
                        "sound" => (tr("Volume").into(), percent(st.sound.volume), Act::Toggle(What::Quick(Quick::Main))),
                        "battery" => (tr("Power").into(), st.battery.as_ref().map_or(String::new(), |b| format!("{}%", b.percent)), Act::Toggle(What::Quick(Quick::Main))),
                        corner::CLOCK => (tr("Home").into(), smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now)), Act::Toggle(What::Home)),
                        _ => (i.map_or(String::new(), |i| super::quick::tray_tip(&st.tray[i])), String::new(), i.map_or(Act::None, Act::Tray)),
                    };
                    let s = ui.spot(r, &label, 16.0, act);
                    s.alt = i.map_or(Act::Open(What::Menu(Menu::Bar)), Act::TrayMenu);
                    s.tip = (i.is_some() || *n == corner::BACKGROUND).then_some(label);
                    s.detail = detail;
                    s.drag = Some(n.to_string());
                }
            }
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.space(10.0, 9.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            meter(f, Some(v), g::MEMORY, None);
        }
        Island::Cpu => meter(f, Some(st.stats.cpu), g::CPU, st.stats.celsius.map(|t| (t, CPU_HIGH))),
        Island::Gpu => {
            let card = st.stats.gpu.as_ref();
            meter(f, card.map(|g| g.load), g::GPU, card.map(|g| (g.celsius, GPU_HIGH)));
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, v, g::DISK, c.dim);
            f.space(8.0, 3.0);
            if f.down {
                stacked(f, &bytes(d.free), "");
            } else {
                f.text(&bytes(d.free), 13.0, 600, c.text);
                f.gap(5.0);
                f.text(tr("free"), 12.5, 400, c.dim);
            }
        }
        Island::Network => {
            // One number, of the way that has more to do; both are in the panel.
            let (arrow, v) = if st.stats.up > st.stats.down { ("↑", st.stats.up) } else { ("↓", st.stats.down) };
            ring(f, busy(v), g::GLOBE, c.dim, c.accent);
            f.space(8.0, 3.0);
            if f.down {
                stacked(f, &speed(v), arrow);
                f.gap(9.0);
                return;
            }
            // As wide for a small number as for a large one, with the arrow right behind it.
            let (text, wide) = (speed(v), |s: &str, size, weight| f.sh.measure(s, size, weight, None).0.ceil() + 1.0);
            let (w, tip) = (wide(&text, 13.0, 600), wide("↓", 12.5, 400));
            f.add(w.max(wide("888 KB/s", 13.0, 600)) + 4.0 + tip, |ui, r| {
                ui.text(&text, rect(r.x, r.y, w, r.h), 13.0, 600, c.text);
                ui.text(arrow, rect(r.x + w + 4.0, r.y, tip, r.h), 12.5, 400, c.dim);
            });
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.space(7.0, 3.0);
                if cfg.detail == Detail::Names && !f.down {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.space(0.0, 5.0);
                f.icon(g::BOLT, 14.0, c.dim);
                f.space(7.0, 5.0);
                if !f.down {
                    f.text(tr("AI limits"), 12.5, 400, c.dim);
                }
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.space(8.0, 3.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            if !f.down {
                f.gap(5.0);
                f.text(tr("today"), 12.5, 400, c.dim);
            }
            f.space(9.0, 6.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.space(5.0, 2.0);
            let time = span(st.screen.total(day));
            if f.down {
                time.split(' ').for_each(|t| f.text(t, 12.5, 600, c.text));
            } else {
                f.text(&time, 13.0, 600, c.text);
            }
        }
        Island::Wallpaper => {
            f.x = 5.0;
            let down = f.down;
            f.add(74.0, |ui, r| {
                let r = if down { r.inset(5.0, 0.0) } else { r.inset(0.0, 5.0) };
                let q = r.w.min(r.h) / 2.0;
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, q, 1.0),
                    None => ui.p.fill(r, q, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        Island::Keyboard | Island::Speakers => {
            f.space(3.0, 2.0);
            f.icon(if i == Island::Keyboard { g::KEYBOARD } else { g::SPEAKER }, 17.0, c.text);
            f.space(-1.0, 2.0);
        }
        _ => {}
    }
    f.space(14.0, 9.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(ICON, ICON), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let n = st.tasks.len().min(ctx.apps);
    for t in &st.tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            // The dot is on the side of the edge, and the picture makes a little room for it.
            let down = ctx.dock.upright();
            let (dx, dy) = ctx.dock.inward(1.0);
            let icon = r.center(ICON, ICON).offset(dx, if down { dy } else { -1.0 });
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: if down { rect(r.right() - 6.0, r.cy() - w / 2.0, 3.4, w) } else { rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4) }, draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < st.tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = st.tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The pill on an upright bar. It is too narrow for words: they come when it is pointed at, and the
/// name of a new track lies on its side for a moment.
fn pill_down(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(18.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let col = if a.phase.waits() { c.warn } else { c.text };
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(2.0);
            f.text(&list.len().to_string(), 14.0, 600, col);
            f.gap(11.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(12.0);
            f.add(20.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(15.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(4.0);
            let time = countdown(left.ceil() as i64);
            f.text(&time, if time.len() > 5 { 10.5 } else { 12.5 }, 600, c.text);
            f.gap(4.0);
            f.add(30.0, |ui, r| {
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r.center(30.0, 30.0), gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(14.0);
            f.text(&percent(v), 12.5, 600, c.text);
            f.gap(9.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.cx() - 3.0, r.y, 6.0, r.h);
                let full = (b.h * v).max(if v > 0.0 { 6.0 } else { 0.0 });
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.bottom() - full, b.w, full), 3.0, c.accent);
            });
            f.gap(10.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(14.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(15.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(4.0);
            if min > 0 {
                f.text(&min.to_string(), 13.0, 600, c.text);
                f.text("min", 11.0, 400, c.dim);
            } else {
                f.text(tr("now"), 11.0, 600, c.text);
            }
            f.gap(13.0);
        }
        // These lie on their side.
        Pill::Toast | Pill::Shot | Pill::Code => {}
    }
}

fn pill(f: &mut Flow, st: &State) {
    if f.down {
        return pill_down(f, st);
    }
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
