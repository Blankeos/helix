use helix_stdx::rope::RopeSliceExt;

use crate::graphemes::{
    nth_next_folded_grapheme_boundary, nth_next_grapheme_boundary,
    nth_prev_folded_grapheme_boundary, nth_prev_grapheme_boundary,
};
use crate::movement::Direction;
use crate::text_folding::{ropex::RopeSliceFoldExt, FoldAnnotations};
use crate::RopeSlice;

// TODO: switch to std::str::Pattern when it is stable.
pub trait CharMatcher {
    fn char_match(&self, ch: char) -> bool;
}

impl CharMatcher for char {
    fn char_match(&self, ch: char) -> bool {
        *self == ch
    }
}

impl<F: Fn(&char) -> bool> CharMatcher for F {
    fn char_match(&self, ch: char) -> bool {
        (*self)(&ch)
    }
}

pub trait GraphemeMatcher {
    fn grapheme_match(&self, g: RopeSlice) -> bool;
}

impl GraphemeMatcher for char {
    fn grapheme_match(&self, g: RopeSlice) -> bool {
        g == RopeSlice::from(self.encode_utf8(&mut [0; 4]) as &str)
    }
}

impl<F: Fn(RopeSlice) -> bool> GraphemeMatcher for F {
    fn grapheme_match(&self, g: RopeSlice) -> bool {
        (*self)(g)
    }
}

// Finds the positions of the nth matching character in given direction
// starting from the pos gap-index (see Range struct for explanation)
pub fn find_nth_char<M: CharMatcher>(
    mut n: usize,
    text: RopeSlice,
    char_matcher: M,
    mut pos: usize,
    direction: Direction,
) -> Option<usize> {
    if n == 0 {
        return None;
    }

    let mut chars = text.get_chars_at(pos)?;

    match direction {
        Direction::Forward => loop {
            let c = chars.next()?;
            if char_matcher.char_match(c) {
                n -= 1;
                if n == 0 {
                    return Some(pos);
                }
            }
            pos += 1;
        },
        Direction::Backward => loop {
            let c = chars.prev()?;
            pos -= 1;
            if char_matcher.char_match(c) {
                n -= 1;
                if n == 0 {
                    return Some(pos);
                }
            }
        },
    };
}

