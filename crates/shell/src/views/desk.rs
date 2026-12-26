//! The keyboard and the speakers: what one changes every day. The rest is in the FuryCube F75 app.
use super::quick::{choice, wide};
use crate::state::*;
use crate::ui::*;
use serde_json::json;
use smooth_core::color::rgb;
use smooth_core::config::Island;
use smooth_core::date::{minutes, Date};
use smooth_core::desk::{Desk, Speaker, Speakers, COLOURS, DELAY, GAIN, STYLES};
use smooth_core::{rect, Rect};

const ROW: f32 = 40.0;
const SLIDER: f32 = 58.0;
/// When the speakers were brought into step last, in two lines.
const LAST: f32 = 46.0;
const TILE: f32 = 58.0;

fn ready(st: &State, i: Island) -> bool {
    match i {
        Island::Keyboard => st.desk.link.is_some() && !st.desk.lights.is_empty(),
        _ => st.desk.speakers.as_ref().is_some_and(|s| s.tool),
    }
}
pub fn size(st: &State, i: Island) -> (f32, f32) {
    let d = &st.desk;
    let wrong = if d.wrong[(i == Island::Speakers) as usize].is_some() { 26.0 } else { 0.0 };
    let h = match i {
        _ if !ready(st, i) => return (400.0, 300.0),
        Island::Keyboard if d.music.on => TILE * 2.0 + 28.0 + STYLES.len().div_ceil(2) as f32 * ROW + 50.0 + SLIDER,
        Island::Keyboard => {
            let dials = d.light().map_or(0.0, |l| if l.colour.is_some() { 50.0 } else { 0.0 } + [l.brightness, l.speed].iter().flatten().count() as f32 * SLIDER);
            TILE * 2.0 + 28.0 + d.lights.len().div_ceil(2) as f32 * ROW + dials
        }
        _ => d.speakers.as_ref().map_or(0.0, |s| s.list.len() as f32 * 78.0) + TILE * 2.0 + SLIDER + 8.0 + LAST + 44.0,
    };
    (400.0, 36.0 + 34.0 + wrong + h)
}

/// A name, a value and a slider below them.
fn dial(ui: &mut Ui, a: &mut Rect, name: &str, value: &str, v: f32, d: Dial) {
    let mut r = a.cut_top(SLIDER);
    let line = r.cut_top(22.0);
    ui.text(name, line, 12.5, 400, ui.c.dim);
    ui.right(value, line, 12.5, 600, ui.c.text);
    ui.slider(r.cut_top(26.0), v, None, name, Slide::Dial(d));
}
fn colours(ui: &mut Ui, a: &mut Rect, now: i64, act: impl Fn(i64) -> Act) {
    let row = a.cut_top(50.0);
    for (n, ((name, hex), r)) in COLOURS.iter().zip(row.columns(COLOURS.len(), 6.0)).enumerate() {
        let r = r.center(30.0, 30.0);
        if *hex == 0 {
            let all: Vec<_> = COLOURS[..6].iter().enumerate().map(|(i, c)| (i as f32 / 5.0, rgb(c.1))).collect();
            ui.p.fill_gradient(r, 15.0, &all, true);
        } else {
            ui.p.fill(r, 15.0, rgb(*hex));
        }
        let on = now == n as i64;
        if on {
            ui.p.stroke(r.inset(-4.0, -4.0), 19.0, 2.0, ui.c.accent);
        }
        ui.spot(r, name, 15.0, act(n as i64)).role = Role::Radio(on);
    }
}
fn pairs(a: &mut Rect, n: usize, h: f32) -> Vec<Rect> {
    (0..n.div_ceil(2)).flat_map(|_| a.cut_top(h).columns(2, 8.0)).map(|r| rect(r.x, r.y, r.w, r.h - 8.0)).take(n).collect()
}
fn ask(v: serde_json::Value) -> Act {
    Act::Desk(v)
}

