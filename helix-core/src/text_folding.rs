//! This module provides text folding primitives.
//!
//! A fold consists of the following components:
//!
//! 1. **`Object`** - a type of fold, which indicates how a user has folded the text.
//!     For example, the object is **Selection** when a user has folded arbitrarily selected text.
//!     And the object is **TextObject** when a user has folded a text object, such as a function, class, and so on.
//!
//! 2. **`Header`** - a fragment that describes what is folded.
//!     For example, the header of a folded function is its signature.
//!     Additionally, headers are used to unfold text.
//!
//! 3. **`Target`** - a fragment that defines the block that will be folded.
//!     For example, for a function, the target is a span of the **function.inside** capture.
//!
//! 4. **`Block`** - a folded (non-visible) text. It is a range of lines.
//!
//! Look at the following code:
//! ```
//! fn f(a: u32) -> u32 {
//!     a + a
//! }
//! ```
//! Let's assume that a user has folded the `f` function,
//! thus the new fold has been created with the following components:
//!
//! - **`Object`** is **TextObject** with the value **function**.
//!
//! - **`Header`** is the fragment **"fn f(a: u32) -> u32"**.
//!
//! - **`Target`** is the fragment that spans the **function.inside** capture.
//!
//! - **`Block`** is the range of lines from 2 through 3.
//!
//! The block spans only two lines.
//! This is because the start line of the target has supplementary non-whitespace text.
//! The block must contain only the text described by the header.
//! In this case, that text is the function definition (textobject function.inside).
//!
//! Consider the additional example:
//! ```
//! fn f<T>(a: T) -> T
//! where
//!     T: std::ops::Add<Output = T> + Copy
//! /* interfering comment*/ {
//!     a + a
//! } /* interfering comment */
//!
//! fn g<U>(b: U) -> U
//! where
//!     U: std::ops::Sub<Output = U> + Copy
//! {
//!     b - b
//! }
//! ```
//! The `f` and `g` functions are also folded. Let the folds be called `F` and `G`, respectively.
//! These folds differ in their blocks. Their blocks span one line and three lines, respectively.
//! This is because the `F` fold target has supplementary comments at its boundary lines, but the `G` fold target does not.
//! However, if a user removes the interfering comments the `F` fold block will be extended to three lines.
//!
//! The process of calculating a block is called **normalization**.
//!
//! Folds can be nested within others.
//! ```
//! trait T {
//!     fn f() {
//!         println!("hello world");
//!     }
//! }
//! ```
//! If trait `T` and function `f` are folded.
//! Then, the fold of function `f` is nested in the fold of trait `T`.
//! Folds that span other folds are called **super** folds.
//! Folds that are not nested are called **superest** folds.

use std::cell::Cell;
use std::cmp::{max, min, Ordering};
use std::fmt;
use std::iter::once;
use std::ops;

use helix_stdx::rope::RopeSliceExt;

use crate::graphemes::prev_grapheme_boundary;
use crate::line_ending::line_end_byte_index;
use crate::line_ending::line_end_char_index;
use crate::line_ending::rope_is_line_ending;
use crate::Range;
use crate::RopeSlice;
use crate::Selection;

pub use ropex::RopeSliceFoldExt;

pub mod ropex;
mod transaction;

#[cfg(test)]
pub(crate) mod test_utils;

#[cfg(test)]
mod test;

/// A kind of fold.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FoldObject {
    /// Indicates an arbitrary folded text
    Selection,
    /// Indicates a folded text of text object (class, function, etc.)
    TextObject(&'static str),
}

impl fmt::Display for FoldObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Selection => write!(f, "something"),
            Self::TextObject(textobject) => write!(f, "{textobject}"),
        }
    }
}

/// A start of fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartFoldPoint {
    pub object: FoldObject,

    /// The first char of header.
    pub header: usize,

    /// The first char of target.
    pub target: usize,

    /// The first byte of block.
    pub byte: usize,
    /// The first char of block.
    pub char: usize,
    /// The first line of block.
    pub line: usize,

    /// An index of `EndFoldPoint` relating to the same fold.
    link: usize,
    /// An index of `StartFoldPoint` relating to the super fold.
    super_link: Option<usize>,
    /// When false the region exists (gutter) but does not hide lines.
    /// When true the fold body is collapsed.
    pub closed: bool,
}

impl StartFoldPoint {
    /// Returns the fold.
    pub fn fold<'a>(&'a self, container: &'a FoldContainer) -> Fold {
        Fold::new(self, &container.end_points[self.link])
    }

    pub fn is_superest(&self) -> bool {
        self.super_link.is_none()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    fn from(text: RopeSlice, object: FoldObject, header: usize, target: usize) -> Self {
        Self::from_closed(text, object, header, target, true)
    }

    fn from_closed(
        text: RopeSlice,
        object: FoldObject,
        header: usize,
        target: usize,
        closed: bool,
    ) -> Self {
        let mut result = Self {
            object,
            header,
            target,
            byte: 0,
            char: 0,
            line: 0,
            link: 0,
            super_link: None,
            closed,
        };
        result.set_block(text, result.block_line(text));
        result
    }

    /// Returns the first line of the block.
    fn block_line(&self, text: RopeSlice) -> usize {
        let truncate = text
            .graphemes_at(text.char_to_byte(self.target))
            .reversed()
            .take_while(|&g| !rope_is_line_ending(g))
            .flat_map(|g| g.chars())
            .any(|c| !c.is_whitespace());

        text.char_to_line(self.target) + truncate as usize
    }

    /// Sets `byte`, `char`, `line` fields.
    fn set_block(&mut self, text: RopeSlice, line: usize) {
        self.byte = text.line_to_byte(line);
        self.char = text.line_to_char(line);
        self.line = line;
    }
}

/// An end of fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndFoldPoint {
    /// The last char of target.
    pub target: usize,

    /// The last grapheme aligned byte of block
    pub byte: usize,
    /// The last grapheme aligned char of blcok.
    pub char: usize,
    /// The last line of block.
    pub line: usize,

    /// An index of `StartFoldPoint` of the same fold.
    link: usize,
}

