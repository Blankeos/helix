//! Eager fold-region collection from `folds.scm` with indent fallback.

use std::ops::RangeInclusive;

use helix_core::graphemes::ensure_grapheme_boundary_prev;
use helix_core::syntax::Loader;
use helix_core::text_folding::{FoldContainer, FoldObject};
use helix_core::RopeSlice;

use crate::Document;

/// Collect fold regions for `doc`: syntax `@fold` captures when available,
/// merged with indent-based fallback. Heavily overlapping indent ranges are
/// dropped in favor of syntax ranges.
pub fn collect_fold_regions(
    doc: &Document,
    loader: &Loader,
) -> Vec<(FoldObject, usize, RangeInclusive<usize>)> {
    let text = doc.text().slice(..);
    let tab_width = doc.tab_width();

    let mut syntax_regions = Vec::new();
    if let (Some(syntax), Some(lang_config)) = (doc.syntax(), doc.language_config()) {
        if let Some(fold_query) = loader.fold_query(lang_config.language()) {
            let root = syntax.tree().root_node();
            for (byte_start, byte_end) in fold_query.fold_ranges(&root, text) {
                if let Some(region) = syntax_byte_range_to_region(text, byte_start, byte_end) {
                    syntax_regions.push(region);
                }
            }
        }
    }

    let indent = FoldContainer::indent_regions(text, tab_width);

    if syntax_regions.is_empty() {
        return indent;
    }

    // Prefer syntax ranges; keep indent ranges that do not heavily overlap them.
    let mut merged = syntax_regions;
    for (object, header, range) in indent {
        let overlaps = merged
            .iter()
            .any(|(_, _, syn_range)| heavily_overlaps(syn_range, &range));
        if !overlaps {
            merged.push((object, header, range));
        }
    }
    merged
}

fn syntax_byte_range_to_region(
    text: RopeSlice,
    byte_start: usize,
    byte_end: usize,
) -> Option<(FoldObject, usize, RangeInclusive<usize>)> {
    if byte_start >= byte_end || byte_end > text.len_bytes() {
        return None;
    }

    let start_char = text.byte_to_char(byte_start);
    // byte_end is exclusive — last char of the node (includes closing `}` / `]`).
    let end_char_excl = text.byte_to_char(byte_end);
    if end_char_excl <= start_char {
        return None;
    }
    let last_char = end_char_excl - 1;

    let start_line = text.char_to_line(start_char);
    let end_line = text.char_to_line(last_char);
    // Need at least one body line below the header.
    if end_line <= start_line {
        return None;
    }

    let header = ensure_grapheme_boundary_prev(text, text.line_to_char(start_line));

    // Never absorb the next line — a following `),` / `}` usually belongs to a
    // parent (JSX under an arrow, nested object under root). Same-line trailers
    // like `});` are already on end_line and surface via the placeholder.

    let target_start = ensure_grapheme_boundary_prev(text, text.line_to_char(start_line + 1));
    // Inclusive last char of the node's last line (includes closing `}` / `</>`).
    let end_line_start = text.line_to_char(end_line);
    let end_line_slice = text.line(end_line);
    let mut end_excl = end_line_start + end_line_slice.len_chars();
    while end_excl > end_line_start {
        let ch = text.char(end_excl - 1);
        if helix_core::chars::char_is_line_ending(ch) {
            end_excl -= 1;
        } else {
            break;
        }
    }
    let target_end =
        ensure_grapheme_boundary_prev(text, end_excl.saturating_sub(1).max(target_start));

    if target_start > target_end {
        return None;
    }

    Some((
        FoldObject::TextObject("fold"),
        header,
        target_start..=target_end,
    ))
}

/// True when the overlap covers ≥80% of the smaller range.
fn heavily_overlaps(a: &RangeInclusive<usize>, b: &RangeInclusive<usize>) -> bool {
    let overlap_start = (*a.start()).max(*b.start());
    let overlap_end = (*a.end()).min(*b.end());
    if overlap_start > overlap_end {
        return false;
    }
    let overlap = overlap_end - overlap_start + 1;
    let a_len = a.end().saturating_sub(*a.start()).saturating_add(1);
    let b_len = b.end().saturating_sub(*b.start()).saturating_add(1);
    // Used only to drop indent ranges that collide with syntax. Containment
    // counts as overlap so a short indent fold ending on a nested `}` cannot
    // steal `za` from a longer jsx_opening_element attrs fold. Syntax⊂syntax
    // nesting (attrs ⊂ element) never goes through this filter.
    let smaller = a_len.min(b_len).max(1);
    overlap.saturating_mul(10) >= smaller.saturating_mul(8)
}

#[cfg(test)]
mod tests {
    use super::heavily_overlaps;

    #[test]
    fn indent_contained_in_syntax_counts_as_overlap() {
        // Bad indent fold ending at nested `}` must not survive beside attrs fold.
        let attrs = 2..=14;
        let indent = 2..=10;
        assert!(heavily_overlaps(&attrs, &indent));
        assert!(heavily_overlaps(&indent, &attrs));
    }

    #[test]
    fn near_duplicate_ranges_still_overlap() {
        let a = 10..=20;
        let b = 11..=21;
        assert!(heavily_overlaps(&a, &b));
    }
}
