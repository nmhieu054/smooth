//! The keyboard and the speakers on the desk, as the service of the FuryCube F75 app tells of them.
use crate::i18n::{said, tr, vietnamese};
use serde_json::{json, Value};

/// The colours the keyboard has, by number. The last one stands for all of them.
pub const COLOURS: [(&str, u32); 8] =
    [("Red", 0xff3030), ("Green", 0x30d050), ("Blue", 0x3070ff), ("Yellow", 0xffd030), ("Purple", 0xc040ff), ("Cyan", 0x30d8e0), ("White", 0xffffff), ("Many colours", 0)];
/// How the lights can follow the music.
pub const STYLES: [(&str, &str); 8] = [
    ("pulse", "Flash to the beat"),
    ("beatcolor", "New colour each beat"),
    ("bars", "Waves in columns"),
    ("mirror", "Mirrored waves"),
    ("vu", "Volume meter"),
    ("ripple", "Ripples"),
    ("sparkle", "Sparkle"),
    ("wave", "Running wave"),
];
/// The loudness of a speaker, in decibels.
pub const GAIN: (f32, f32) = (-12.0, 6.0);
pub const DELAY: i64 = 500;

/// One of the effects the keyboard plays by itself. A `None` is something it does not have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    pub id: i64,
    pub name: String,
    pub brightness: Option<i64>,
    pub speed: Option<i64>,
    pub colour: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Music {
    pub on: bool,
    pub style: String,
    pub colour: i64,
    pub gain: i64,
    pub device: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speaker {
    pub name: String,
    pub bus: i64,
    pub connected: bool,
    pub gain: Option<f32>,
    pub muted: bool,
}
/// The last time the speakers were brought into step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tuned {
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub ok: bool,
    /// By hand or by itself, and why.
    pub how: String,
}
impl Tuned {
    /// The tool has a few words for it: “bấm tay”, “bật máy”, “loa kết nối lại”, “tự căn khi …”.
    pub fn why(&self) -> String {
        match self.how.as_str() {
            "bấm tay" => tr("By hand").into(),
            // All it remembers after it was started anew.
            "" | "lần trước" => tr("From before the speaker tool was restarted").into(),
            "lỗi" => tr("Failed while measuring").into(),
            r => {
                let r = r.strip_prefix("tự căn ").unwrap_or(r);
                let heard = r.strip_prefix("khi đang nghe, lệch ").filter(|_| !vietnamese());
                format!("{} {}", tr("By itself:"), heard.map_or(said(r).to_string(), |ms| format!("while listening, off by {ms}")))
            }
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speakers {
    /// The tool in the notification area that looks after them.
    pub tool: bool,
    pub mixer: bool,
    pub tuning: bool,
    pub tuned: Option<Tuned>,
    pub tunes_itself: bool,
    pub kept_awake: bool,
    pub eq: Option<bool>,
    pub delay: i64,
    pub list: Vec<Speaker>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    /// `None` until the keyboard has answered.
    pub link: Option<String>,
    pub effect: i64,
    pub lights: Vec<Light>,
    pub win_lock: bool,
    pub awake: bool,
    pub music: Music,
    pub speakers: Option<Speakers>,
    /// Questions without an answer yet.
    pub waiting: Vec<String>,
    /// What went wrong last: with the keyboard, with the speakers.
    pub wrong: [Option<String>; 2],
}

fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(v.as_f64().unwrap_or(0.0) != 0.0)
}
fn words(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}

impl Desk {
    pub fn light(&self) -> Option<&Light> {
        self.lights.iter().find(|l| l.id == self.effect)
    }
    pub fn light_mut(&mut self) -> Option<&mut Light> {
        self.lights.iter_mut().find(|l| l.id == self.effect)
    }
    /// The question that starts the music lights, or changes them.
    pub fn follow(&self, m: &Music) -> Value {
        json!({"cmd": "music_start", "options": {"style": m.style, "color": m.colour, "gain": m.gain, "device": m.device}})
    }
    /// An answer has come. `ask` is the question it belongs to.
    pub fn hear(&mut self, ask: &Value, answer: Result<Value, String>) {
        let cmd = ask["cmd"].as_str().unwrap_or_default();
        if let Some(n) = self.waiting.iter().position(|w| w == cmd) {
            self.waiting.remove(n);
        }
        let whose = &mut self.wrong[cmd.starts_with("speaker") as usize];
        let v = match answer {
            Ok(v) => v,
            Err(e) => return *whose = Some(e),
        };
        *whose = None;
        if self.waiting.iter().any(|w| w == cmd) {
            // The same was asked again since: this is how things were before that.
            return;
        }
        match cmd {
            "meta" => {
                self.lights = v["effects"].as_array().into_iter().flatten().map(|e| Light { id: e["id"].as_i64().unwrap_or(0), name: words(&e["name"]), ..Default::default() }).collect();
            }
            "read" | "set" => {
                self.link = Some(words(&v["link"]));
                self.effect = v["effect"].as_i64().unwrap_or(0);
                self.win_lock = flag(&v["winlock"]);
                for e in v["effects"].as_array().into_iter().flatten() {
                    if let Some(l) = self.lights.iter_mut().find(|l| Some(l.id) == e["id"].as_i64()) {
                        (l.brightness, l.speed, l.colour) = (e["brightness"].as_i64(), e["speed"].as_i64(), e["color"].as_i64());
                    }
                }
            }
            "music_status" | "music_start" | "music_stop" => {
                self.music = Music { on: flag(&v["on"]), style: words(&v["style"]), colour: v["color"].as_i64().unwrap_or(7), gain: v["gain"].as_i64().unwrap_or(5), device: words(&v["device"]) };
            }
            "awake_status" | "awake_set" => self.awake = flag(&v["on"]) && flag(&v["running"]),
            "speaker_state" | "speaker_cmd" | "speaker_start_tray" => {
                let list = v["speakers"].as_array().into_iter().flatten().map(|s| Speaker {
                    name: words(&s["name"]),
                    bus: s["bus"].as_i64().unwrap_or(0),
                    connected: flag(&s["connected"]),
                    gain: s["gain"].as_f64().map(|g| g as f32),
                    muted: flag(&s["mute"]),
                });
                self.speakers = Some(Speakers {
                    tool: flag(&v["tray"]),
                    mixer: flag(&v["vm"]),
                    tuning: flag(&v["cal_running"]) || flag(&v["cal_due"]),
                    tuned: v["cal_last"].as_array().and_then(|l| Some(Tuned { at: l.first()?.as_f64()? as i64, ok: flag(l.get(1)?), how: l.get(2)?.as_str()?.into() })),
                    tunes_itself: flag(&v["cal_auto"]),
                    kept_awake: flag(&v["fake_on"]),
                    eq: v["eq10"].as_bool(),
                    delay: v["delay10"].as_f64().unwrap_or(0.0).round() as i64,
                    list: list.collect(),
                });
            }
            _ => {}
        }
        self.believe(cmd, ask);
    }
    /// The answer comes before what was asked has reached the lights or the mixer, and still tells the old value.
    fn believe(&mut self, cmd: &str, ask: &Value) {
        let o = &ask["options"];
        if let ("music_start", Some(style), Some(colour), Some(gain)) = (cmd, o["style"].as_str(), o["color"].as_i64(), o["gain"].as_i64()) {
            (self.music.style, self.music.colour, self.music.gain) = (style.into(), colour, gain);
        }
        let (Some(s), "speaker_cmd") = (&mut self.speakers, cmd) else { return };
        let one = s.list.iter_mut().find(|x| Some(x.bus) == ask["bus"].as_i64());
        match (ask["action"].as_str().unwrap_or_default(), one) {
            ("gain", Some(x)) => x.gain = ask["db"].as_f64().map(|g| g as f32),
            ("mute", Some(x)) => x.muted = flag(&ask["on"]),
            ("eq10", _) => s.eq = ask["on"].as_bool(),
            ("delay10", _) => s.delay = ask["ms"].as_i64().unwrap_or(s.delay),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn told(d: &mut Desk, cmd: &str, v: Value) {
        d.waiting.push(cmd.into());
        d.hear(&json!({ "cmd": cmd }), Ok(v));
    }
    #[test]
    fn hears_the_keyboard() {
        let mut d = Desk::default();
        told(&mut d, "meta", json!({"effects": [{"id": 0, "name": "Tắt đèn"}, {"id": 2, "name": "Thở"}]}));
        assert_eq!((d.lights.len(), &d.link), (2, &None));
        told(&mut d, "read", json!({"link": "2.4G", "effect": 2, "winlock": 1, "effects": [{"id": 0, "brightness": null}, {"id": 2, "brightness": 7, "speed": 1, "color": 3}]}));
        assert_eq!(d.light(), Some(&Light { id: 2, name: "Thở".into(), brightness: Some(7), speed: Some(1), colour: Some(3) }));
        assert!(d.win_lock && d.link.as_deref() == Some("2.4G") && d.waiting.is_empty());
        told(&mut d, "music_status", json!({"on": true, "style": "bars", "color": 2, "gain": 4, "device": null}));
        assert_eq!(d.follow(&d.music)["options"], json!({"style": "bars", "color": 2, "gain": 4, "device": ""}));
    }
    #[test]
    fn hears_the_speakers() {
        let mut d = Desk::default();
        told(&mut d, "speaker_state", json!({"tray": false, "installed": true}));
        assert!(!d.speakers.as_ref().unwrap().tool);
        told(
            &mut d,
            "speaker_cmd",
            json!({"tray": true, "vm": true, "cal_due": 1798210911.6, "eq10": true, "delay10": 112.4, "speakers": [{"name": "XB10", "bus": 2, "connected": true, "gain": -3.5, "mute": null}]}),
        );
        let s = d.speakers.unwrap();
        assert_eq!(s.tuned, None);
        for (reason, en, vi) in [
            ("bấm tay", "By hand", "Bấm tay"),
            ("bật máy", "By itself: after switching on", "Tự động: bật máy"),
            ("tự căn khi đang nghe, lệch 12 ms", "By itself: while listening, off by 12 ms", "Tự động: khi đang nghe, lệch 12 ms"),
        ] {
            let mut d = Desk::default();
            told(&mut d, "speaker_state", json!({"tray": true, "cal_last": [1798306200.7, true, reason]}));
            let t = d.speakers.unwrap().tuned.unwrap();
            assert_eq!((t.at, t.ok, t.why()), (1798306200, true, en.to_string()));
            crate::i18n::set_vietnamese(true);
            assert_eq!(t.why(), vi);
            crate::i18n::set_vietnamese(false);
        }
        assert_eq!((s.tuning, s.eq, s.delay, s.list[0].gain, s.list[0].muted), (true, Some(true), 112, Some(-3.5), false));
    }
    #[test]
    fn the_last_question_counts() {
        let mut d = Desk { waiting: vec!["speaker_cmd".into(); 2], ..Default::default() };
        d.hear(&json!({"cmd": "speaker_cmd"}), Ok(json!({"delay10": 10})));
        assert_eq!(d.speakers, None);
        d.hear(&json!({"cmd": "speaker_cmd"}), Ok(json!({"delay10": 20})));
        assert_eq!(d.speakers.unwrap().delay, 20);
    }
    #[test]
    fn an_answer_that_lags_behind_changes_nothing_back() {
        let mut d = Desk::default();
        let want = Music { style: "vu".into(), colour: 2, gain: 6, ..Default::default() };
        d.hear(&d.follow(&want), Ok(json!({"on": true, "style": "bars", "color": 7, "gain": 3})));
        assert_eq!(d.music, Music { on: true, ..want });
        let old = json!({"tray": true, "eq10": true, "speakers": [{"bus": 1, "gain": 0.0}, {"bus": 2, "gain": -2.0, "mute": false}]});
        d.hear(&json!({"cmd": "speaker_cmd", "action": "gain", "bus": 2, "db": -2.5}), Ok(old.clone()));
        let s = d.speakers.as_ref().unwrap();
        assert_eq!((s.list[0].gain, s.list[1].gain), (Some(0.0), Some(-2.5)));
        d.hear(&json!({"cmd": "speaker_cmd", "action": "mute", "bus": 2, "on": true}), Ok(old.clone()));
        assert!(d.speakers.as_ref().unwrap().list[1].muted);
        d.hear(&json!({"cmd": "speaker_cmd", "action": "eq10", "on": false}), Ok(old));
        assert_eq!(d.speakers.unwrap().eq, Some(false));
    }
    #[test]
    fn trouble_stays_with_whom_it_concerns() {
        let mut d = Desk { waiting: vec!["speaker_state".into()], ..Default::default() };
        d.hear(&json!({"cmd": "speaker_state"}), Err("no".into()));
        assert_eq!(d.wrong, [None, Some("no".into())]);
        told(&mut d, "music_status", json!({}));
        assert_eq!(d.wrong[1].as_deref(), Some("no"));
        told(&mut d, "speaker_state", json!({}));
        assert_eq!(d.wrong, [None, None]);
    }
}