impl EndFoldPoint {
    /// Returns the fold.
    pub fn fold<'a>(&'a self, container: &'a FoldContainer) -> Fold {
        Fold::new(&container.start_points[self.link], self)
    }

    fn from(text: RopeSlice, target: usize) -> Self {
        let mut result = Self {
            target,
            byte: 0,
            char: 0,
            line: 0,
            link: 0,
        };
        result.set_block(text, result.block_line(text));
        result
    }

    /// Returns the last line of the block.
    fn block_line(&self, text: RopeSlice) -> usize {
        let truncate = text
            .graphemes_at(text.char_to_byte(self.target))
            .skip({
                let end_char = line_end_char_index(&text, text.char_to_line(self.target));
                (self.target != end_char) as usize
            })
            .take_while(|&g| !rope_is_line_ending(g))
            .flat_map(|g| g.chars())
            .any(|c| !c.is_whitespace());

        text.char_to_line(self.target) - truncate as usize
    }

    /// Sets `byte`, `char`, `line` fields.
    ///
    /// `char`/`byte` are the inclusive end of the folded block. When the line
    /// has no trailing newline, `line_end_*_index` equals `len_*` (past the
    /// last char) — clamp to the previous grapheme so reverse folded walks
    /// (FZ) can match `consume_prev`.
    fn set_block(&mut self, text: RopeSlice, line: usize) {
        let line_start = text.line_to_char(line);
        let line_end = line_end_char_index(&text, line);
        self.char = if line_end == text.len_chars() && line_end > line_start {
            prev_grapheme_boundary(text, line_end)
        } else {
            line_end
        };
        self.byte = text.char_to_byte(self.char);
        self.line = line;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fold<'a> {
    pub start: &'a StartFoldPoint,
    pub end: &'a EndFoldPoint,
}

impl<'a> Fold<'a> {
    /// Creates a pair of fold points (closed by default — selection folds collapse immediately).
    pub fn new_points(
        text: RopeSlice,
        object: FoldObject,
        header: usize,
        target: &ops::RangeInclusive<usize>,
    ) -> (StartFoldPoint, EndFoldPoint) {
        Self::new_points_closed(text, object, header, target, true)
    }

    /// Creates a pair of fold points with explicit open/closed state.
    pub fn new_points_closed(
        text: RopeSlice,
        object: FoldObject,
        header: usize,
        target: &ops::RangeInclusive<usize>,
        closed: bool,
    ) -> (StartFoldPoint, EndFoldPoint) {
        // Eager syntax/indent folds: hide exactly the target lines. The
        // truncate heuristic in block_line() is for selection folds and pushes
        // start.line past the body (leaving the first body line + closer
        // visible, and can invert the block → hang on j/k).
        let force_target_lines =
            matches!(object, FoldObject::TextObject(_) | FoldObject::Selection);

        let mut start = StartFoldPoint::from_closed(text, object, header, *target.start(), closed);
        let mut end = EndFoldPoint::from(text, *target.end());

        if force_target_lines {
            let start_line = text.char_to_line(*target.start());
            let end_line = text.char_to_line(*target.end()).max(start_line);
            // Hide from the first char of start_line through the last char of
            // end_line (not the line *start* — that left `})` visible).
            start.line = start_line;
            start.char = text.line_to_char(start_line);
            start.byte = text.char_to_byte(start.char);

            end.line = end_line;
            let line_end = line_end_char_index(&text, end_line);
            end.char = if line_end > text.line_to_char(end_line) {
                prev_grapheme_boundary(text, line_end)
            } else {
                text.line_to_char(end_line)
            };
            end.byte = text.char_to_byte(end.char);
        }

        // Guard against inverted blocks (rewind FoldedTextItems → hang on j/k).
        if end.line < start.line || end.char < start.char {
            end.line = start.line;
            end.char = start.char;
            end.byte = start.byte;
        }
        (start, end)
    }

    pub fn new(start: &'a StartFoldPoint, end: &'a EndFoldPoint) -> Self {
        Self { start, end }
    }

    pub fn object(self) -> &'a FoldObject {
        &self.start.object
    }

    pub fn header(self) -> usize {
        self.start.header
    }

    pub fn is_closed(self) -> bool {
        self.start.closed
    }

    pub fn is_superest(self) -> bool {
        self.start.super_link.is_none()
    }

    pub fn super_fold(self, container: &'a FoldContainer) -> Option<Self> {
        self.start
            .super_link
            .map(|idx| container.start_points[idx].fold(container))
    }

    pub fn superest_fold(self, container: &'a FoldContainer) -> Option<Self> {
        self.super_fold(container)
            .map(|super_fold| super_fold.superest_fold(container).unwrap_or(super_fold))
    }

    /// Returns the index of the start fold point.
    pub fn start_idx(self) -> usize {
        self.end.link
    }

    /// Returns the index of the end fold point.
    pub fn end_idx(self) -> usize {
        self.start.link
    }
}

/// A fold manager.
/// All folds of `View` are contained in it.
#[derive(Debug, Default, Clone)]
pub struct FoldContainer {
    start_points: Vec<StartFoldPoint>,
    end_points: Vec<EndFoldPoint>,
}

