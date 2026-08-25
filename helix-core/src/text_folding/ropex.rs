//! Implements fold-oriented methods for `RopeSlice`.

use crate::ropey::iter::{Chars, Lines};
use crate::RopeSlice;

use helix_stdx::rope::{RopeGraphemes, RopeSliceExt};

use super::FoldAnnotations;

pub trait RopeSliceFoldExt<'a> {
    /// Similar to the native `chars` method.
    fn folded_chars(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedChars<'a>;

    /// Similar to the extended `graphemes` method in the `RopeSliceExt` trait.
    fn folded_graphemes(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedGraphemes<'a>;

    /// Similar to the native `lines` method.
    fn folded_lines(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedLines<'a>;

    /// Similar to the native `chars_at` method.
    fn folded_chars_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
    ) -> FoldedChars<'a>;

    /// Similar to the extended `graphemes_at` method in the `RopeSliceExt` trait.
    fn folded_graphemes_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        byte_idx: usize,
    ) -> FoldedGraphemes<'a>;

    /// Similar to the native `lines_at` method.
    fn folded_lines_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
    ) -> FoldedLines<'a>;

    fn next_folded_char(&self, annotations: &'a FoldAnnotations<'a>, char_idx: usize) -> usize;
    fn next_folded_grapheme(&self, annotations: &'a FoldAnnotations<'a>, byte_idx: usize) -> usize;
    fn next_folded_line(&self, annotations: &'a FoldAnnotations<'a>, line_idx: usize) -> usize;
    fn prev_folded_char(&self, annotations: &'a FoldAnnotations<'a>, char_idx: usize) -> usize;
    fn prev_folded_grapheme(&self, annotations: &'a FoldAnnotations<'a>, byte_idx: usize) -> usize;
    fn prev_folded_line(&self, annotations: &'a FoldAnnotations<'a>, line_idx: usize) -> usize;
    fn nth_next_folded_char(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
        count: usize,
    ) -> usize;
    fn nth_next_folded_grapheme(
        &self,
        annotatins: &'a FoldAnnotations<'a>,
        byte_idx: usize,
        count: usize,
    ) -> usize;
    fn nth_next_folded_line(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
        count: usize,
    ) -> usize;
    fn nth_prev_folded_char(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
        count: usize,
    ) -> usize;
    fn nth_prev_folded_grapheme(
        &self,
        annotatins: &'a FoldAnnotations<'a>,
        byte_idx: usize,
        count: usize,
    ) -> usize;
    fn nth_prev_folded_line(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
        count: usize,
    ) -> usize;
}

