//! What stands next to the clock: a row of names in the order the user gave them.

/// Always there, so that the row never becomes empty.
pub const CLOCK: &str = "clock";
/// What can stand there besides the icons of programs.
pub const OWN: [&str; 6] = ["weather", BACKGROUND, "network", "sound", "battery", CLOCK];
/// The arrow that opens the list of programs in the background.
pub const BACKGROUND: &str = "background";
const TRAY: &str = "tray:";

/// A name for the icon each program has in the notification area, given the programs in their order.
/// It has to be the same tomorrow, so it is made of the program and not of the window.
pub fn names(programs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in programs {
        let first = format!("{TRAY}{}", p.to_lowercase());
        let n = (1..).map(|n| if n == 1 { first.clone() } else { format!("{first}#{n}") }).find(|n| !out.contains(n));
        out.extend(n);
    }
    out
}
/// The program behind a name; `None` for our own things.
pub fn program(name: &str) -> Option<&str> {
    name.strip_prefix(TRAY)
}
/// Icons stand closer together than words.
pub fn is_icon(name: &str) -> bool {
    matches!(name, BACKGROUND | "network" | "sound" | "battery") || program(name).is_some()
}

/// Put it before another one, or at the end. It may be new there.
pub fn put(row: &mut Vec<String>, name: &str, before: Option<&str>) {
    if before == Some(name) {
        return;
    }
    row.retain(|r| r != name);
    let at = before.and_then(|b| row.iter().position(|r| r == b)).unwrap_or(row.len());
    row.insert(at, name.into());
}
pub fn take(row: &mut Vec<String>, name: &str) {
    if name != CLOCK {
        row.retain(|r| r != name);
    }
}
/// Each once, and the clock among them.
pub fn repair(row: &mut Vec<String>) {
    let mut seen = vec![];
    row.retain(|r| {
        let new = !seen.contains(r) && (OWN.contains(&r.as_str()) || program(r).is_some_and(|p| !p.is_empty()));
        seen.push(r.clone());
        new
    });
    if !row.iter().any(|r| r == CLOCK) {
        row.push(CLOCK.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    #[test]
    fn names_stay_and_differ() {
        assert_eq!(names(&row("EVKey64 Steam EVKey64 steam")), row("tray:evkey64 tray:steam tray:evkey64#2 tray:steam#2"));
        assert_eq!((program("tray:steam"), program("clock")), (Some("steam"), None));
    }
    #[test]
    fn moves_and_adds() {
        let mut r = row("weather network sound clock");
        put(&mut r, "tray:evkey64", Some("sound"));
        assert_eq!(r, row("weather network tray:evkey64 sound clock"));
        put(&mut r, "weather", None);
        assert_eq!(r, row("network tray:evkey64 sound clock weather"));
        put(&mut r, "sound", Some("sound"));
        put(&mut r, "sound", Some("gone"));
        assert_eq!(r, row("network tray:evkey64 clock weather sound"));
        take(&mut r, "tray:evkey64");
        take(&mut r, CLOCK);
        assert_eq!(r, row("network clock weather sound"));
    }
    #[test]
    fn a_bad_row_is_put_right() {
        let mut r = row("network nonsense network tray: tray:steam");
        repair(&mut r);
        assert_eq!(r, row("network tray:steam clock"));
    }
}