impl FoldContainer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.start_points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.start_points.len()
    }

    pub fn reserve(&mut self, additional: usize) {
        self.start_points.reserve(additional);
        self.end_points.reserve(additional);
    }

    pub fn clear(&mut self) {
        self.start_points.clear();
        self.end_points.clear();
    }

    pub fn from(text: RopeSlice, points: Vec<(StartFoldPoint, EndFoldPoint)>) -> Self {
        let mut ret = Self::new();
        ret.add(text, points);
        ret
    }

    /// Adds new folds to the container.
    pub fn add(&mut self, text: RopeSlice, points: Vec<(StartFoldPoint, EndFoldPoint)>) {
        self.reserve(points.len());

        for (mut sfp, mut efp) in points.into_iter() {
            sfp.link = self.len();
            efp.link = self.len();
            self.start_points.push(sfp);
            self.end_points.push(efp);
        }

        self.sort_start_points();
        self.dedupe_identical_folds();

        let deletables = self.normalize(text);
        self.delete(deletables);

        self.sort_end_points();
        self.set_super_links();
    }

    /// Adds new folds to the container and removes existing ones that overlap them.
    pub fn replace(&mut self, text: RopeSlice, mut points: Vec<(StartFoldPoint, EndFoldPoint)>) {
        // `true` if `f1` overlaps with `f2`
        let overlap = |f1: Fold, f2: Fold| {
            let range = |fold: Fold| {
                let start = text.char_to_line(fold.start.header);
                let end = text.char_to_line(fold.end.target);
                start..=end
            };

            let r1 = range(f1);
            let r2 = range(f2);

            let start = max(*r1.start(), *r2.start());
            let end = min(*r1.end(), *r2.end());

            !(start..=end).is_empty()
        };

        for (sfp, efp) in points.iter_mut() {
            let replacement = Fold::new(sfp, efp);

            // collect folds that overlap with replacement
            let overlappables: Vec<_> = self
                .start_points
                .iter()
                .map(|sfp| sfp.fold(self))
                .filter_map(|fold| overlap(fold, replacement).then_some(fold.start_idx()))
                .collect();

            // extend replacement
            if let Some(fold) = overlappables
                .last()
                .map(|&i| self.start_points[i].fold(self))
            {
                efp.target = max(efp.target, fold.end.target);
            }

            self.remove(text, overlappables);
        }

        self.add(text, points);
    }

    /// Removes folds from the container for the passed `start_indices`.
    /// # Invariant
    /// Start indices must be sorted and unique.
    pub fn remove(&mut self, text: RopeSlice, start_indices: Vec<usize>) {
        self.delete(start_indices);

        let removables = self.normalize(text);
        self.delete(removables);

        self.sort_end_points();
        self.set_super_links();
    }

    /// Removes folds that contain the anchor or the head of a selection.
    pub fn remove_by_selection(&mut self, text: RopeSlice, selection: &Selection) {
        let mut removables: Vec<_> = selection
            .iter()
            .flat_map(|range| {
                let (start, end) = range.line_range(text);
                once(start).chain((start != end).then_some(end))
            })
            .filter_map(|line| {
                // the range of folds that potentially contain `line`
                let range = {
                    let start = {
                        let start_fold = self
                            .end_points
                            .get(self.end_points.partition_point(|efp| efp.line < line))
                            .map(|efp| efp.fold(self))?;
                        start_fold
                            .superest_fold(self)
                            .unwrap_or(start_fold)
                            .start_idx()
                    };
                    let end =
                        start + self.start_points[start..].partition_point(|sfp| sfp.line <= line);

                    start..end
                };

                let self_ref = &*self;
                Some(self_ref.start_points[range].iter().filter_map(move |sfp| {
                    let fold = sfp.fold(self_ref);
                    let block = fold.start.line..=fold.end.line;
                    block.contains(&line).then_some(fold.start_idx())
                }))
            })
            .flatten()
            .collect();

        removables.sort();
        removables.dedup();

        self.remove(text, removables);
    }

    /// If `range` sits inside a *closed* fold body, move it onto that fold's
    /// placeholder (end of the header line). Open folds are ignored so nested
    /// `za` does not yank the cursor to the file root.
    pub fn throw_range_out_of_folds(&self, text: RopeSlice, range: Range) -> Range {
        let block = |fold: Fold| fold.start.char..=fold.end.char;

        let placeholder_of_closed = |idx: usize| -> Option<usize> {
            let fold = self.fold_containing(idx, block)?;
            // Walk from innermost out; first closed wins.
            let mut cur = Some(fold);
            while let Some(f) = cur {
                if f.is_closed() {
                    let line = text.char_to_line(f.start.header);
                    return Some(line_end_char_index(&text, line));
                }
                cur = f.super_fold(self);
            }
            None
        };

        let from = placeholder_of_closed(range.from());
        let to = placeholder_of_closed(if range.is_empty() {
            range.to()
        } else {
            prev_grapheme_boundary(text, range.to())
        });

        Range::new(from.unwrap_or(range.from()), to.unwrap_or(range.to()))
            .with_direction(range.direction())
    }

    /// Finds fold.
    pub fn find(
        &self,
        object: &FoldObject,
        range: &ops::RangeInclusive<usize>,
        mut get_range: impl FnMut(Fold) -> ops::RangeInclusive<usize>,
    ) -> Option<Fold> {
        self.start_points
            .binary_search_by(|sfp| {
                let fold_range = get_range(sfp.fold(self));
                fold_range
                    .start()
                    .cmp(range.start())
                    .then(fold_range.end().cmp(range.end()).reverse())
                    .then(sfp.object.cmp(object))
            })
            .map(|idx| self.start_points[idx].fold(self))
            .ok()
    }

    pub fn start_points_in_range(
        &self,
        range: &ops::RangeInclusive<usize>,
        mut get_idx: impl FnMut(&StartFoldPoint) -> usize,
    ) -> &[StartFoldPoint] {
        let start = self
            .start_points
            .partition_point(|sfp| get_idx(sfp) < *range.start());

        let Some(start_points) = self.start_points.get(start..) else {
            return &[];
        };

        let end = start + start_points.partition_point(|sfp| get_idx(sfp) <= *range.end());

        &self.start_points[start..end]
    }

    pub fn fold_containing(
        &self,
        idx: usize,
        mut get_range: impl FnMut(Fold) -> ops::RangeInclusive<usize>,
    ) -> Option<Fold> {
        let end_idx = self.end_points.partition_point(|efp| {
            let range = get_range(efp.fold(self));
            *range.end() < idx
        });

        let mut fold = self.end_points.get(end_idx)?.fold(self);
        while !get_range(fold).contains(&idx) {
            fold = match fold.super_fold(self) {
                Some(fold) => fold,
                None => return None,
            }
        }

        Some(fold)
    }

    pub fn superest_fold_containing(
        &self,
        idx: usize,
        get_range: impl FnMut(Fold) -> ops::RangeInclusive<usize>,
    ) -> Option<Fold> {
        self.fold_containing(idx, get_range)
            .map(|fold| fold.superest_fold(self).unwrap_or(fold))
    }

    pub fn start_points(&self) -> &[StartFoldPoint] {
        &self.start_points
    }

    pub fn end_points(&self) -> &[EndFoldPoint] {
        &self.end_points
    }

    /// Nesting depth of the fold at `start_idx` (0 = outermost).
    pub fn depth(&self, start_idx: usize) -> usize {
        let mut depth = 0;
        let mut idx = start_idx;
        while let Some(super_idx) = self.start_points.get(idx).and_then(|s| s.super_link) {
            depth += 1;
            idx = super_idx;
        }
        depth
    }

    pub fn set_closed(&mut self, start_idx: usize, closed: bool) {
        if let Some(sfp) = self.start_points.get_mut(start_idx) {
            sfp.closed = closed;
        }
    }

    pub fn toggle_closed(&mut self, start_idx: usize) -> bool {
        if let Some(sfp) = self.start_points.get_mut(start_idx) {
            sfp.closed = !sfp.closed;
            return sfp.closed;
        }
        false
    }

    /// Fold at an exact nesting level (Zed `FoldAtLevel`).
    ///
    /// Levels are 1-based: `z1` closes outermost folds (depth 0), `z2` closes
    /// their children, etc. Shallower/deeper folds are opened first so the
    /// chosen level is actually visible (otherwise an outer `{…}` hides it).
    pub fn fold_to_level(&mut self, level: usize) {
        if level == 0 {
            self.unfold_all();
            return;
        }
        for i in 0..self.start_points.len() {
            let d = self.depth(i);
            // depth 0 ↔ level 1
            self.start_points[i].closed = d + 1 == level;
        }
    }

    pub fn unfold_all(&mut self) {
        for sfp in &mut self.start_points {
            sfp.closed = false;
        }
    }

    /// Snapshot containing only closed folds (for motion/render).
    /// Open eager regions must not participate in `j`/`k` or line hiding.
    pub fn closed_only(&self) -> FoldContainer {
        if self.start_points.iter().all(|s| s.closed) {
            return self.clone();
        }
        let mut out = FoldContainer::new();
        out.start_points.reserve(self.start_points.len());
        out.end_points.reserve(self.end_points.len());
        for sfp in &self.start_points {
            if !sfp.closed {
                continue;
            }
            let mut start = sfp.clone();
            let mut end = self.end_points[sfp.link].clone();
            let idx = out.start_points.len();
            start.link = idx;
            end.link = idx;
            start.super_link = None;
            out.start_points.push(start);
            out.end_points.push(end);
        }
        // Restore nesting among closed-only set.
        out.set_super_links();
        out
    }

    /// Innermost fold whose header..=end range contains `char_idx`.
    /// Includes the header line so `za` works when the cursor sits on
    /// `members = [` / `fn foo() {` etc.
    pub fn innermost_containing(&self, char_idx: usize) -> Option<usize> {
        self.fold_containing(char_idx, |fold| fold.start.header..=fold.end.target)
            .map(|fold| fold.start_idx())
    }

    /// Start-point indices whose header line equals `line`.
    pub fn folds_starting_on_line(&self, line: usize) -> Vec<usize> {
        // Prefer header line (Zed gutter sits on the opening line).
        let by_header: Vec<_> = self
            .start_points
            .iter()
            .enumerate()
            .filter(|(_, sfp)| {
                // header is a char idx — compare via stored header only when
                // callers pass a line; see gutter which uses char_to_line(header).
                sfp.line == line
            })
            .map(|(i, _)| i)
            .collect();
        by_header
    }

    /// Indices of folds whose header char falls on `line` of `text`.
    pub fn folds_with_header_on_line(&self, text: RopeSlice, line: usize) -> Vec<usize> {
        self.start_points
            .iter()
            .enumerate()
            .filter(|(_, sfp)| text.char_to_line(sfp.header) == line)
            .map(|(i, _)| i)
            .collect()
    }

    /// Extend a closed fold through immediately following closed folds when the
    /// end line is a syntactic bridge (ExactPage: `}) => (` then JSX on next line).
    ///
    /// Plain adjacent closed folds (fixture lines 58/60/62) must NOT merge — only
    /// bridge when the end line still opens another expression after its closers.
    pub fn chain_adjacent_closed<'a>(
        &'a self,
        text: RopeSlice,
        fold: Fold<'a>,
    ) -> (usize, usize, usize) {
        let mut end_line = fold.end.line;
        let mut end_char = fold.end.char.min(text.len_chars().saturating_sub(1));
        let mut end_idx = fold.start_idx();
        loop {
            if !line_is_fold_bridge(text, end_line) {
                break;
            }
            // Prefer a closed fold whose header shares this bridge line and
            // whose body starts after us (ExactPage paren on `}) => (`), else
            // the next line's closed header (JSX on L12).
            let same_line = self
                .folds_with_header_on_line(text, end_line)
                .into_iter()
                .filter(|&i| {
                    i != end_idx
                        && self.start_points[i].closed
                        && self.start_points[i].header < text.len_chars()
                })
                .map(|i| self.start_points[i].fold(self))
                .filter(|next| next.start.char >= end_char || next.start.line >= end_line)
                .max_by_key(|next| next.end.char);

            let next = if let Some(next) = same_line {
                next
            } else {
                let next_header_line = end_line.saturating_add(1);
                if next_header_line >= text.len_lines() {
                    break;
                }
                let Some(next_i) = self
                    .folds_with_header_on_line(text, next_header_line)
                    .into_iter()
                    .find(|&i| {
                        self.start_points[i].closed
                            && self.start_points[i].header < text.len_chars()
                    })
                else {
                    break;
                };
                self.start_points[next_i].fold(self)
            };

            if next.end.line < end_line || next.end.char < end_char {
                break;
            }
            end_line = next.end.line;
            end_char = next.end.char.min(text.len_chars().saturating_sub(1));
            end_idx = next.start_idx();
        }
        (end_line, end_char, end_idx)
    }

    /// True when `fold` is a closed fold whose header sits on/after another closed
    /// fold's bridge end line (ExactPage: paren header on L11 after props, or
    /// JSX header on L12 after `}) => (`), so it should not get its own `…`.
    pub fn is_adjacent_continuation(&self, text: RopeSlice, fold: Fold<'_>) -> bool {
        self.adjacent_predecessor(text, fold).is_some()
    }

    /// Closed fold that immediately precedes `fold` across a syntactic bridge,
    /// if any (ExactPage: props object before the paren/JSX chain).
    pub fn adjacent_predecessor<'a>(&'a self, text: RopeSlice, fold: Fold<'a>) -> Option<Fold<'a>> {
        if !fold.is_closed() || fold.start.header == 0 || fold.start.header >= text.len_chars() {
            return None;
        }
        let header_line = text.char_to_line(fold.start.header);
        self.start_points.iter().find_map(|sfp| {
            if !sfp.closed {
                return None;
            }
            let other = sfp.fold(self);
            // Must start before us; skip parents that contain us.
            if other.start.header >= fold.start.header {
                return None;
            }
            if other.start.header <= fold.start.header && other.end.target >= fold.end.target {
                return None;
            }
            // Same-line bridge (`}) => (` hosts the paren header) or next-line.
            if other.end.line == header_line && line_is_fold_bridge(text, other.end.line) {
                return Some(other);
            }
            if header_line > 0
                && other.end.line == header_line - 1
                && line_is_fold_bridge(text, other.end.line)
            {
                return Some(other);
            }
            None
        })
    }

    /// Walk backward across bridge-adjacent closed folds to the chain head.
    /// Used by `k` after a chained `j` so we land on the props header, not
    /// inside the hidden paren/JSX body.
    pub fn chain_adjacent_closed_backward<'a>(
        &'a self,
        text: RopeSlice,
        fold: Fold<'a>,
    ) -> Fold<'a> {
        let mut current = fold;
        while let Some(prev) = self.adjacent_predecessor(text, current) {
            current = prev;
        }
        current
    }

    /// Replace regions from a fresh folds.scm/indent scan, preserving closed
    /// state by best overlapping range match.
    ///
    /// Matching prefers exact target spans, then closest boundaries with a
    /// same-object bonus, then largest overlap. Each fresh region restores at
    /// most one old closed fold (one-to-one), so two nested fresh regions on
    /// the same header cannot both claim the same old inner fold and two old
    /// closed folds cannot claim the same fresh candidate.
    pub fn recompute(
        &mut self,
        text: RopeSlice,
        new_regions: Vec<(FoldObject, usize, ops::RangeInclusive<usize>)>,
    ) {
        let len_chars = text.len_chars();
        if len_chars == 0 {
            *self = Self::new();
            return;
        }
        let last_char = len_chars.saturating_sub(1);
        let old_closed: Vec<(FoldObject, usize, usize, usize)> = self
            .start_points
            .iter()
            .filter(|s| s.closed)
            .map(|s| {
                let end = self.end_points[s.link].target;
                (s.object.clone(), s.header, s.target, end)
            })
            .collect();

        let mut points = Vec::with_capacity(new_regions.len());
        for (object, header, target) in new_regions {
            // Eager regions start open.
            points.push(Fold::new_points_closed(
                text, object, header, &target, false,
            ));
        }

        *self = Self::from(text, points);

        // Restore closed flags by one-to-one best match.
        //
        // Only the same header line can restore the same fold. Without this,
        // a nested inner fold (header line 2) would match the outer's fresh
        // region (header line 0) via pure target overlap, marking the outer
        // closed and dropping the inner. Unmatched inners are preserved below
        // via re-add.
        let mut matched_old = vec![false; old_closed.len()];
        let mut used_fresh = vec![false; self.start_points.len()];
        // (old_idx, fresh_idx, exact, dist, object_same, overlap)
        let mut candidates: Vec<(usize, usize, bool, usize, bool, usize)> = Vec::new();
        for (old_idx, (object, old_header, old_start, old_end)) in old_closed.iter().enumerate() {
            if *old_header >= len_chars || *old_start >= len_chars || *old_end >= len_chars {
                continue;
            }
            let old_header_line = text.char_to_line((*old_header).min(last_char));
            for (fresh_idx, sfp) in self.start_points.iter().enumerate() {
                if sfp.header >= len_chars {
                    continue;
                }
                if text.char_to_line(sfp.header.min(last_char)) != old_header_line {
                    continue;
                }
                let fresh_target = sfp.target;
                let fresh_end = self.end_points[sfp.link].target;
                let overlap_start = (*old_start).max(fresh_target);
                let overlap_end = (*old_end).min(fresh_end);
                if overlap_start > overlap_end {
                    continue;
                }
                let overlap = overlap_end - overlap_start + 1;
                let exact = *old_header == sfp.header
                    && *old_start == fresh_target
                    && *old_end == fresh_end;
                let dist = old_header.abs_diff(sfp.header)
                    + old_start.abs_diff(fresh_target)
                    + old_end.abs_diff(fresh_end);
                let object_same = sfp.object == *object;
                candidates.push((old_idx, fresh_idx, exact, dist, object_same, overlap));
            }
        }
        // Exact spans first, then closest boundaries, then same object, then
        // largest overlap. This keeps a same-header nested inner fold mapped
        // to its exact inner fresh region instead of tying with the outer.
        candidates.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.3.cmp(&b.3))
                .then_with(|| b.4.cmp(&a.4))
                .then_with(|| b.5.cmp(&a.5))
        });
        for (old_idx, fresh_idx, _, _, _, _) in candidates {
            if matched_old[old_idx] || used_fresh[fresh_idx] {
                continue;
            }
            self.start_points[fresh_idx].closed = true;
            matched_old[old_idx] = true;
            used_fresh[fresh_idx] = true;
        }

        // Preserve closed folds that have no overlapping fresh region (e.g.,
        // commenting a function turns its syntax fold into plain comments so
        // the fresh scan yields nothing there). Without this, toggling line
        // comments on a folded function would drop the fold and a repeat
        // toggle would only affect the header line. Disturbed folds were
        // already removed by `update_by_transaction`, so survivors here are
        // still valid for the new text; re-add them closed.
        //
        // Only preserve regions that are safe with respect to the fresh
        // regions: disjoint or nested, never crossing (which would violate
        // container invariants). Validate bounds and ordering as well.
        let mut to_add = Vec::new();
        // Fresh ranges for crossing checks (header..=end).
        let fresh_ranges: Vec<(usize, usize)> = self
            .start_points
            .iter()
            .map(|sfp| (sfp.header, self.end_points[sfp.link].target))
            .collect();
        let mut accepted_ranges: Vec<(usize, usize)> = fresh_ranges;
        let spans = |outer_start: usize, outer_end: usize, inner_start: usize, inner_end: usize| {
            outer_start <= inner_start && inner_end <= outer_end
        };
        for (i, (object, header, old_start, old_end)) in old_closed.iter().enumerate() {
            if matched_old[i] {
                continue;
            }
            if *header >= len_chars || *old_start >= len_chars || *old_end >= len_chars {
                continue;
            }
            if !(*header < *old_start && *old_start <= *old_end) {
                continue;
            }
            let mut crossing = false;
            for (r_start, r_end) in &accepted_ranges {
                // Header-to-end range for crossing: header..=end.
                let o_start = (*header).min(*old_start);
                let o_end = *old_end;
                let overlap_start = o_start.max(*r_start);
                let overlap_end = o_end.min(*r_end);
                if overlap_start > overlap_end {
                    continue;
                }
                if spans(o_start, o_end, *r_start, *r_end)
                    || spans(*r_start, *r_end, o_start, o_end)
                {
                    continue;
                }
                crossing = true;
                break;
            }
            if crossing {
                continue;
            }
            let target_range = *old_start..=*old_end;
            to_add.push(Fold::new_points_closed(
                text,
                object.clone(),
                *header,
                &target_range,
                true,
            ));
            accepted_ranges.push((*header, *old_end));
        }
        if !to_add.is_empty() {
            self.add(text, to_add);
        }
    }

    /// Expand `selection` across closed folds for commenting (Zed-like).
    ///
    /// When the selection covers the visible header line of a closed fold,
    /// hidden body lines are collapsed onto the header and would otherwise be
    /// missed. Expand through the closed body (and any bridge-adjacent closed
    /// chain) so hidden lines are commented too. Open folds and the no-fold
    /// case return the selection unchanged. Direction and primary index are
    /// preserved. Overlapping expanded ranges are left to merge in the
    /// comment transaction so a shared prefix is not duplicated.
    ///
    /// Cursors inside a closed body are already moved to the header placeholder
    /// by `throw_range_out_of_folds` during fold changes, so only headers
    /// within the selection line range need to be considered here.
    pub fn expand_selection_for_comments(
        &self,
        text: RopeSlice,
        selection: &Selection,
    ) -> Selection {
        use smallvec::SmallVec;

        if self.is_empty() || text.len_chars() == 0 {
            return selection.clone();
        }
        if !self.start_points.iter().any(|s| s.closed) {
            return selection.clone();
        }
        let len_chars = text.len_chars();
        let last_line = text.len_lines().saturating_sub(1);

        let mut new_ranges: SmallVec<[Range; 1]> = SmallVec::with_capacity(selection.len());
        let mut changed = false;

        for range in selection.ranges() {
            let (start_line, end_line) = range.line_range(text);
            let start_line = start_line.min(last_line);
            let end_line = end_line.min(last_line);

            let mut expanded_end = end_line;
            let mut start_is_folded_header = false;

            for sfp in &self.start_points {
                if !sfp.closed {
                    continue;
                }
                if sfp.header >= len_chars {
                    continue;
                }
                let header_line = text.char_to_line(sfp.header);
                if header_line < start_line || header_line > end_line {
                    continue;
                }
                if header_line == start_line {
                    start_is_folded_header = true;
                }
                let fold = sfp.fold(self);
                // Skip inverted/empty blocks that would rewind motion.
                if fold.end.line < fold.start.line || fold.end.char < fold.start.char {
                    continue;
                }
                let (chained_end_line, _, _) = self.chain_adjacent_closed(text, fold);
                let chained_end_line = chained_end_line.min(last_line);
                if chained_end_line > expanded_end {
                    expanded_end = chained_end_line;
                }
                let fold_end_line = fold.end.line.min(last_line);
                if fold_end_line > expanded_end {
                    expanded_end = fold_end_line;
                }
            }

            if expanded_end <= end_line {
                new_ranges.push(*range);
                continue;
            }

            changed = true;
            let expanded_excl = if expanded_end >= last_line {
                len_chars
            } else {
                text.line_to_char(expanded_end + 1)
            };
            let line_start = text.line_to_char(start_line);
            // For a collapsed cursor (or a partial selection that starts on a
            // folded header) anchor to the line start so block comments wrap
            // the full header instead of starting mid-line at the placeholder.
            let use_line_start = range.is_empty() || start_is_folded_header;
            let new_from = if use_line_start {
                line_start.min(range.from())
            } else {
                range.from()
            };
            let new_to = range.to().max(expanded_excl);
            let is_forward = range.anchor <= range.head;
            if is_forward {
                new_ranges.push(Range::new(new_from, new_to));
            } else {
                new_ranges.push(Range::new(new_to, new_from));
            }
        }

        if !changed {
            return selection.clone();
        }
        Selection::new(new_ranges, selection.primary_index())
    }

    /// Indent-based fallback fold regions (header = line start, target = indented block).
    pub fn indent_regions(
        text: RopeSlice,
        tab_width: usize,
    ) -> Vec<(FoldObject, usize, ops::RangeInclusive<usize>)> {
        use crate::chars::char_is_line_ending;

        let mut regions = Vec::new();
        let line_count = text.len_lines();
        if line_count < 2 {
            return regions;
        }

        let indent_of = |line: usize| -> Option<usize> {
            let slice = text.line(line);
            if slice.len_chars() == 0
                || slice
                    .chars()
                    .all(|c| c.is_whitespace() || char_is_line_ending(c))
            {
                return None; // blank — ignore for indent comparison
            }
            let mut cols = 0usize;
            for ch in slice.chars() {
                match ch {
                    ' ' => cols += 1,
                    '\t' => cols += tab_width,
                    c if char_is_line_ending(c) => break,
                    _ => break,
                }
            }
            Some(cols)
        };

        for start_line in 0..line_count.saturating_sub(1) {
            let Some(start_indent) = indent_of(start_line) else {
                continue;
            };
            let Some(next_indent) = indent_of(start_line + 1) else {
                continue;
            };
            if next_indent <= start_indent {
                continue;
            }
            // Find end of indented block.
            let mut end_line = start_line + 1;
            for line in (start_line + 2)..line_count {
                match indent_of(line) {
                    Some(ind) if ind > start_indent => end_line = line,
                    Some(_) => break,
                    None => end_line = line, // blank inside block
                }
            }
            // Include a same-indent closer trailer (`</>`, `</div>`, `}`, `),`)
            // so indent fallback covers the closing line like syntax folds do.
            if end_line + 1 < line_count {
                if let Some(ind) = indent_of(end_line + 1) {
                    if ind == start_indent {
                        let line = text.line(end_line + 1);
                        let mut any = false;
                        let mut ok = true;
                        let mut first = None;
                        for ch in line.chars() {
                            if char_is_line_ending(ch) || ch.is_whitespace() {
                                continue;
                            }
                            if first.is_none() {
                                first = Some(ch);
                            }
                            any = true;
                            let allowed = matches!(
                                ch,
                                ']' | '}' | ')' | '>' | '/' | '<' | ',' | ';' | '.' | '-' | ':'
                            ) || ch.is_ascii_alphanumeric();
                            if !allowed {
                                ok = false;
                                break;
                            }
                        }
                        let looks_like_closer = matches!(first, Some(')' | ']' | '}' | '<'));
                        if any && ok && looks_like_closer {
                            end_line += 1;
                        }
                    }
                }
            }
            if end_line <= start_line {
                continue;
            }
            // Must span ≥ 2 visual content lines.
            let header = text.line_to_char(start_line);
            let target_start = text.line_to_char(start_line + 1);
            let target_end = {
                let line = text.line(end_line);
                let line_start = text.line_to_char(end_line);
                let mut end = line_start + line.len_chars();
                // Exclude trailing line ending.
                while end > line_start {
                    let ch = text.char(end - 1);
                    if char_is_line_ending(ch) {
                        end -= 1;
                    } else {
                        break;
                    }
                }
                end.saturating_sub(1).max(target_start)
            };
            regions.push((FoldObject::Selection, header, target_start..=target_end));
        }
        regions
    }
}

