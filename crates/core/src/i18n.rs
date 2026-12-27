//! English is the source language; the key is the English text itself. The other one is Vietnamese.
use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg(not(test))]
mod now {
    use std::sync::atomic::{AtomicBool, Ordering};
    static VIETNAMESE: AtomicBool = AtomicBool::new(false);
    pub fn set(on: bool) {
        VIETNAMESE.store(on, Ordering::Relaxed);
    }
    pub fn get() -> bool {
        VIETNAMESE.load(Ordering::Relaxed)
    }
}
/// Tests run side by side, so each has its own.
#[cfg(test)]
mod now {
    thread_local!(static VIETNAMESE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    pub fn set(on: bool) {
        VIETNAMESE.set(on);
    }
    pub fn get() -> bool {
        VIETNAMESE.get()
    }
}
pub use now::{get as vietnamese, set as set_vietnamese};

fn lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("vi.txt").lines().filter_map(|l| l.split_once(" = "))
}
fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| lines().collect())
}

pub fn tr(en: &'static str) -> &'static str {
    if vietnamese() {
        table().get(en).copied().unwrap_or(en)
    } else {
        en
    }
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}
/// For what another program says in Vietnamese, such as the names of the effects of the keyboard.
pub fn said(vi: &str) -> &str {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    if vietnamese() {
        vi
    } else {
        T.get_or_init(|| lines().map(|(en, vi)| (vi, en)).collect()).get(vi).copied().unwrap_or(vi)
    }
}

/// `n` of something: `plural(5, "app", "apps")`. Vietnamese has one form, listed under the first.
pub fn plural(n: u64, one: &str, many: &str) -> String {
    let word = if vietnamese() {
        table().get(one).copied().unwrap_or(one)
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}
/// A number as it is written: `1.5` or `1,5`.
pub fn decimal(s: String) -> String {
    if vietnamese() {
        s.replace('.', ",")
    } else {
        s
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_VI: [&str; 12] = ["Tháng 1", "Tháng 2", "Tháng 3", "Tháng 4", "Tháng 5", "Tháng 6", "Tháng 7", "Tháng 8", "Tháng 9", "Tháng 10", "Tháng 11", "Tháng 12"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_VI: [&str; 7] = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"];
const SHORT_VI: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub fn weekday(w: usize) -> &'static str {
    if vietnamese() {
        DAYS_VI[w % 7]
    } else {
        DAYS[w % 7]
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if vietnamese() {
        SHORT_VI[w % 7]
    } else {
        &DAYS[w % 7][..3]
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if vietnamese() {
        MONTHS_VI[i]
    } else {
        MONTHS[i]
    }
}
/// With a large first letter.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `Thứ Năm, 24 tháng 12`.
pub fn long_date(d: crate::date::Date) -> String {
    if vietnamese() {
        format!("{}, {} tháng {}", weekday(d.weekday()), d.d, d.m)
    } else {
        format!("{}, {} {}", weekday(d.weekday()), month(d.m), d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let day = crate::date::Date::new(2026, 12, 24);
        let f = |n| plural(n, "window", "windows");
        assert_eq!((f(1), f(2), long_date(day)), ("1 window".into(), "2 windows".into(), "Thursday, December 24".into()));
        assert_eq!((said("Thở"), said("Mới"), tr("Settings")), ("Breathing", "Mới", "Settings"));
        set_vietnamese(true);
        assert_eq!((f(1), f(2), long_date(day)), ("1 cửa sổ".into(), "2 cửa sổ".into(), "Thứ Năm, 24 tháng 12".into()));
        assert_eq!((said("Thở"), tr("Settings"), weekday_short(6), month(12)), ("Thở", "Cài đặt", "CN", "Tháng 12"));
        assert_eq!((crate::date::span(15_180), crate::date::span(183_600), decimal("1.5".into())), ("4h 13p".into(), "2 ngày 3h".into(), "1,5".into()));
    }
}
