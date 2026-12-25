//! The parts of the quick settings and their order, `[quick] tiles` in the settings.
use crate::{rect, Rect};

/// Parts of one kind stand together, in this order of kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Two in a row, with a state and a way to more.
    Wide,
    Slider,
    /// Four in a row.
    Small,
}
/// Every part there is. The first `FIRST` are there until somebody arranges them.
pub const ALL: [(&str, Kind); 20] = [
    ("wifi", Kind::Wide),
    ("bluetooth", Kind::Wide),
    ("sound", Kind::Wide),
    ("power", Kind::Wide),
    ("brightness", Kind::Slider),
    ("volume", Kind::Slider),
    ("quiet", Kind::Small),
    ("focus", Kind::Small),
    ("theme", Kind::Small),
    ("screenshot", Kind::Small),
    ("picker", Kind::Small),
    ("night", Kind::Small),
    ("cast", Kind::Small),
    ("access", Kind::Small),
    ("clipboard", Kind::Small),
    ("display", Kind::Small),
    ("tasks", Kind::Small),
    ("lock", Kind::Small),
    ("keyboard", Kind::Small),
    ("speakers", Kind::Small),
];
pub const FIRST: usize = 14;

pub fn kind(name: &str) -> Option<Kind> {
    ALL.iter().find(|t| t.0 == name).map(|t| t.1)
}
pub fn first() -> Vec<String> {
    ALL[..FIRST].iter().map(|t| t.0.into()).collect()
}
/// Each once, and none that does not exist.
pub fn repair(row: &mut Vec<String>) {
    let mut seen = vec![];
    row.retain(|r| {
        let new = kind(r).is_some() && !seen.contains(r);
        seen.push(r.clone());
        new
    });
}
/// Put one where another of its kind is; the others move up. It may be new there.
pub fn onto(row: &mut Vec<String>, name: &str, other: &str) {
    if name == other || kind(name) != kind(other) {
        return;
    }
    let Some(to) = row.iter().position(|r| r == other) else { return };
    row.retain(|r| r != name);
    row.insert(to.min(row.len()), name.into());
}
/// Hide it, or bring it back at the end of its kind.
pub fn switch(row: &mut Vec<String>, name: &str) {
    if row.iter().any(|r| r == name) {
        row.retain(|r| r != name);
    } else if kind(name).is_some() {
        row.push(name.into());
    }
}

const GAP: f32 = 8.0;
/// Where the parts go in a panel of width `w`, and how high that is with the space below.
pub fn place<'a>(names: &[&'a str], w: f32) -> (Vec<(&'a str, Rect)>, f32) {
    let (mut out, mut y) = (vec![], 0.0);
    for (k, cols, h, gap) in [(Kind::Wide, 2, 62.0, GAP), (Kind::Slider, 1, 38.0, 10.0), (Kind::Small, 4, 66.0, GAP)] {
        let v: Vec<_> = names.iter().filter(|n| kind(n) == Some(k)).collect();
        for row in v.chunks(cols) {
            // A wide one without a neighbour takes the whole row.
            let n = if k == Kind::Wide { row.len() } else { cols };
            out.extend(row.iter().zip(rect(0.0, y, w, h).columns(n, GAP)).map(|(n, r)| (**n, r)));
            y += h + gap;
        }
        if !v.is_empty() {
            y += 12.0 - gap;
        }
    }
    (out, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    #[test]
    fn parts_move_within_their_kind() {
        let mut r = row("wifi sound quiet focus theme cast");
        onto(&mut r, "quiet", "theme");
        assert_eq!(r, row("wifi sound focus theme quiet cast"));
        onto(&mut r, "cast", "focus");
        assert_eq!(r, row("wifi sound cast focus theme quiet"));
        onto(&mut r, "wifi", "cast");
        onto(&mut r, "lock", "night");
        assert_eq!(r, row("wifi sound cast focus theme quiet"));
        onto(&mut r, "lock", "focus");
        switch(&mut r, "sound");
        switch(&mut r, "volume");
        switch(&mut r, "nonsense");
        assert_eq!(r, row("wifi cast lock focus theme quiet volume"));
    }
    #[test]
    fn a_bad_row_is_put_right() {
        let mut r = row("wifi nonsense wifi cast");
        repair(&mut r);
        assert_eq!(r, row("wifi cast"));
    }
    #[test]
    fn nothing_overlaps() {
        let all: Vec<_> = ALL.iter().map(|t| t.0).collect();
        for n in 0..=all.len() {
            let (v, h) = place(&all[..n], 352.0);
            assert_eq!(v.len(), n);
            for (i, a) in v.iter().enumerate() {
                assert!(a.1.x >= 0.0 && a.1.right() <= 352.5 && a.1.bottom() <= h, "{a:?}");
                assert!(v[..i].iter().all(|b| b.1.right() <= a.1.x || b.1.bottom() <= a.1.y), "{a:?}");
            }
        }
        assert_eq!(place(&["wifi", "sound", "power"], 352.0).0[2].1.w, 352.0);
        assert_eq!(place(&[], 352.0).1, 0.0);
    }
}