impl FoldContainer {
    fn sort_start_points(&mut self) {
        self.start_points.sort_by(|sfp1, sfp2| {
            let efp1 = &self.end_points[sfp1.link];
            let efp2 = &self.end_points[sfp2.link];
            // Identical folds (same target/object) can appear after :fold --all;
            // treat them as Equal instead of panicking.
            sfp1.target
                .cmp(&sfp2.target)
                .then(efp1.target.cmp(&efp2.target).reverse())
                .then(sfp1.object.cmp(&sfp2.object))
        });

        for (i, sfp) in self.start_points.iter().enumerate() {
            self.end_points[sfp.link].link = i;
        }
    }

    fn sort_end_points(&mut self) {
        self.end_points.sort_by(|efp1, efp2| {
            efp1.target
                .cmp(&efp2.target)
                .then(efp1.link.cmp(&efp2.link).reverse())
        });

        for (i, efp) in self.end_points.iter().enumerate() {
            self.start_points[efp.link].link = i;
        }
    }

    /// Drop folds that share the same (object, start target, end target).
    fn dedupe_identical_folds(&mut self) {
        if self.start_points.len() < 2 {
            return;
        }

        let mut keep = Vec::with_capacity(self.start_points.len());
        keep.push(0);
        for i in 1..self.start_points.len() {
            let prev = &self.start_points[*keep.last().unwrap()];
            let curr = &self.start_points[i];
            let prev_end = self.end_points[prev.link].target;
            let curr_end = self.end_points[curr.link].target;
            if prev.target == curr.target && prev_end == curr_end && prev.object == curr.object {
                continue;
            }
            keep.push(i);
        }

        if keep.len() == self.start_points.len() {
            return;
        }

        let mut new_starts = Vec::with_capacity(keep.len());
        let mut new_ends = Vec::with_capacity(keep.len());
        for (new_i, &old_i) in keep.iter().enumerate() {
            let mut sfp = self.start_points[old_i].clone();
            let mut efp = self.end_points[sfp.link].clone();
            sfp.link = new_i;
            efp.link = new_i;
            new_starts.push(sfp);
            new_ends.push(efp);
        }
        self.start_points = new_starts;
        self.end_points = new_ends;
    }

