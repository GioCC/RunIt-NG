//! Pure hit-testing of the edge trigger strips (no WinAPI, unit-tested).

use crate::config::Region;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Which hot region (if any) contains the point. Each monitor contributes its own 8 strips of
/// `edge` pixels, each covering half of an edge (as in the original: `left.top` = top half of
/// the left edge, etc.). Corner pixels belong to the half that touches the corner.
pub fn region_at(x: i32, y: i32, monitors: &[Rect], edge: i32) -> Option<Region> {
    let edge = edge.max(1);
    for m in monitors.iter().filter(|m| m.contains(x, y)) {
        let (w, h) = (m.right - m.left, m.bottom - m.top);
        let (lx, ly) = (x - m.left, y - m.top);
        let top_half = ly < h / 2;
        let left_half = lx < w / 2;
        if lx < edge {
            return Some(if top_half { Region::LeftTop } else { Region::LeftBottom });
        }
        if lx >= w - edge {
            return Some(if top_half { Region::RightTop } else { Region::RightBottom });
        }
        if ly < edge {
            return Some(if left_half { Region::TopLeft } else { Region::TopRight });
        }
        if ly >= h - edge {
            return Some(if left_half { Region::BottomLeft } else { Region::BottomRight });
        }
    }
    None
}

/// The strip of `t` pixels covering a region on a monitor (inverse of `region_at`).
/// The title-bar region has no strip.
pub fn region_rect(r: Region, m: &Rect, t: i32) -> Option<Rect> {
    let (w, h) = (m.right - m.left, m.bottom - m.top);
    let (mx, my) = (m.left + w / 2, m.top + h / 2);
    let rc = |left, top, right, bottom| Some(Rect { left, top, right, bottom });
    match r {
        Region::LeftTop => rc(m.left, m.top, m.left + t, my),
        Region::LeftBottom => rc(m.left, my, m.left + t, m.bottom),
        Region::TopLeft => rc(m.left, m.top, mx, m.top + t),
        Region::TopRight => rc(mx, m.top, m.right, m.top + t),
        Region::RightTop => rc(m.right - t, m.top, m.right, my),
        Region::RightBottom => rc(m.right - t, my, m.right, m.bottom),
        Region::BottomLeft => rc(m.left, m.bottom - t, mx, m.bottom),
        Region::BottomRight => rc(mx, m.bottom - t, m.right, m.bottom),
        Region::Caption => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M1: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const M2: Rect = Rect { left: 1920, top: 0, right: 3840, bottom: 1080 };

    #[test]
    fn edges_of_primary() {
        let ms = [M1];
        assert_eq!(region_at(0, 10, &ms, 1), Some(Region::LeftTop));
        assert_eq!(region_at(0, 900, &ms, 1), Some(Region::LeftBottom));
        assert_eq!(region_at(1919, 10, &ms, 1), Some(Region::RightTop));
        assert_eq!(region_at(1919, 900, &ms, 1), Some(Region::RightBottom));
        assert_eq!(region_at(100, 0, &ms, 1), Some(Region::TopLeft));
        assert_eq!(region_at(1500, 0, &ms, 1), Some(Region::TopRight));
        assert_eq!(region_at(100, 1079, &ms, 1), Some(Region::BottomLeft));
        assert_eq!(region_at(1500, 1079, &ms, 1), Some(Region::BottomRight));
        assert_eq!(region_at(500, 500, &ms, 1), None);
        assert_eq!(region_at(1, 500, &ms, 1), None);
        assert_eq!(region_at(2, 900, &ms, 3), Some(Region::LeftBottom));
    }

    #[test]
    fn second_monitor_and_outside() {
        let ms = [M1, M2];
        assert_eq!(region_at(3839, 10, &ms, 1), Some(Region::RightTop));
        assert_eq!(region_at(1920, 900, &ms, 1), Some(Region::LeftBottom));
        assert_eq!(region_at(-5, 10, &ms, 1), None);
    }

    #[test]
    fn strips_match_hit_test() {
        let ms = [M1, M2];
        for m in &ms {
            for r in Region::ALL {
                let Some(rc) = region_rect(r, m, 8) else {
                    assert_eq!(r, Region::Caption);
                    continue;
                };
                // the centre of each strip belongs to the same region
                let (cx, cy) = ((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2);
                assert_eq!(region_at(cx, cy, &ms, 8), Some(r), "{r:?}");
            }
        }
    }
}
