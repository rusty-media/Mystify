//! Safe area of the window, from what Android reports in pixels.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use crate::geometry::Insets;

/// Insets given as distances in pixels from the edges, in points.
pub(crate) fn from_edges(left: i32, top: i32, right: i32, bottom: i32, ppp: f32) -> Insets {
    let pt = |px: i32| px.max(0) as f32 / ppp.max(0.01);
    Insets { left: pt(left), top: pt(top), right: pt(right), bottom: pt(bottom) }
}

/// Insets from the content rectangle of the activity, the part of a window of `size` pixels that is
/// not under the system. Its edges are coordinates in the window, so the right and bottom ones count
/// from the other side. An empty rectangle, which is what Android says before it has laid out the
/// window, means no insets.
pub(crate) fn from_content_rect(rect: (i32, i32, i32, i32), size: (u32, u32), ppp: f32) -> Insets {
    let (left, top, right, bottom) = rect;
    if right <= left || bottom <= top {
        return Insets::default();
    }
    from_edges(left, top, size.0 as i32 - right, size.1 as i32 - bottom, ppp)
}

/// The largest of each edge.
pub(crate) fn union(a: Insets, b: Insets) -> Insets {
    Insets { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_become_points() {
        let i = from_edges(0, 132, 0, 66, 2.75);
        assert_eq!((i.left, i.top, i.right, i.bottom), (0.0, 48.0, 0.0, 24.0));
        assert_eq!(from_edges(-5, 0, 0, 0, 2.0).left, 0.0, "never negative");
    }

    #[test]
    fn content_rect_counts_from_both_sides() {
        // A 1080x2400 window with a status bar of 96 pixels and a navigation bar of 144.
        let i = from_content_rect((0, 96, 1080, 2256), (1080, 2400), 3.0);
        assert_eq!((i.left, i.top, i.right, i.bottom), (0.0, 32.0, 0.0, 48.0));
        // Landscape, with a cutout on the left.
        let i = from_content_rect((90, 0, 2400, 1080), (2400, 1080), 3.0);
        assert_eq!((i.left, i.top, i.right, i.bottom), (30.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn a_rect_that_is_not_laid_out_yet_gives_nothing() {
        assert_eq!(from_content_rect((0, 0, 0, 0), (1080, 2400), 3.0), Insets::default());
        // A rectangle larger than the window does not make negative insets.
        assert_eq!(from_content_rect((0, 0, 2000, 3000), (1080, 2400), 3.0), Insets::default());
    }

    #[test]
    fn the_union_takes_the_larger_edges() {
        let a = Insets { left: 0.0, top: 24.0, right: 0.0, bottom: 10.0 };
        let b = Insets { left: 8.0, top: 12.0, right: 0.0, bottom: 34.0 };
        assert_eq!(union(a, b), Insets { left: 8.0, top: 24.0, right: 0.0, bottom: 34.0 });
    }
}