    /// Normalizes folds and returns start indices of folds to remove.
    ///
    /// # Invariant
    /// Returned folds must be removed.
    fn normalize(&mut self, text: RopeSlice) -> Vec<usize> {
        let range = |fold: Fold| {
            let start = fold.header();
            let end = fold.end.target;
            start..=end
        };

        // Returns `true` if `r1` and `r2` overlap
        let overlap = |r1: &ops::RangeInclusive<_>, r2: &ops::RangeInclusive<_>| {
            let start = max(*r1.start(), *r2.start());
            let end = min(*r1.end(), *r2.end());

            !(start..=end).is_empty()
        };

        // Returns `true` if `r1` spans `r2`
        let span = |r1: &ops::RangeInclusive<_>, r2: &ops::RangeInclusive<_>| {
            let start = max(*r1.start(), *r2.start());
            let end = min(*r1.end(), *r2.end());

            (start..=end) == *r2
        };

        let mut removables = Vec::new();
        for i in 0..self.len() {
            let fold = self.start_points[i].fold(self);
            let is_textobject = matches!(fold.start.object, FoldObject::TextObject(_));

            // Selection folds use the truncate heuristic + adjacent-fold bump so
            // manual folds don't leave a sticky trailer line. Syntax folds must
            // keep the target span: re-applying block_line() here was pushing
            // `) => (` paren folds past their first body line (visible JSX leak).
            let block_start = if is_textobject {
                text.char_to_line(fold.start.target)
            } else {
                let init = fold.start.block_line(text);
                self.start_points
                    .iter()
                    .take(i)
                    .rev()
                    .map(|sfp| sfp.fold(self))
                    .take_while(|&prev_fold| prev_fold.end.line == init - 1)
                    .find_map(|prev_fold| {
                        (!removables.contains(&prev_fold.start_idx())).then_some(init + 1)
                    })
                    .unwrap_or(init)
            };

            // if the subsequent fold that overlaps with the current fold is found,
            // then add the current fold to removables
            if self
                .start_points
                .iter()
                .skip(i + 1)
                .map(|next_sfp| next_sfp.fold(self))
                .take_while(|&next_fold| overlap(&range(fold), &range(next_fold)))
                .find_map(|next_fold| {
                    let fold_range = &range(fold);
                    let next_fold_range = &range(fold);

                    (!span(fold_range, next_fold_range) && !span(next_fold_range, fold_range))
                        .then(|| text.char_to_line(next_fold.header()) - 1)
                })
                .is_some()
            {
                removables.push(i);
                continue;
            }

            let block_end = if is_textobject {
                text.char_to_line(fold.end.target)
            } else {
                fold.end.block_line(text)
            };

            if block_start > block_end {
                removables.push(i);
                continue;
            }

            // Syntax folds must hide at least one line below the header. After
            // edits the target can collapse onto the header line (single-line
            // block including only the header itself); drop such degenerate
            // folds instead of hiding the header.
            if is_textobject {
                let header_line = text.char_to_line(fold.start.header);
                if block_end <= header_line {
                    removables.push(i);
                    continue;
                }
            }

            let sfp = &mut self.start_points[i];
            let efp = &mut self.end_points[sfp.link];

            sfp.set_block(text, block_start);
            efp.set_block(text, block_end);

            // Keep the header line visible for syntax folds: placeholder is an
            // inline annotation at `header`, while the folded block starts on
            // the target line (often the same line as a mid-line opener).
            if is_textobject {
                let start_line = text.char_to_line(sfp.target);
                sfp.line = start_line;
                sfp.char = text.line_to_char(start_line);
                sfp.byte = text.char_to_byte(sfp.char);
                if efp.line < sfp.line || efp.char < sfp.char {
                    efp.set_block(text, sfp.line);
                }
            }
        }

        removables
    }