impl<'a> RopeSliceFoldExt<'a> for RopeSlice<'a> {
    fn folded_chars(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedChars<'a> {
        FoldedChars {
            inner: FoldedTextItems::new(*self, annotations, 0),
        }
    }

    fn folded_graphemes(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedGraphemes<'a> {
        FoldedGraphemes {
            inner: FoldedTextItems::new(*self, annotations, 0),
        }
    }

    fn folded_lines(&self, annotations: &'a FoldAnnotations<'a>) -> FoldedLines<'a> {
        FoldedLines {
            inner: FoldedTextItems::new(*self, annotations, 0),
        }
    }

    fn folded_chars_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
    ) -> FoldedChars<'a> {
        FoldedChars {
            inner: FoldedTextItems::new(*self, annotations, char_idx),
        }
    }

    fn folded_graphemes_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        byte_idx: usize,
    ) -> FoldedGraphemes<'a> {
        FoldedGraphemes {
            inner: FoldedTextItems::new(*self, annotations, byte_idx),
        }
    }

    fn folded_lines_at(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
    ) -> FoldedLines<'a> {
        FoldedLines {
            inner: FoldedTextItems::new(*self, annotations, line_idx),
        }
    }

    fn next_folded_char(&self, annotations: &'a FoldAnnotations<'a>, char_idx: usize) -> usize {
        self.nth_next_folded_char(annotations, char_idx, 1)
    }

    fn next_folded_grapheme(&self, annotations: &'a FoldAnnotations<'a>, byte_idx: usize) -> usize {
        self.nth_next_folded_grapheme(annotations, byte_idx, 1)
    }

    fn next_folded_line(&self, annotations: &'a FoldAnnotations<'a>, line_idx: usize) -> usize {
        self.nth_next_folded_line(annotations, line_idx, 1)
    }

    fn prev_folded_char(&self, annotations: &'a FoldAnnotations<'a>, char_idx: usize) -> usize {
        self.nth_prev_folded_char(annotations, char_idx, 1)
    }

    fn prev_folded_grapheme(&self, annotations: &'a FoldAnnotations<'a>, byte_idx: usize) -> usize {
        self.nth_prev_folded_grapheme(annotations, byte_idx, 1)
    }

    fn prev_folded_line(&self, annotations: &'a FoldAnnotations<'a>, line_idx: usize) -> usize {
        self.nth_prev_folded_line(annotations, line_idx, 1)
    }

    fn nth_next_folded_char(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
        mut count: usize,
    ) -> usize {
        if count == 0 {
            return char_idx;
        }

        let mut chars = self.folded_chars_at(annotations, char_idx);

        // consume the initial char
        chars.next();

        // the initial char can be folded
        if chars.last_idx().unwrap_or(self.len_chars()) != char_idx {
            count -= 1;
        }

        chars.by_ref().take(count).for_each(|_| ());
        chars
            .last_idx()
            .unwrap_or(self.len_chars().saturating_sub(1))
    }

    fn nth_next_folded_grapheme(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        byte_idx: usize,
        mut count: usize,
    ) -> usize {
        if count == 0 {
            return byte_idx;
        }

        let mut graphemes = self.folded_graphemes_at(annotations, byte_idx);

        // consume the initial grapheme
        graphemes.next();

        // the initial grapheme can be folded
        if graphemes.last_idx().unwrap_or(self.len_bytes()) != byte_idx {
            count -= 1;
        }

        graphemes.by_ref().take(count).for_each(|_| ());
        graphemes
            .last_idx()
            .unwrap_or(self.len_bytes().saturating_sub(1))
    }

    fn nth_next_folded_line(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
        mut count: usize,
    ) -> usize {
        if count == 0 {
            return line_idx;
        }

        let mut lines = self.folded_lines_at(annotations, line_idx);

        // consume the initial line
        lines.next();

        // the initial line can be folded
        if lines.last_idx().unwrap_or(self.len_lines()) != line_idx {
            count -= 1;
        }

        lines.by_ref().take(count).for_each(|_| ());
        lines
            .last_idx()
            .unwrap_or(self.len_lines().saturating_sub(1))
    }

    fn nth_prev_folded_char(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        char_idx: usize,
        count: usize,
    ) -> usize {
        if count == 0 {
            return char_idx;
        }

        let mut chars = self.folded_chars_at(annotations, char_idx).reversed();

        chars.by_ref().take(count).for_each(|_| ());
        chars.last_idx().unwrap_or(0)
    }

    fn nth_prev_folded_grapheme(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        byte_idx: usize,
        count: usize,
    ) -> usize {
        if count == 0 {
            return byte_idx;
        }

        let mut graphemes = self.folded_graphemes_at(annotations, byte_idx).reversed();

        graphemes.by_ref().take(count).for_each(|_| ());
        graphemes.last_idx().unwrap_or(0)
    }

    fn nth_prev_folded_line(
        &self,
        annotations: &'a FoldAnnotations<'a>,
        line_idx: usize,
        count: usize,
    ) -> usize {
        if count == 0 {
            return line_idx;
        }

        let mut lines = self.folded_lines_at(annotations, line_idx).reversed();

        lines.by_ref().take(count).for_each(|_| ());
        lines.last_idx().unwrap_or(0)
    }
}

macro_rules! FoldedWrapper {
    ($Name:ident, $TextItems:ident) => {
        pub struct $Name<'a> {
            inner: FoldedTextItems<'a, $TextItems<'a>>,
        }

        impl<'a> $Name<'a> {
            pub fn reverse(&mut self) {
                self.inner.is_reversed = !self.inner.is_reversed;
            }

            pub fn reversed(mut self) -> Self {
                self.reverse();
                self
            }

            pub fn prev(&mut self) -> Option<<Self as Iterator>::Item> {
                self.inner.prev()
            }

            pub fn last_idx(&self) -> Option<usize> {
                self.inner.last_idx
            }
        }

        impl<'a> Iterator for $Name<'a> {
            type Item = <$TextItems<'a> as Iterator>::Item;

            fn next(&mut self) -> Option<Self::Item> {
                self.inner.next()
            }
        }
    };
}

FoldedWrapper!(FoldedChars, Chars);
FoldedWrapper!(FoldedGraphemes, RopeGraphemes);
FoldedWrapper!(FoldedLines, Lines);