pub fn find_nth_next(
    text: RopeSlice,
    matcher: impl GraphemeMatcher,
    pos: usize,
    mut n: usize,
) -> Option<usize> {
    if n == 0 {
        return None;
    }

    let mut count = 0;
    for (i, g) in text.graphemes_at(pos).skip(1).enumerate() {
        if matcher.grapheme_match(g) {
            count = i + 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }

    (n == 0).then(|| nth_next_grapheme_boundary(text, pos, count))
}

pub fn find_nth_prev(
    text: RopeSlice,
    matcher: impl GraphemeMatcher,
    pos: usize,
    mut n: usize,
) -> Option<usize> {
    if n == 0 {
        return None;
    }

    let mut count = 0;
    for (i, g) in text.graphemes_at(pos).reversed().enumerate() {
        if matcher.grapheme_match(g) {
            count = i + 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }

    (n == 0).then(|| (nth_prev_grapheme_boundary(text, pos, count)))
}

pub fn find_folded_nth_next(
    text: RopeSlice,
    annotations: &FoldAnnotations,
    matcher: impl GraphemeMatcher,
    pos: usize,
    mut n: usize,
) -> Option<usize> {
    if n == 0 {
        return None;
    }

    let mut count = 0;
    for (i, g) in text
        .folded_graphemes_at(annotations, text.char_to_byte(pos))
        .skip(1)
        .enumerate()
    {
        if matcher.grapheme_match(g) {
            count = i + 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }

    (n == 0).then(|| nth_next_folded_grapheme_boundary(text, annotations, pos, count))
}

pub fn find_folded_nth_prev(
    text: RopeSlice,
    annotations: &FoldAnnotations,
    matcher: impl GraphemeMatcher,
    pos: usize,
    mut n: usize,
) -> Option<usize> {
    if n == 0 {
        return None;
    }

    let mut count = 0;
    for (i, g) in text
        .folded_graphemes_at(annotations, text.char_to_byte(pos))
        .reversed()
        .enumerate()
    {
        if matcher.grapheme_match(g) {
            count = i + 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }

    (n == 0).then(|| nth_prev_folded_grapheme_boundary(text, annotations, pos, count))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::movement::Direction;

    #[test]
    fn test_find_nth_char() {
        let text = RopeSlice::from("aa ⌚aa \r\n aa");

        // Forward direction
        assert_eq!(find_nth_char(1, text, 'a', 5, Direction::Forward), Some(5));
        assert_eq!(find_nth_char(2, text, 'a', 5, Direction::Forward), Some(10));
        assert_eq!(find_nth_char(3, text, 'a', 5, Direction::Forward), Some(11));
        assert_eq!(find_nth_char(4, text, 'a', 5, Direction::Forward), None);

        // Backward direction
        assert_eq!(find_nth_char(1, text, 'a', 5, Direction::Backward), Some(4));
        assert_eq!(find_nth_char(2, text, 'a', 5, Direction::Backward), Some(1));
        assert_eq!(find_nth_char(3, text, 'a', 5, Direction::Backward), Some(0));
        assert_eq!(find_nth_char(4, text, 'a', 5, Direction::Backward), None);

        // Edge cases
        assert_eq!(find_nth_char(0, text, 'a', 5, Direction::Forward), None); // n = 0
        assert_eq!(find_nth_char(1, text, 'x', 5, Direction::Forward), None); // Not found
        assert_eq!(find_nth_char(1, text, 'a', 20, Direction::Forward), None); // Beyond text
        assert_eq!(find_nth_char(1, text, 'a', 0, Direction::Backward), None); // At start going backward
    }

    #[test]
    fn find_folded_prev_across_closed_fold_no_panic() {
        use crate::text_folding::{FoldAnnotations, FoldContainer, FoldObject};
        use crate::Rope;

        // Multi-byte graphemes + a closed fold: FoldedTextItems used to advance
        // the byte cursor by 1 and/or resume past EOF, panicking inside
        // unicode-segmentation when FZ walked folded_graphemes.
        let rope = Rope::from_str("héader…\nline2\nline3");
        let text = rope.slice(..);
        let header = text.line_to_char(0);
        let start = text.line_to_char(1);
        let end = text.len_chars() - 1;
        let points = vec![crate::text_folding::Fold::new_points(
            text,
            FoldObject::TextObject("fold"),
            header,
            &(start..=end),
        )];
        let container = FoldContainer::from(text, points);
        let annotations = FoldAnnotations::new(Some(&container));

        let forward: Vec<_> = text.folded_graphemes(&annotations).map(|g| g.to_string()).collect();
        let annotations2 = FoldAnnotations::new(Some(&container));
        let backward: Vec<_> = text
            .folded_graphemes_at(&annotations2, text.len_bytes())
            .reversed()
            .map(|g| g.to_string())
            .collect();
        assert!(!forward.is_empty(), "forward walk yielded nothing");
        assert_eq!(
            forward.len(),
            backward.len(),
            "forward={forward:?} backward={backward:?}"
        );

        // FZ-style search from EOF must not panic.
        let _ = find_folded_nth_prev(text, &annotations, 'Z', text.len_chars(), 1);
        let _ = find_folded_nth_prev(text, &annotations, 'l', text.len_chars(), 1);
        let _ = find_folded_nth_next(text, &annotations, 'l', 0, 1);
        let _ = find_folded_nth_prev(text, &annotations, 'é', text.len_chars(), 1);
    }

    #[test]
    fn find_folded_prev_across_crlf_fold_no_panic() {
        use crate::text_folding::{FoldAnnotations, FoldContainer, FoldObject};
        use crate::Rope;

        let rope = Rope::from_str("line1\r\nline2\r\nline3\r\n");
        let text = rope.slice(..);
        let header = text.line_to_char(0);
        let start = text.line_to_char(1);
        let end = text.line_to_char(2) + text.line(2).len_chars() - 1;
        let points = vec![crate::text_folding::Fold::new_points(
            text,
            FoldObject::TextObject("fold"),
            header,
            &(start..=end),
        )];
        let container = FoldContainer::from(text, points);
        let annotations = FoldAnnotations::new(Some(&container));

        let _forward: Vec<_> = text.folded_graphemes(&annotations).map(|g| g.to_string()).collect();
        let _backward: Vec<_> = text
            .folded_graphemes_at(&annotations, text.len_bytes())
            .reversed()
            .map(|g| g.to_string())
            .collect();
        let _ = find_folded_nth_prev(text, &annotations, 'Z', text.len_chars(), 1);
    }
}