    // Sets hierarchy of folds.
    fn set_super_links(&mut self) {
        if self.is_empty() {
            return;
        }
        let full_range = 0..=self.len() - 1;
        self.set_super_links_impl(&full_range, None, 0);
    }

    fn set_super_links_impl(
        &mut self,
        range: &ops::RangeInclusive<usize>,
        super_link: Option<usize>,
        nesting: usize,
    ) {
        let mut idx = *range.start();
        while idx <= *range.end() {
            self.start_points[idx].super_link = super_link;
            if idx == *range.end() {
                return;
            }

            let nested_range = {
                let fold = self.start_points[idx].fold(self);
                let start = fold.start_idx() + 1;
                let end = min(*range.end(), fold.end_idx() + nesting);
                start..=end
            };

            if nested_range.is_empty() {
                idx += 1;
            } else {
                self.set_super_links_impl(&nested_range, Some(idx), nesting + 1);
                idx = *nested_range.end() + 1;
            }
        }
    }

    /// Just deletes folds at `start_indices`
    /// # Attention
    /// It is service method.
    /// It is probably not the method you want to use; see `remove` method.
    fn delete(&mut self, start_indices: Vec<usize>) {
        for start_idx in start_indices.into_iter().rev() {
            let end_idx = self.start_points[start_idx].link;

            // remove start point
            self.start_points.remove(start_idx);
            for sfp in self.start_points.iter().skip(start_idx) {
                self.end_points[sfp.link].link -= 1;
            }

            // remove end point
            self.end_points.remove(end_idx);
            for efp in self.end_points.iter().skip(end_idx) {
                self.start_points[efp.link].link -= 1;
            }
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct FoldAnnotations<'a> {
    pub(super) container: Option<&'a FoldContainer>,
    pub(super) current_index: Cell<isize>,
}

impl<'a> FoldAnnotations<'a> {
    pub fn new(container: Option<&'a FoldContainer>) -> Self {
        Self {
            container,
            current_index: Cell::new(0),
        }
    }

    /// `None` when container is empty.
    pub fn container(&self) -> Option<&'a FoldContainer> {
        self.container.filter(|container| !container.is_empty())
    }

    pub fn reset_pos(&self, idx: usize, mut get_idx: impl FnMut(Fold) -> usize) {
        let Some(container) = self.container() else {
            return;
        };

        // Land on the first closed fold at/after idx (nested closed still hides
        // when ancestors are open). Always advance by start_points index.
        let mut new_index = container
            .start_points
            .partition_point(|sfp| get_idx(sfp.fold(container)) < idx);

        while let Some(sfp) = container.start_points.get(new_index) {
            if sfp.closed {
                break;
            }
            new_index += 1;
        }

        self.current_index.set(new_index as isize);
    }

    /// Returns the next *closed* fold if `idx` equals `get_idx(fold)`.
    /// Nested closed folds hide even when an ancestor is open.
    pub fn consume_next(
        &self,
        idx: usize,
        mut get_idx: impl FnMut(Fold) -> usize,
    ) -> Option<Fold<'a>> {
        let container = self.container()?;
        let mut current_index: usize = self.current_index.get().try_into().ok()?;

        loop {
            let fold = container
                .start_points
                .get(current_index)
                .map(|sfp| sfp.fold(container))?;

            let fold_idx = get_idx(fold);

            if fold_idx > idx {
                self.current_index.set(current_index as isize);
                return None;
            }

            if !fold.is_closed() {
                current_index += 1;
                self.current_index.set(current_index as isize);
                continue;
            }

            if fold_idx < idx {
                current_index = Self::skip_past_fold_body(container, current_index, fold);
                self.current_index.set(current_index as isize);
                continue;
            }

            // Inverted / empty blocks must not hide — they'd rewind the
            // FoldedTextItems index and hang motion (j/k).
            if fold.end.line < fold.start.line || fold.end.char < fold.start.char {
                current_index += 1;
                self.current_index.set(current_index as isize);
                continue;
            }

            let next = Self::skip_past_fold_body(container, current_index, fold);
            self.current_index.set(next as isize);
            return Some(fold);
        }
    }