struct FoldedTextItems<'a, Items> {
    items: Items,
    slice: RopeSlice<'a>,
    annotations: &'a FoldAnnotations<'a>,
    idx: usize,
    last_idx: Option<usize>,
    is_reversed: bool,
}

impl<'a, Items: TextItems<'a>> FoldedTextItems<'a, Items> {
    fn new(slice: RopeSlice<'a>, annotations: &'a FoldAnnotations<'a>, idx: usize) -> Self {
        Items::reset_pos(annotations, idx);
        Self {
            items: Items::at(slice, idx),
            slice,
            annotations,
            idx,
            last_idx: None,
            is_reversed: false,
        }
    }

    #[inline(always)]
    fn prev(&mut self) -> Option<Items::Item> {
        if !self.is_reversed {
            self.prev_impl()
        } else {
            self.next_impl()
        }
    }

    fn prev_impl(&mut self) -> Option<Items::Item> {
        if self.idx == 0 {
            self.last_idx = None;
            return None;
        }

        // Step back by a full item (grapheme boundary / char / line) — never
        // `idx - 1` for graphemes, which lands mid-cluster and panics in F/FZ.
        self.idx = Items::prev_index(self.slice, self.idx);
        if let Some(position) = Items::consume_prev(self.annotations, self.slice, self.idx) {
            // Never move forward while going backward (inverted folds hang otherwise).
            self.idx = position.min(self.idx);
            self.items = Items::at(self.slice, self.idx);

            return self.prev_impl();
        }

        self.last_idx = Some(self.idx);

        Some(
            self.items
                .prev_impl()
                .expect("The `idx` field must equal the item index."),
        )
    }

    fn next_impl(&mut self) -> Option<Items::Item> {
        if self.idx == Items::len(self.slice) {
            self.last_idx = None;
            return None;
        }

        if let Some(resume) = Items::consume_next(self.annotations, self.slice, self.idx) {
            // `consume_next` returns the index to resume at (already past the fold).
            // Never rewind — inverted folds used to hang j/k here.
            self.idx = resume.max(self.idx.saturating_add(1));
            self.items = Items::at(self.slice, self.idx);

            return self.next_impl();
        }

        self.last_idx = Some(self.idx);

        let result = self
            .items
            .next_impl()
            .expect("The `idx` field must equal the item index.");
        // Advance by the item's real span (1 for chars/lines; len_bytes for graphemes).
        self.idx += Items::item_stride(&result);

        Some(result)
    }
}

impl<'a, Items: TextItems<'a>> Iterator for FoldedTextItems<'a, Items> {
    type Item = Items::Item;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        if !self.is_reversed {
            self.next_impl()
        } else {
            self.prev_impl()
        }
    }
}

trait TextItems<'a>: Iterator {
    fn at(slice: RopeSlice<'a>, idx: usize) -> Self;
    fn reset_pos(annotations: &FoldAnnotations, idx: usize);
    fn len(slice: RopeSlice) -> usize;
    fn prev_impl(&mut self) -> Option<Self::Item>;
    fn next_impl(&mut self) -> Option<Self::Item>;
    /// Index of the previous item before `idx` (chars/lines: idx-1; graphemes: prev boundary).
    fn prev_index(slice: RopeSlice, idx: usize) -> usize;
    /// How much to advance `idx` after yielding `item`.
    fn item_stride(item: &Self::Item) -> usize;
    /// If `idx` is the inclusive end of a closed fold, return the fold start index.
    fn consume_prev(annotations: &FoldAnnotations, slice: RopeSlice, idx: usize) -> Option<usize>;
    /// If `idx` is the start of a closed fold, return the index to resume after it.
    fn consume_next(annotations: &FoldAnnotations, slice: RopeSlice, idx: usize) -> Option<usize>;
}

impl<'a> TextItems<'a> for Chars<'a> {
    fn at(slice: RopeSlice<'a>, char_idx: usize) -> Self {
        slice.chars_at(char_idx)
    }

    fn reset_pos(annotations: &FoldAnnotations, char_idx: usize) {
        annotations.reset_pos(char_idx, |fold| fold.start.char)
    }

    fn len(slice: RopeSlice) -> usize {
        slice.len_chars()
    }

    fn prev_impl(&mut self) -> Option<Self::Item> {
        self.prev()
    }

    fn next_impl(&mut self) -> Option<Self::Item> {
        self.next()
    }

    fn prev_index(_slice: RopeSlice, idx: usize) -> usize {
        idx.saturating_sub(1)
    }

    fn item_stride(_item: &Self::Item) -> usize {
        1
    }

    fn consume_prev(annotations: &FoldAnnotations, _slice: RopeSlice, char_idx: usize) -> Option<usize> {
        annotations
            .consume_prev(char_idx, |fold| fold.end.char)
            .map(|fold| fold.start.char)
    }

    fn consume_next(annotations: &FoldAnnotations, slice: RopeSlice, char_idx: usize) -> Option<usize> {
        annotations
            .consume_next(char_idx, |fold| fold.start.char)
            .map(|fold| fold.end.char.saturating_add(1).min(slice.len_chars()))
    }
}

