//! The virtual list (from the UI spike): only the rows in view, and a few around them, are in the page. Rows may differ
//! in height (day headings, compact and comfortable rows, a conversation's messages), so the list keeps each entry's
//! top as a running sum and finds the entries in view by binary search.

use std::ops::Range;

/// Entries drawn beyond each edge of the view, so a quick scroll does not show a gap.
pub const OVERSCAN: usize = 6;

/// The entries to draw for rows of one height `row_h`.
pub fn visible_range(scroll_top: f64, viewport_h: f64, row_h: f64, len: usize, overscan: usize) -> Range<usize> {
    if len == 0 || row_h <= 0.0 {
        return 0..0;
    }
    let first = ((scroll_top.max(0.0) / row_h).floor() as usize).min(len - 1);
    let count = (viewport_h.max(0.0) / row_h).ceil() as usize;
    first.saturating_sub(overscan)..(first + count + overscan).min(len)
}

/// The tops of entries of the given heights, and the total height after the last: `tops.len() == heights.len() + 1`.
pub fn tops(heights: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut tops = vec![0.0];
    let mut y = 0.0;
    for h in heights {
        y += h;
        tops.push(y);
    }
    tops
}

/// The entries to draw, for entries whose tops are `tops` (from [`tops`]).
pub fn visible_span(tops: &[f64], scroll_top: f64, viewport_h: f64, overscan: usize) -> Range<usize> {
    let len = tops.len().saturating_sub(1);
    if len == 0 {
        return 0..0;
    }
    // The entry whose top is the last at or above the edge; the first entry whose top is at or below the bottom ends it.
    let first = tops[..len].partition_point(|t| *t <= scroll_top.max(0.0)).saturating_sub(1);
    let bottom = scroll_top.max(0.0) + viewport_h.max(0.0);
    let end = tops[..len].partition_point(|t| *t < bottom).max(first + 1);
    first.saturating_sub(overscan)..(end + overscan).min(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_range_at_top() {
        assert_eq!(visible_range(0.0, 760.0, 76.0, 10_000, 5), 0..15);
    }

    #[test]
    fn visible_range_in_middle() {
        assert_eq!(visible_range(76.0 * 500.0, 760.0, 76.0, 10_000, 5), 495..515);
    }

    #[test]
    fn visible_range_clamped_at_end() {
        assert_eq!(visible_range(76.0 * 9_995.0, 760.0, 76.0, 10_000, 5), 9_990..10_000);
        assert_eq!(visible_range(0.0, 760.0, 76.0, 0, 5), 0..0);
    }

    #[test]
    fn visible_span_follows_mixed_heights() {
        // A heading (30), three rows (80), a heading, rows again.
        let t = tops([30.0, 80.0, 80.0, 80.0, 30.0, 80.0, 80.0]);
        assert_eq!(t, vec![0.0, 30.0, 110.0, 190.0, 270.0, 300.0, 380.0, 460.0]);
        assert_eq!(visible_span(&t, 0.0, 100.0, 0), 0..2);
        // Scrolled into the second row (110..190): from it to the heading the bottom edge (280) cuts (270..300).
        assert_eq!(visible_span(&t, 120.0, 160.0, 0), 2..5);
        assert_eq!(visible_span(&t, 120.0, 160.0, 1), 1..6);
        assert_eq!(visible_span(&t, 110.0, 80.0, 0), 2..3);
        // Past the end (the list got shorter): the last entries, not nothing.
        assert_eq!(visible_span(&t, 5_000.0, 100.0, 0), 6..7);
        assert_eq!(visible_span(&tops(std::iter::empty()), 0.0, 100.0, 2), 0..0);
    }

    #[test]
    fn visible_span_of_ten_thousand_rows_stays_small() {
        let t = tops((0..10_000).map(|i| if i % 50 == 0 { 30.0 } else { 78.0 }));
        let span = visible_span(&t, 400_000.0, 900.0, OVERSCAN);
        assert!(span.len() < 30, "{span:?}");
        assert!(t[span.start] <= 400_000.0 && t[span.end] >= 400_900.0, "{span:?}");
    }
}