    /// Advance start_points index past `fold` and every fold starting inside it.
    fn skip_past_fold_body(
        container: &FoldContainer,
        from_start_idx: usize,
        fold: Fold<'_>,
    ) -> usize {
        let body_end = fold.end.target;
        let mut i = from_start_idx + 1;
        while let Some(sfp) = container.start_points.get(i) {
            if sfp.target <= body_end {
                i += 1;
            } else {
                break;
            }
        }
        i
    }

    /// Returns the previous *closed* fold if `idx` equals `get_idx(fold)`.
    pub fn consume_prev(
        &self,
        idx: usize,
        mut get_idx: impl FnMut(Fold) -> usize,
    ) -> Option<Fold<'_>> {
        let container = self.container()?;
        let mut current_index: isize = self.current_index.get() - 1;

        loop {
            let Ok(ci) = usize::try_from(current_index) else {
                self.current_index.set(0);
                return None;
            };
            let Some(fold) = container.end_points.get(ci).map(|efp| efp.fold(container)) else {
                self.current_index.set(0);
                return None;
            };

            let fold_idx = get_idx(fold);

            if fold_idx < idx {
                self.current_index.set(current_index + 1);
                return None;
            }

            if !fold.is_closed() {
                current_index -= 1;
                continue;
            }

            if fold_idx > idx {
                current_index -= 1;
                continue;
            }

            self.current_index.set(fold.start_idx() as isize);
            return Some(fold);
        }
    }

    pub fn superest_fold_containing(
        &self,
        idx: usize,
        get_range: impl FnMut(Fold) -> ops::RangeInclusive<usize>,
    ) -> Option<Fold> {
        self.container()
            .and_then(|container| container.superest_fold_containing(idx, get_range))
    }

    /// Returns the number of folded lines that are included in `line_range`.
    /// # Invariant
    /// `line_range` must have non-folded start and end lines.
    pub fn folded_lines_between(&self, line_range: &ops::RangeInclusive<usize>) -> usize {
        let Some(container) = self.container() else {
            return 0;
        };

        container
            .start_points_in_range(line_range, |sfp| sfp.line)
            .iter()
            .map(|sfp| sfp.fold(container))
            .filter(|fold| {
                if !fold.is_closed() {
                    return false;
                }
                // Skip if nested inside another closed fold (already counted).
                let mut ancestor = fold.super_fold(container);
                while let Some(a) = ancestor {
                    if a.is_closed() {
                        return false;
                    }
                    ancestor = a.super_fold(container);
                }
                true
            })
            .map(|fold| fold.end.line - fold.start.line + 1)
            .sum()
    }
}