pub fn draw(ui: &mut Ui, i: Island, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    let (name, glyph, n) = if i == Island::Keyboard { ("Bàn phím F75", g::KEYBOARD, 0) } else { ("Loa XB10 + XB100", g::SPEAKER, 1) };
    let right = match i {
        _ if d.waiting.iter().any(|w| w.starts_with("speaker") == (n == 1)) => "Đang làm…",
        Island::Keyboard => d.link.as_deref().unwrap_or_default(),
        _ => match &d.speakers {
            Some(s) if s.tuning => "Đang căn…",
            Some(s) if s.tool && !s.mixer => "Voicemeeter chưa chạy",
            _ => "",
        },
    };
    super::widgets::title(ui, &mut a, name, right);
    a.cut_top(4.0);
    if !ready(st, i) {
        let away = i == Island::Speakers && d.speakers.as_ref().is_some_and(|s| !s.tool);
        let (say, more) = match &d.wrong[n] {
            _ if st.cfg.feeds.desk.is_empty() => ("Chưa nối với app F75", "Thiếu khóa desk trong config.toml"),
            Some(e) => ("Chưa đọc được", e.as_str()),
            None if away => ("Công cụ loa chưa chạy", "Bình thường nó tự chạy khi đăng nhập"),
            None => ("Đang đọc…", ""),
        };
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), glyph, say, more);
        let b = a.cut_bottom(36.0);
        if away {
            ui.button(b, None, "Mở công cụ loa", Kind::Primary, ask(json!({"cmd": "speaker_start_tray"})));
        } else if d.wrong[n].is_some() {
            ui.button(b, None, "Thử lại", Kind::Normal, Act::DeskLook(i));
        }
        return;
    }
    if let Some(e) = &d.wrong[n] {
        ui.text(e, a.cut_top(26.0), 12.0, 400, c.warn);
    }
    match (i, &d.speakers) {
        (Island::Keyboard, _) => keyboard(ui, d, a),
        (_, Some(s)) => speakers(ui, s, a),
        _ => {}
    }
}

fn on_off(on: bool) -> &'static str {
    if on {
        "Đang bật"
    } else {
        "Tắt"
    }
}

fn keyboard(ui: &mut Ui, d: &Desk, mut a: Rect) {
    let m = &d.music;
    let t = pairs(&mut a, 4, TILE);
    let music = if m.on { json!({"cmd": "music_stop"}) } else { d.follow(m) };
    wide(ui, t[0], g::SPEAKER, "Theo nhạc", on_off(m.on), m.on, ask(music), None);
    wide(ui, t[1], g::SUN, "Giữ thức", on_off(d.awake), d.awake, ask(json!({"cmd": "awake_set", "on": !d.awake})), None);
    wide(ui, t[2], g::LOCK, "Khóa phím Win", on_off(d.win_lock), d.win_lock, ask(json!({"cmd": "set", "values": {"winlock": !d.win_lock as i64}})), None);
    wide(ui, t[3], g::KEYBOARD, "Mở app F75", "Gán phím, sao lưu", false, Act::DeskApp(false), None);
    ui.text(if m.on { "Kiểu nháy" } else { "Hiệu ứng đèn" }, a.cut_top(28.0), 12.5, 600, ui.c.dim);
    if m.on {
        for ((id, name), r) in STYLES.iter().zip(pairs(&mut a, STYLES.len(), ROW)) {
            choice(ui, r, name, m.style == *id, ask(d.follow(&smooth_core::desk::Music { style: id.to_string(), ..m.clone() })));
        }
        colours(ui, &mut a, m.colour, |n| ask(d.follow(&smooth_core::desk::Music { colour: n, ..m.clone() })));
        dial(ui, &mut a, "Độ nhạy", &m.gain.to_string(), (m.gain - 1) as f32 / 9.0, Dial::MusicGain);
        return;
    }
    for (l, r) in d.lights.iter().zip(pairs(&mut a, d.lights.len(), ROW)) {
        choice(ui, r, &l.name, l.id == d.effect, ask(json!({"cmd": "set", "values": {"effect": l.id}})));
    }
    let Some(l) = d.light() else { return };
    if let Some(n) = l.colour {
        colours(ui, &mut a, n, |n| ask(json!({"cmd": "set", "values": {"color": n}})));
    }
    if let Some(b) = l.brightness {
        dial(ui, &mut a, "Độ sáng", &format!("{b}/9"), b as f32 / 9.0, Dial::Light);
    }
    if let Some(s) = l.speed {
        dial(ui, &mut a, "Tốc độ", &format!("{s}/4"), s as f32 / 4.0, Dial::Speed);
    }
}