impl<'a> TextItems<'a> for RopeGraphemes<'a> {
    fn at(slice: RopeSlice<'a>, byte_idx: usize) -> Self {
        slice.graphemes_at(byte_idx)
    }

    fn reset_pos(annotations: &FoldAnnotations, byte_idx: usize) {
        annotations.reset_pos(byte_idx, |fold| fold.start.byte)
    }

    fn len(slice: RopeSlice) -> usize {
        slice.len_bytes()
    }

    fn prev_impl(&mut self) -> Option<Self::Item> {
        self.prev()
    }

    fn next_impl(&mut self) -> Option<Self::Item> {
        self.next()
    }

    fn prev_index(slice: RopeSlice, idx: usize) -> usize {
        slice.prev_grapheme_boundary(idx)
    }

    fn item_stride(item: &Self::Item) -> usize {
        item.len_bytes()
    }

    fn consume_prev(annotations: &FoldAnnotations, slice: RopeSlice, byte_idx: usize) -> Option<usize> {
        // `byte_idx` may be any byte of the fold's last grapheme (not only end.byte)
        // after `idx -= 1` from the resume position.
        // Absolute fold start bytes can outrun a truncated RopeSlice — clamp.
        let char_idx = slice.byte_to_char(byte_idx.min(slice.len_bytes().saturating_sub(1)));
        annotations
            .consume_prev(char_idx, |fold| fold.end.char)
            .map(|fold| fold.start.byte.min(slice.len_bytes()))
    }

    fn consume_next(annotations: &FoldAnnotations, slice: RopeSlice, byte_idx: usize) -> Option<usize> {
        // Resume on the next grapheme boundary — `end.byte + 1` can land mid-cluster
        // (multi-byte UTF-8) and panic inside unicode-segmentation / FZ find.
        // Fold annotations may still carry absolute document byte indices while
        // `slice` is truncated (soft-wrap-off vertical motion); clamp to the
        // slice so ropey/unicode-segmentation cannot panic.
        // Also chain through adjacent closed folds (props end + next JSX header).
        annotations
            .consume_next(byte_idx, |fold| fold.start.byte)
            .map(|fold| {
                let end_byte_abs = annotations
                    .container()
                    .map(|c| {
                        let (_, end_char, _) = c.chain_adjacent_closed(slice, fold);
                        slice.char_to_byte(end_char.min(slice.len_chars()))
                    })
                    .unwrap_or(fold.end.byte);
                let end_byte = end_byte_abs.min(slice.len_bytes().saturating_sub(1));
                slice.next_grapheme_boundary(end_byte).min(slice.len_bytes())
            })
    }
}

impl<'a> TextItems<'a> for Lines<'a> {
    fn at(slice: RopeSlice<'a>, line_idx: usize) -> Self {
        slice.lines_at(line_idx)
    }

    fn reset_pos(annotations: &FoldAnnotations, line_idx: usize) {
        annotations.reset_pos(line_idx, |fold| fold.start.line)
    }

    fn len(slice: RopeSlice) -> usize {
        slice.len_lines()
    }

    fn prev_impl(&mut self) -> Option<Self::Item> {
        self.prev()
    }

    fn next_impl(&mut self) -> Option<Self::Item> {
        self.next()
    }

    fn prev_index(_slice: RopeSlice, idx: usize) -> usize {
        idx.saturating_sub(1)
    }

    fn item_stride(_item: &Self::Item) -> usize {
        1
    }

    fn consume_prev(annotations: &FoldAnnotations, _slice: RopeSlice, line_idx: usize) -> Option<usize> {
        annotations
            .consume_prev(line_idx, |fold| fold.end.line)
            .map(|fold| fold.start.line)
    }

    fn consume_next(annotations: &FoldAnnotations, slice: RopeSlice, line_idx: usize) -> Option<usize> {
        annotations
            .consume_next(line_idx, |fold| fold.start.line)
            .map(|fold| fold.end.line.saturating_add(1).min(slice.len_lines()))
    }
}