/// True when `line` looks like a syntactic bridge after a closed fold body —
/// closers followed by an opener that continues onto the next line.
///
/// ExactPage: `}) => (` ends the props object and opens the arrow-fn JSX body.
/// Fixture folds that simply end on a normal text line must not match.
fn line_is_fold_bridge(text: RopeSlice, line: usize) -> bool {
    if line >= text.len_lines() {
        return false;
    }
    let line_slice = text.line(line);
    let trimmed: String = line_slice
        .chars()
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| *c != '\n' && *c != '\r')
        .collect::<String>()
        .trim_end()
        .to_string();
    if trimmed.is_empty() {
        return false;
    }
    // Must start with a closer from the previous construct.
    let first = trimmed.chars().next().unwrap_or('\0');
    if !matches!(first, '}' | ')' | ']' | '>') {
        return false;
    }
    // And still open something afterward (paren / brace / bracket / JSX / arrow).
    let rest = trimmed.trim_start_matches(|c: char| {
        matches!(c, '}' | ')' | ']' | '>' | ',' | ';' | '.') || c.is_whitespace()
    });
    rest.starts_with('(')
        || rest.starts_with('{')
        || rest.starts_with('[')
        || rest.starts_with('<')
        || rest.starts_with("=>")
        || rest.contains("=>")
}
