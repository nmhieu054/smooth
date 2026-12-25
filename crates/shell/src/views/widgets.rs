//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{span, Date, DAY};
use smooth_core::i18n::{capital, plural, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::gpu::Engine;
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
/// A card with a number and its chart.
const TRACE: f32 = 92.0;
const FACT: f32 = 28.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let n = windows(st, id).len().max(1);
            let cols = n.min(4) as f32;
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory => (340.0, PAD * 2.0 + 30.0 + 92.0 + TRACE + 12.0 + 34.0 + TOP as f32 * 38.0),
            Island::Cpu => (340.0, (PAD * 2.0 + 30.0 + 92.0 + TRACE + 12.0 + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Gpu => (340.0, if st.stats.gpu.is_some() { PAD * 2.0 + 30.0 + 92.0 + TRACE + 12.0 + 56.0 } else { 150.0 }),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 92.0 + TRACE + 12.0 + 28.0 + connection(st).len() as f32 * FACT),
            Island::Disk => (340.0, (PAD * 2.0 + 30.0 + 92.0 + TRACE + 12.0 + 28.0 + st.stats.disks.len().max(1) as f32 * 66.0 + 40.0).min(max)),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Keyboard | Island::Speakers => {
                let s = super::desk::size(st, *i);
                (s.0, s.1.min(max))
            }
            Island::Apps => {
                let n = st.tasks.len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn windows<'s>(st: &'s State, id: &str) -> Vec<&'s Win> {
    st.wins.iter().filter(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect()
}
pub fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            load(ui, &mut a, v, tr("in use"), &st.past.memory);
            let two = a.cut_top(TRACE).columns(2, 10.0);
            a.cut_top(12.0);
            let part = |past, of: u64| newest(past, 60, |v| v / of.max(1) as f32);
            trace(ui, two[0], "Cached", &bytes(s.cached), "", &part(&st.past.cached, s.mem_total), c.accent);
            let full = s.committed as f32 / s.commit_limit.max(1) as f32;
            trace(ui, two[1], "Committed", &bytes(s.committed), &format!("max {}", bytes(s.commit_limit)), &part(&st.past.committed, s.commit_limit), load_color(&c, full));
            top(ui, a, true);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), &st.stats.cpu_name);
            load(ui, &mut a, st.stats.cpu, tr("in use"), &st.cpu);
            let two = a.cut_top(TRACE).columns(2, 10.0);
            a.cut_top(12.0);
            match st.stats.celsius {
                Some(t) => heat(ui, two[0], t, &st.past.celsius, st.past.hottest, CPU_HIGH),
                None => {
                    ui.card(two[0]);
                    let q = two[0].inset(12.0, 10.0);
                    ui.text("Temperature", rect(q.x, q.y, q.w, 16.0), 11.5, 400, c.dim);
                    for (n, line) in ["No reading yet.", "Start HWiNFO."].into_iter().enumerate() {
                        ui.text(line, rect(q.x, q.y + 26.0 + n as f32 * 17.0, q.w, 16.0), 11.5, 400, c.faint);
                    }
                }
            }
            speed_of(ui, two[1], st.stats.clock.unwrap_or(0.0), &st.past.clock, 0.0);
            top(ui, a, false);
        }
        Island::Gpu => {
            let name = super::settings::island_name(i);
            let Some(card) = &st.stats.gpu else {
                title(ui, &mut a, name, "");
                ui.center("Cannot read the card", a, 12.5, 400, c.faint);
                return;
            };
            title(ui, &mut a, name, card.name.trim_start_matches("AMD ").trim_start_matches("NVIDIA "));
            let part = match card.busy {
                Engine::Drawing => "3D",
                Engine::Video => "Video",
                Engine::Copy => "Copy",
                Engine::Other => "Other",
            };
            load(ui, &mut a, card.load, part, &st.past.gpu);
            let two = a.cut_top(TRACE).columns(2, 10.0);
            a.cut_top(12.0);
            heat(ui, two[0], card.celsius, &st.past.gpu_celsius, st.past.gpu_hottest, GPU_HIGH);
            speed_of(ui, two[1], card.clock, &st.past.gpu_clock, card.clock_max);
            let fan = if card.fan == 0 { "Idle".to_string() } else { format!("{} rpm", card.fan) };
            cells(ui, a, &[("VRAM clock", clock(card.memory_clock)), ("Fan", fan), ("Power", percent(card.power))]);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let line = |of: fn(&(f32, f32)) -> f32| {
                let h: std::collections::VecDeque<f32> = st.traffic.iter().map(of).collect();
                // Below this it is as good as nothing.
                let most = h.iter().copied().fold(64.0 * 1024.0, f32::max);
                newest(&h, 60, |v| v / most)
            };
            first(ui, &mut a, &speed(st.stats.down), 20.0, tr("Download"), &line(|t| t.0), c.accent);
            let two = a.cut_top(TRACE).columns(2, 10.0);
            a.cut_top(12.0);
            trace(ui, two[0], tr("Upload"), &speed(st.stats.up), "", &line(|t| t.1), c.accent);
            let e = &st.echo;
            let limit = smooth_platform::ping::LOST as f32;
            let (lost, heard): (Vec<f32>, Vec<f32>) = st.past.ping.iter().partition(|v| **v >= limit);
            let most = heard.iter().copied().fold(0.0, f32::max);
            let note = match (lost.len(), heard.len()) {
                (_, 0) => String::new(),
                (0, _) => format!("max {most:.0}"),
                (n, m) => format!("{:.0}% lost", (n as f32 / (n + m) as f32 * 100.0).max(1.0)),
            };
            let col = match e.internet {
                Some(..80) => c.accent,
                Some(..150) => c.warn,
                _ => c.bad,
            };
            trace(ui, two[1], "Ping", &e.internet.map_or("–".into(), |v| format!("{v} ms")), &note, &newest(&st.past.ping, 60, |v| v / most.max(50.0)), col);
            ui.text("Connection", a.cut_top(28.0), 12.5, 600, c.dim);
            for (l, v) in connection(st) {
                let mut r = a.cut_top(FACT);
                ui.right(&v, r.cut_right(180.0), 12.5, 600, c.text);
                ui.text(l, r, 13.0, 400, c.text);
            }
        }
        Island::Disk => {
            let free = st.stats.disks.iter().map(|d| d.free).sum();
            title(ui, &mut a, tr("Disks"), &format!("{} {}", bytes(free), tr("free")));
            let busy = st.stats.busiest();
            let letters = busy.filter(|d| d.load >= 0.01).map_or("Idle".into(), |d| d.letters.iter().map(|l| format!("{l}:")).collect::<Vec<_>>().join(" "));
            load(ui, &mut a, busy.map_or(0.0, |d| d.load), &letters, &st.past.disk);
            let two = a.cut_top(TRACE).columns(2, 10.0);
            a.cut_top(12.0);
            for (r, label, past) in [(two[0], "Read", &st.past.read), (two[1], "Write", &st.past.write)] {
                // Below a megabyte a second it is as good as nothing.
                let most = past.iter().copied().fold(1024.0 * 1024.0, f32::max);
                trace(ui, r, label, &speed(past.back().copied().unwrap_or(0.0) as f64), "", &newest(past, 60, |v| v / most), c.accent);
            }
            ui.text("Free space", a.cut_top(28.0), 12.5, 600, c.dim);
            for d in &st.stats.disks {
                let r = a.cut_top(66.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} {}", bytes(d.free), tr("free")), t.cut_right(110.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::Keyboard | Island::Speakers => super::desk::draw(ui, i, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let rest = &st.tasks[ui.ctx.apps.min(st.tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

/// Three small numbers beside each other.
fn cells(ui: &mut Ui, a: Rect, what: &[(&str, String); 3]) {
    let c = ui.c;
    for (r, (l, v)) in a.columns(3, 8.0).into_iter().zip(what) {
        ui.card(r);
        let q = r.inset(10.0, 9.0);
        ui.text(l, rect(q.x, q.y, q.w, 16.0), 11.0, 400, c.dim);
        ui.text(v, rect(q.x, q.y + 18.0, q.w, 20.0), 13.0, 600, c.text);
    }
}
/// A number and how it came to be, in half the width of a panel.
fn trace(ui: &mut Ui, r: Rect, label: &str, value: &str, note: &str, line: &[f32], col: Color) {
    let c = ui.c;
    ui.card(r);
    let q = r.inset(12.0, 10.0);
    let mut t = rect(q.x, q.y, q.w, 16.0);
    if !note.is_empty() {
        let w = ui.p.measure(note, 11.0, 400) + 4.0;
        ui.right(note, t.cut_right(w), 11.0, 400, c.faint);
    }
    ui.text(label, t, 11.5, 400, c.dim);
    ui.text(value, rect(q.x, q.y + 17.0, q.w, 22.0), 16.0, 600, c.text);
    ui.p.chart(rect(q.x, q.y + 44.0, q.w, q.h - 44.0), line, 1.6, col, true);
}
/// From a cold room to where parts protect themselves.
fn heat(ui: &mut Ui, r: Rect, now: f32, past: &std::collections::VecDeque<f32>, most: f32, high: f32) {
    let col = warmth_color(&ui.c, now, high);
    trace(ui, r, "Temperature", &format!("{now:.0} °C"), &format!("max {}", warmth(most)), &newest(past, 60, |v| (v - 20.0) / 80.0), col);
}
fn speed_of(ui: &mut Ui, r: Rect, now: f32, past: &std::collections::VecDeque<f32>, most: f32) {
    let top = past.iter().copied().fold(most, f32::max).max(1.0);
    let col = ui.c.accent;
    trace(ui, r, "Clock", &clock(now), "", &newest(past, 60, |v| v / top), col);
}

/// The first thing in a panel: how busy the part is, and was.
fn load(ui: &mut Ui, a: &mut Rect, v: f32, what: &str, past: &std::collections::VecDeque<f32>) {
    let col = load_color(&ui.c, v);
    first(ui, a, &percent(v), 26.0, what, &newest(past, 60, |v| v), col);
}
fn first(ui: &mut Ui, a: &mut Rect, value: &str, size: f32, what: &str, line: &[f32], col: Color) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut r = r.inset(14.0, 12.0);
    let q = r.cut_left(if size < 26.0 { 112.0 } else { 90.0 });
    ui.text(value, rect(q.x, q.y - 1.0, q.w, 32.0), size, 600, c.text);
    ui.text(what, rect(q.x, q.y + 35.0, q.w, 16.0), 11.5, 400, c.dim);
    ui.p.chart(r, line, 2.0, col, true);
}
/// What there is to say about the connection.
fn connection(st: &State) -> Vec<(&'static str, String)> {
    let (s, e) = (&st.stats, &st.echo);
    let mut out = vec![];
    if st.net.wireless {
        out.push(("Wi-Fi signal", e.signal.map_or_else(|| format!("{} / 4", st.net.bars), |s| format!("{s}%"))));
    }
    if s.link > 0 {
        let m = s.link as f64 / 1e6;
        out.push(("Link speed", if m < 1000.0 { format!("{m:.0} Mbps") } else { format!("{:.1} Gbps", m / 1000.0) }));
    }
    out.push(("Ping to router", e.router.map_or("–".into(), |v| if v == 0 { "< 1 ms".into() } else { format!("{v} ms") })));
    out.push(("IP address", e.address.map_or("–".into(), |a| a.to_string())));
    out.push(("Received", bytes(s.received)));
    out.push(("Sent", bytes(s.sent)));
    out
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") };
    if smooth_core::i18n::polish() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} km/h", w.wind)), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { format!("{rain:.0}%") } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {} {}", window_name(w), tr("at this pace runs out in"), span(s)))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = format!("{} {}", tr("Last seen"), span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => format!("{} {}", tr("resets in"), span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(
            &plural(p.spare as u64, "reset left to use", "resets left to use", ["reset do wykorzystania", "resety do wykorzystania", "resetów do wykorzystania"]),
            q.cut_top(LINE),
            12.0,
            400,
            c.dim,
        );
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = windows(st, id);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * 176.0, PREVIEW.0, PREVIEW.1);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}
