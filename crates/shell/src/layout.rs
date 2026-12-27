//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::{Ctx, Dock};
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::Island;
use smooth_core::layout::{before, fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    // The same row stands upright on an upright bar.
    let dock = ctx.dock;
    let whole = dock.along((ctx.w, ctx.h));
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { dock.along(bar::size(st, sh, *ctx, *i)) } }).collect();
    // The apps take what the others leave.
    let n = st.tasks.len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, whole - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = dock.along(bar::size(st, sh, *ctx, Island::Apps));
    }
    let grown_by = grown.map_or(0.0, |g| dock.along(g.1));
    // In the corner the status stands on its own, and the row has to end before it.
    let corner = items.iter().position(|i| i.kind == Island::Status).filter(|_| st.cfg.bar.status_in_corner).map(|k| {
        let w = items.remove(k).w;
        let w = grown.filter(|g| g.0 == Island::Status).map_or(w, |_| grown_by);
        Placed { kind: Island::Status, x: (whole - MARGIN - w).max(MARGIN), w }
    });
    let mut placed = row(&items, whole, GAP);
    if let Some((i, _)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, grown_by, hold, whole, GAP, MARGIN);
    }
    if let Some(c) = corner {
        placed = before(&placed, Island::Pill, c.x - GAP, MARGIN);
        // Only a panel on a narrow screen can leave no room for it.
        if placed.last().is_none_or(|p| p.x + p.w <= c.x) {
            placed.push(c);
        }
    }
    let half = bar::PILL_H / 2.0;
    let place = |p: Placed<Island>| {
        let rest = match p.kind {
            Island::Pill => bar::PILL_H,
            _ if dock.upright() => bar::V,
            _ => bar::H,
        };
        let h = match grown {
            Some((i, s)) if i == p.kind => across(dock, s),
            _ if p.kind == Island::Pill => across(dock, bar::size(st, sh, *ctx, Island::Pill)),
            _ => rest,
        };
        // Panels grow away from the edge.
        let r = match dock {
            Dock::Bottom => rect(p.x, ctx.h - MARGIN - half + rest / 2.0 - h, p.w, h),
            Dock::Top => rect(p.x, MARGIN + half - rest / 2.0, p.w, h),
            Dock::Right => rect(ctx.w - MARGIN - half + rest / 2.0 - h, p.x, h, p.w),
        };
        (p.kind, r)
    };
    placed.into_iter().map(place).collect()
}

fn across(dock: Dock, (w, h): (f32, f32)) -> f32 {
    dock.along((h, w))
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let deep = MARGIN + bar::PILL_H - 3.0;
    let (x, y) = match ctx.dock {
        Dock::Bottom => (from.cx() - s.0 / 2.0, from.y.min(ctx.h - deep) - gap - s.1),
        Dock::Top => (from.cx() - s.0 / 2.0, from.bottom().max(deep) + gap),
        Dock::Right => (from.x.min(ctx.w - deep) - gap - s.0, from.cy() - s.1 / 2.0),
    };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (on, edge) = match ctx.dock {
        Dock::Bottom => (y > ctx.h - STRIP, (x, ctx.h - STRIP)),
        Dock::Top => (y < STRIP, (x, STRIP)),
        Dock::Right => (x > ctx.w - STRIP, (ctx.w - STRIP, y)),
    };
    if on {
        return above(ctx, rect(edge.0, edge.1, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, vietnamese: false };
        (Ctx { apps: 0, monitor: 0, dock: Dock::Bottom, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn the_status_can_sit_in_the_corner() {
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for all in [false, true] {
                let mut st = screen(w, h).1;
                if all {
                    st.cfg.bar.order = Island::ALL.to_vec();
                }
                let place = |st: &State, grown| islands(st, &sh, &mut screen(w, h).0, grown);
                let middle = place(&st, None);
                st.cfg.bar.status_in_corner = true;
                let rest = place(&st, None);
                assert_eq!(rest.len(), middle.len(), "the corner costs no island");
                for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                    let v = place(&st, grown);
                    let (last, row) = v.split_last().unwrap();
                    assert!(last.0 == Island::Status && (last.1.right() - (w - MARGIN)).abs() < 0.01, "{last:?} on {w}");
                    assert!(row.iter().any(|i| i.0 == Island::Pill) && row[0].1.x >= MARGIN, "{row:?} on {w}");
                    assert!(v.windows(2).all(|p| p[1].1.x - p[0].1.right() >= GAP - 1.0), "{v:?} on {w}");
                    if let Some((i, s)) = grown {
                        let r = v.iter().find(|x| x.0 == i).unwrap().1;
                        assert_eq!((r.w, r.h), s);
                    }
                }
                if w == 1920.0 && !all {
                    assert_eq!(place(&st, Some((Island::Pill, (456.0, 700.0)))).len(), rest.len(), "they move over before one is left out");
                }
                // With room to spare the others stay in the middle, also while a panel is open in the corner.
                if w == 2560.0 && !all {
                    let row = &rest[..rest.len() - 1];
                    assert!((row[0].1.x - (w - row[row.len() - 1].1.right())).abs() <= 1.0, "{row:?}");
                    assert_eq!(place(&st, Some((Island::Status, (384.0, 500.0))))[..row.len()], *row);
                }
            }
        }
    }
    #[test]
    fn an_upright_bar_stands_at_the_right_edge() {
        let sh = shared();
        let (w, h) = (1440.0, 2560.0);
        let mut st = screen(w, h).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        st.cfg.bar.status_in_corner = true;
        let place = |grown| islands(&st, &sh, &mut Ctx { dock: Dock::Right, ..screen(w, h).0 }, grown);
        let rest = place(None);
        assert_eq!(rest.len(), Island::ALL.len(), "there is room for all of them");
        for (i, r) in &rest {
            assert!(r.x >= w - STRIP && r.right() <= w - MARGIN && r.h >= r.w * 0.8, "{i:?} {r:?}");
        }
        for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
            let v = place(grown);
            let last = v.last().unwrap();
            assert!(last.0 == Island::Status && (last.1.bottom() - (h - MARGIN)).abs() < 0.01, "{last:?}");
            assert!(v.windows(2).all(|p| p[1].1.y - p[0].1.bottom() >= GAP - 1.0), "{v:?}");
            assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w - MARGIN && r.y >= MARGIN - 0.01), "{v:?}");
            if let Some((i, s)) = grown {
                let r = v.iter().find(|x| x.0 == i).unwrap().1;
                assert_eq!((r.w, r.h), s);
            }
        }
        // A short screen gives up widgets, never these.
        let few = islands(&st, &sh, &mut Ctx { dock: Dock::Right, ..screen(1366.0, 768.0).0 }, None);
        for must in [Island::Pill, Island::Status, Island::Apps] {
            assert!(few.iter().any(|i| i.0 == must), "{must:?}");
        }
        let ctx = Ctx { dock: Dock::Right, ..screen(w, h).0 };
        for y in [0.0, 1200.0, h] {
            for r in [above(ctx, rect(1390.0, y, 40.0, 40.0), (400.0, 600.0), 10.0), at(ctx, w - 5.0, y, (200.0, 300.0))] {
                assert!(r.right() < w - STRIP + 4.0 && r.x >= MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?}");
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let ctx = screen(1366.0, 768.0).0;
        for x in [0.0, 700.0, 1366.0] {
            let r = above(ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
