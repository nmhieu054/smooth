//! "Dentist tomorrow 3pm" / "Khám răng ngày mai 15:30" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "thứ hai", "thứ 2", "t2"],
    &["tuesday", "tue", "thứ ba", "thứ 3", "t3"],
    &["wednesday", "wed", "thứ tư", "thứ 4", "t4"],
    &["thursday", "thu", "thứ năm", "thứ 5", "t5"],
    &["friday", "fri", "thứ sáu", "thứ 6", "t6"],
    &["saturday", "sat", "thứ bảy", "thứ 7", "t7"],
    &["sunday", "sun", "chủ nhật", "cn"],
];

/// The day somebody names, in English or Vietnamese.
fn named(low: &str, today: Date) -> Option<Date> {
    match low {
        "today" | "hôm nay" => Some(today),
        "tomorrow" | "ngày mai" => Some(today.add(1)),
        "ngày kia" => Some(today.add(2)),
        _ => DAYS.iter().position(|n| n.contains(&low)).map(|wd| {
            let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
            today.add(if ahead == 0 { 7 } else { ahead })
        }),
    }
}

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then(|| h * 60 + m)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            // Vietnamese days have two words.
            let two = toks.get(i).map(|n| format!("{low} {}", n.trim_matches([',', ';']).to_lowercase())).and_then(|w| named(&w, today));
            i += two.is_some() as usize;
            let hit = two.or_else(|| named(&low, today));
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "lúc", "vào", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "giờ" | "tiếng" => 3600,
            "m" | "min" | "mins" | "minutes" | "phút" | "p" => 60,
            "s" | "sec" | "secs" | "giây" => 1,
            _ => return None,
        };
        total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(k)?)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Khám răng ngày mai lúc 15:30"), Some(("Khám răng".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Ăn trưa vào thứ năm 12.00"), Some(("Ăn trưa".into(), t.add(7), Some(720))));
        assert_eq!(p("Gọi chị Mai 9:00"), Some(("Gọi chị Mai".into(), t, Some(540))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("Bus 999999999999999999:00"), Some(("Bus 999999999999999999:00".into(), t, None)));
        assert_eq!(p("  "), None);
    }
    #[test]
    fn durations() {
        for (s, v) in
            [("25", 1500), ("10m", 600), ("1h 30m", 5400), ("1h30", 0), ("90s", 90), ("1:30", 90), ("5 min", 300), ("1 giờ 30 phút", 5400), ("0", 0), ("abc", 0), ("99999999999999999999h", 0)]
        {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