fn speakers(ui: &mut Ui, s: &Speakers, mut a: Rect) {
    let c = ui.c;
    let say = |v: serde_json::Value| ask(v);
    for x in &s.list {
        let Speaker { name, bus, connected, gain, muted } = x;
        let mut r = a.cut_top(78.0);
        let mut line = r.cut_top(30.0);
        let act = say(json!({"cmd": "speaker_cmd", "action": "mute", "bus": bus, "on": !muted}));
        ui.icon_button(line.cut_right(30.0), if *muted { g::MUTE } else { g::SPEAKER }, if *muted { "Bật tiếng" } else { "Tắt tiếng" }, act).role = Role::Toggle(*muted);
        ui.right(&gain.map_or("–".into(), |g| format!("{g:+.1} dB")), line.cut_right(80.0), 12.5, 600, c.text);
        ui.text(name, line.cut_left(56.0), 13.5, 600, c.text);
        ui.text(if *connected { "Đã kết nối" } else { "Chưa kết nối" }, line, 12.0, 400, if *connected { c.dim } else { c.warn });
        if let Some(g) = gain {
            ui.slider(r.cut_top(34.0), (g - GAIN.0) / (GAIN.1 - GAIN.0), None, &format!("Âm lượng {name}"), Slide::Dial(Dial::Gain(*bus)));
        }
    }
    let mut row = a.cut_top(SLIDER + 8.0);
    dial(ui, &mut row, "XB10 trễ thêm", &format!("{} ms", s.delay), s.delay as f32 / DELAY as f32, Dial::Delay);
    let t = pairs(&mut a, 4, TILE);
    let set = |what: &str, on: bool| say(json!({"cmd": "speaker_cmd", "action": what, "on": on}));
    wide(ui, t[0], g::RESTART, "Tự căn", "Khi loa kết nối lại", s.tunes_itself, set("cal_auto", !s.tunes_itself), None);
    wide(ui, t[1], g::SUN, "Giữ XB10 kêu", "Cho lúc chơi game", s.kept_awake, set("fake", !s.kept_awake), None);
    let eq = s.eq == Some(true);
    wide(ui, t[2], g::SPEED, "EQ XB10", "Cắt bass 120 Hz", eq, set("eq10", !eq), None);
    wide(ui, t[3], g::SPEAKER, "Mở tab Loa", "Trong app F75", false, Act::DeskApp(true), None);
    let mut l = a.cut_top(LAST);
    let (when, right, col) = match &s.tuned {
        _ if s.tuning => ("Đang căn hoặc sắp căn…".to_string(), "", c.dim),
        None => ("Chưa căn lần nào".to_string(), "", c.dim),
        Some(t) => {
            let at = smooth_platform::util::to_local(t.at);
            let d = Date::of(at);
            let day = match Date::of(ui.st.now).days() - d.days() {
                0 => "hôm nay".to_string(),
                1 => "hôm qua".to_string(),
                _ => format!("{:02}/{:02}", d.d, d.m),
            };
            let time = minutes(at);
            let when = format!("Lần căn gần nhất: {:02}:{:02} {day}", time / 60, time % 60);
            if t.ok {
                (when, "Thành công", c.dim)
            } else {
                (when, "Chưa đổi được", c.warn)
            }
        }
    };
    let mut top = l.cut_top(18.0);
    ui.right(right, top.cut_right(100.0), 12.0, 400, col);
    ui.text(&when, top, 12.0, 400, c.text);
    if let Some(t) = s.tuned.as_ref().filter(|_| !s.tuning) {
        ui.text(&t.how, l.cut_top(18.0), 12.0, 400, c.dim);
    }
    let b = a.cut_top(36.0).columns(2, 8.0);
    ui.button(b[0], None, if s.tuning { "Đang căn…" } else { "Căn lại ngay" }, Kind::Primary, if s.tuning { Act::None } else { say(json!({"cmd": "speaker_cmd", "action": "calibrate"})) });
    // The mixer starts its sound anew, for when it crackles or a speaker stays silent. Its window stays hidden.
    ui.button(b[1], None, "Khởi động lại âm thanh", Kind::Normal, say(json!({"cmd": "speaker_cmd", "action": "restart_engine"})));
}
