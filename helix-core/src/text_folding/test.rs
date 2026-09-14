use crate::graphemes::next_grapheme_boundary;

use super::*;

use test_utils::new_fold_points;
use test_utils::{fold_points, fold_points_filtered_by};
use test_utils::{folds_eq, folds_eq_by};
use test_utils::{FOLDED_TEXT_SAMPLE, TEXT_SAMPLE};

#[test]
fn fold_text() {
    _ = *FOLDED_TEXT_SAMPLE;
}

#[test]
fn fold_container_from() {
    let mut points = fold_points();
    // Additional Selection points use the truncate/bump heuristic and are
    // removed when they abut the previous fold. Syntax (TextObject) folds keep
    // exact target spans per eager/Zed behavior, so use Selection here to keep
    // covering removal.
    let header =
        TEXT_SAMPLE.line_to_char(73) + TEXT_SAMPLE.line(73).first_non_whitespace_char().unwrap();
    let target = {
        let s = TEXT_SAMPLE.line_to_char(77)
            + TEXT_SAMPLE.line(77).first_non_whitespace_char().unwrap();
        let e =
            TEXT_SAMPLE.line_to_char(77) + TEXT_SAMPLE.line(77).last_non_whitespace_char().unwrap();
        s..=e
    };
    let rm_point = Fold::new_points(*TEXT_SAMPLE, FoldObject::Selection, header, &target);
    points.push(rm_point);

    let container = FoldContainer::from(*TEXT_SAMPLE, points.clone());

    let partial_eq = |sfp1: &StartFoldPoint, sfp2: &StartFoldPoint| -> bool {
        &sfp1.object == &sfp2.object && sfp1.header == sfp2.header && sfp1.target == sfp2.target
    };
    assert!(container.start_points.iter().enumerate().all(|(i, sfp)| {
        let (expected, _) = &points[i];
        if partial_eq(&sfp, expected) {
            return true;
        }
        eprintln!(
            "index = {i}\n\
            sfp = {sfp:#?}\n\
            expected = {expected:#?}"
        );
        false
    }));

    let partial_eq =
        |efp1: &EndFoldPoint, efp2: &EndFoldPoint| -> bool { efp1.target == efp2.target };
    assert!(container.end_points.iter().enumerate().all(|(i, efp)| {
        let (_, expected) = &points[efp.link];
        if partial_eq(&efp, expected) {
            return true;
        }
        eprintln!(
            "index = {i}\n\
            efp = {efp:#?}\n\
            expected = {expected:#?}"
        );
        false
    }));
}

#[test]
fn fold_container_add() {
    let mut points = fold_points();
    points.extend([]);

    let container = &mut FoldContainer::from(
        *TEXT_SAMPLE,
        points
            .iter()
            .cloned()
            .enumerate()
            .filter(|(i, _)| i % 2 == 0)
            .map(|(_, points)| points)
            .collect(),
    );
    container.add(
        *TEXT_SAMPLE,
        points
            .iter()
            .cloned()
            .enumerate()
            .filter(|(i, _)| i % 2 != 0)
            .map(|(_, points)| points)
            .collect(),
    );

    let expected = &FoldContainer::from(*TEXT_SAMPLE, points);
    assert!(folds_eq(container, expected));
}

#[test]
fn fold_container_replace() {
    // replacements, replaced
    let cases = [
        (&[0, 1][..], &[][..]),
        (&[2][..], &[3, 4, 5, 6, 7, 8][..]),
        (&[9][..], &[10, 11][..]),
        (&[12][..], &[13][..]),
        (&[14][..], &[15][..]),
        (&[19][..], &[16, 17, 18][..]),
    ];

    for (case_idx, (replacements, replaced)) in cases.into_iter().enumerate() {
        let container = &mut FoldContainer::from(
            *TEXT_SAMPLE,
            fold_points_filtered_by(|(i, _)| !replacements.contains(i)),
        );
        container.replace(
            *TEXT_SAMPLE,
            fold_points_filtered_by(|(i, _)| replacements.contains(i)),
        );

        let expected = &FoldContainer::from(
            *TEXT_SAMPLE,
            fold_points_filtered_by(|(i, _)| !replaced.contains(i)),
        );

        assert!(
            folds_eq_by(
                container,
                expected,
                |sfp1, sfp2| sfp1 == sfp2,
                |efp1, efp2| efp1.link == efp2.link,
            ),
            "case index = {case_idx}"
        );
    }
}

#[test]
fn fold_container_remove_by_selection() {
    // line from, line to, removed
    // Eager syntax folds keep exact spans: fold 5 covers 19..=25 (not bumped
    // to 20), so a selection touching line 19 also removes fold 5.
    let cases = [
        (0, 0, &[][..]),
        (2, 3, &[][..]),
        (5, 6, &[][..]),
        (6, 7, &[][..]),
        (8, 8, &[2][..]),
        (17, 19, &[2, 4, 5][..]),
        (21, 34, &[2, 5, 6, 9, 10, 11][..]),
        (40, 42, &[12][..]),
        (45, 55, &[12, 13, 15][..]),
    ];

    for (case_idx, (from, to, removed)) in cases.into_iter().enumerate() {
        let selection = &Selection::single(
            TEXT_SAMPLE.line_to_char(from),
            next_grapheme_boundary(*TEXT_SAMPLE, TEXT_SAMPLE.line_to_char(to)),
        );

        let container = &mut FoldContainer::from(*TEXT_SAMPLE, fold_points());
        container.remove_by_selection(*TEXT_SAMPLE, selection);

        let expected = &FoldContainer::from(
            *TEXT_SAMPLE,
            fold_points_filtered_by(|(i, _)| !removed.contains(i)),
        );

        assert!(folds_eq(container, expected), "case index = {case_idx}");
    }
}

#[test]
fn fold_container_throw_range_out_of_folds() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());

    // Cursor inside a closed fold body lands on the header line end (placeholder).
    // Values are line_end_char_index of the innermost closed fold's header.
    let cases = [
        ((1, 1), Range::new(15, 15)), // fold0 header 0
        ((4, 4), Range::new(49, 49)), // fold1 header 3
        ((1, 4), Range::new(15, 49)), // fold0 / fold1
        // Eager syntax folds keep exact spans (no bump), so fold 5 covers
        // 19..=25 and line 19 is innermost in fold 5 (header 14), not fold 2.
        ((19, 63), Range::new(192, 826)), // fold5 header 14 / fold18 header 62
        ((44, 10), Range::new(592, 116)), // fold13 header 41 / fold3 header 8
        // Range::new(77_start, 45_end) is Backward: from=45→fold13, to=prev(77)=line76→fold20
        ((77, 45), Range::new(988, 592)),
    ];

    for (case_idx, ((from, to), expected)) in cases.into_iter().enumerate() {
        let range = Range::new(
            TEXT_SAMPLE.line_to_char(from),
            line_end_char_index(&*TEXT_SAMPLE, to),
        );

        let result = container.throw_range_out_of_folds(*TEXT_SAMPLE, range);
        let expected = expected.with_direction(result.direction());

        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_container_find() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());

    // object, block line range, expected
    let cases = [
        ("0", 1..=1, Some(0)),
        ("a", 1..=1, None),
        ("0", 1..=2, None),
        ("7", 28..=29, Some(7)),
        ("6", 20..=22, Some(6)),
        ("2", 8..=29, Some(2)),
        ("10", 33..=35, Some(10)),
    ];

    for (case_idx, (object, block, expected)) in cases.into_iter().enumerate() {
        let result = container.find(&FoldObject::TextObject(object), &block, |fold| {
            fold.start.line..=fold.end.line
        });
        let expected = expected.map(|idx| container.start_points[idx].fold(container));
        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_container_start_points_in_range() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());

    // block line range, expected
    let cases = [
        (0..=0, None),
        (6..=40, Some(2..=11)),
        (10..=15, Some(3..=3)),
        (55..=70, Some(16..=19)),
        (0..=9, Some(0..=2)),
    ];

    for (case_idx, (block, expected)) in cases.into_iter().enumerate() {
        let result = container.start_points_in_range(&block, |sfp| sfp.line);
        let expected = expected.map_or(&[][..], |range| &container.start_points[range]);
        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_container_fold_containing() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());

    // line, expected
    // Eager syntax folds keep exact target spans (no truncate/bump), so fold
    // 5 covers 19..=25 and line 19 is innermost in 5 (nested in 2), not 2.
    let cases = [
        (0, None),
        (1, Some(0)),
        (7, None),
        (11, Some(3)),
        (9, Some(2)),
        (57, None),
        (78, Some(21)),
        (12, Some(2)),
        (19, Some(5)),
    ];

    for (case_idx, (line, expected)) in cases.into_iter().enumerate() {
        let result = container.fold_containing(line, |fold| fold.start.line..=fold.end.line);
        let expected = expected.map(|idx| container.start_points[idx].fold(container));
        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_container_superest_fold_containing() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());

    // line, expected
    let cases = [
        (0, None),
        (1, Some(0)),
        (7, None),
        (11, Some(2)),
        (9, Some(2)),
        (57, None),
        (78, Some(21)),
        (12, Some(2)),
        (19, Some(2)),
    ];

    for (case_idx, (line, expected)) in cases.into_iter().enumerate() {
        let result =
            container.superest_fold_containing(line, |fold| fold.start.line..=fold.end.line);
        let expected = expected.map(|idx| container.start_points[idx].fold(container));
        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_annotations_folded_lines_between() {
    let container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());
    let annotations = FoldAnnotations::new(Some(container));

    // line range, expected
    let cases = [
        (0..=0, 0),
        (3..=3, 0),
        (0..=3, 1),
        (0..=5, 2),
        (5..=7, 0),
        (5..=30, 22),
        (30..=31, 0),
        (30..=51, 13),
        (51..=51, 0),
        (62..=79, 5),
    ];

    for (case_idx, (line_range, expected)) in cases.into_iter().enumerate() {
        let result = annotations.folded_lines_between(&line_range);
        assert_eq!(result, expected, "case index = {case_idx}");
    }
}

#[test]
fn fold_container_update_by_transaction() {
    use crate::Rope;
    use crate::Transaction;
    use std::cell::RefCell;
    use std::iter::once;

    let init_container = &FoldContainer::from(*TEXT_SAMPLE, fold_points());
    let container = RefCell::new(FoldContainer::from(*TEXT_SAMPLE, fold_points()));

    let object_eq = |fold: Fold, object: &str| {
        matches!(
            fold.object(),
            FoldObject::TextObject(textobject) if *textobject == object
        )
    };

    let decrease_eq = |n: usize| n == init_container.len() - container.borrow().len();

    // a change, an assert function
    let cases: Vec<(_, Box<dyn Fn()>)> = vec![
        (
            // remove the first header char
            (0, 1, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[0].fold(&container);

                assert!(
                    fold.header() == 0 && object_eq(fold, "0") && decrease_eq(0),
                    "fold = {fold:#?}"
                );
            }),
        ),
        (
            // replace the text "丂 line index: " from the 0i line
            (0, 15, Some("new header".into())),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[0].fold(&container);

                assert!(object_eq(fold, "0") && decrease_eq(0), "fold = {fold:#?}");
            }),
        ),
        (
            // replace the trimmed 0i line
            (0, 16, Some("new header".into())),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[0].fold(&container);

                assert!(object_eq(fold, "1") && decrease_eq(1), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the entire 0i line
            (0, 17, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[0].fold(&container);

                assert!(object_eq(fold, "1") && decrease_eq(1), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the first nonwhitespace char of 11i line
            (137, 138, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[3].fold(&container);

                assert!(object_eq(fold, "4") && decrease_eq(1), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the last nonwhitespace char of the 19i line
            (263, 264, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[4].fold(&container);

                assert!(object_eq(fold, "5") && decrease_eq(1), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the 33i entire line
            (486, 504, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[9].fold(&container);

                assert!(object_eq(fold, "9") && decrease_eq(2), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the last nonwhitespace char of the 18i line
            (263, 264, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[4].fold(&container);

                assert!(
                    object_eq(fold, "5") && fold.start.line == 19 && decrease_eq(1),
                    "fold = {fold:#?}"
                );
            }),
        ),
        (
            // remove the 9i entire line
            (117, 136, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[3].fold(&container);

                assert!(object_eq(fold, "3") && decrease_eq(0), "fold = {fold:#?}");
            }),
        ),
        (
            // replace the text "19 乪\n\t" of the 19i-20i lines
            (279, 285, Some("new text\n\t".into())),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[6].fold(&container);

                assert!(object_eq(fold, "6") && decrease_eq(0), "fold = {fold:#?}");
            }),
        ),
        (
            // replace the text "19 乪\n\t\tline" of the 19i-20i lines
            (279, 292, Some("new text\n\t\tnew text".into())),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[6].fold(&container);

                assert!(object_eq(fold, "7") && decrease_eq(1), "fold = {fold:#?}");
            }),
        ),
        (
            // remove the line ending of the 55i line and 56i-57i lines
            // Eager syntax folds keep the exact target end line (55); the old
            // truncate heuristic excluded a trailing line with extra text (54).
            (737, 740, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[15].fold(&container);

                assert!(
                    object_eq(fold, "15") && decrease_eq(0) && fold.end.line == 55,
                    "fold = {fold:#?}"
                );
            }),
        ),
        (
            // remove the line ending of the 33i line
            (502, 503, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[11].fold(&container);

                assert!(
                    object_eq(fold, "11") && decrease_eq(0) && fold.end.line == 34,
                    "fold = {fold:#?}"
                )
            }),
        ),
        (
            // remove the entire 39i-40i lines
            (558, 576, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[12].fold(&container);

                assert!(
                    object_eq(fold, "13") && decrease_eq(1) && fold.is_superest(),
                    "fold = {fold:#?}"
                )
            }),
        ),
    ];

    for (change, assert) in cases {
        let doc = &mut Rope::from(*TEXT_SAMPLE);
        // reset container
        *container.borrow_mut() = init_container.clone();

        let transaction = &Transaction::change(doc, once(change));
        transaction.apply(doc);
        // update container
        container
            .borrow_mut()
            .update_by_transaction(doc.slice(..), *TEXT_SAMPLE, transaction);

        assert();
    }
}

#[test]
fn fold_to_level_closes_exact_depth() {
    use crate::Rope;
    // Nested folds: root depth 0, child depth 1, grandchild depth 2.
    let text = Rope::from("{\n  {\n    {\n      x\n    }\n  }\n}\n");
    let slice = text.slice(..);
    let regions = [
        // root body lines 1..=5
        (0usize, 1..=text.line_to_char(6) - 1),
        // mid body lines 2..=4
        (
            text.line_to_char(1),
            text.line_to_char(2)..=text.line_to_char(5) - 1,
        ),
        // inner body line 3
        (
            text.line_to_char(2),
            text.line_to_char(3)..=text.line_to_char(4) - 1,
        ),
    ];
    let points: Vec<_> = regions
        .into_iter()
        .map(|(header, target)| {
            Fold::new_points_closed(
                slice,
                FoldObject::TextObject("object"),
                header,
                &target,
                false,
            )
        })
        .collect();
    let mut container = FoldContainer::from(slice, points);
    assert_eq!(container.depth(0), 0);
    assert_eq!(container.depth(1), 1);
    assert_eq!(container.depth(2), 2);

    container.fold_to_level(1);
    assert!(container.start_points()[0].closed);
    assert!(!container.start_points()[1].closed);
    assert!(!container.start_points()[2].closed);

    container.fold_to_level(2);
    assert!(!container.start_points()[0].closed);
    assert!(container.start_points()[1].closed);
    assert!(!container.start_points()[2].closed);

    container.fold_to_level(3);
    assert!(!container.start_points()[0].closed);
    assert!(!container.start_points()[1].closed);
    assert!(container.start_points()[2].closed);
}

#[test]
fn normalize_keeps_syntax_fold_target_lines() {
    use crate::Rope;
    // Props object fold ends on line 5; paren body starts on line 6.
    // Selection-style normalize used to bump the paren fold to line 7.
    let src = concat!(
        "const ErrorDisplay = (props: {\n",
        "  code: string\n",
        "  title: string\n",
        "  message: string\n",
        "  children?: JSX.Element\n",
        "}) => (\n",
        "  <div class=\"outer\">\n",
        "    <h1>x</h1>\n",
        "  </div>\n",
        ")\n",
    );
    let text = Rope::from(src);
    let slice = text.slice(..);
    let props_header = 0usize;
    let props_target = text.line_to_char(1)..=(text.line_to_char(5) + 1); // `{` .. `}`
    let paren_header = text.line_to_char(5);
    let paren_target = text.line_to_char(6)..=(text.len_chars() - 2);

    let points = vec![
        Fold::new_points_closed(
            slice,
            FoldObject::TextObject("object"),
            props_header,
            &props_target,
            false,
        ),
        Fold::new_points_closed(
            slice,
            FoldObject::TextObject("paren"),
            paren_header,
            &paren_target,
            false,
        ),
    ];
    let container = FoldContainer::from(slice, points);
    let paren = container.start_points()[1].fold(&container);
    assert_eq!(
        paren.start.line, 6,
        "syntax paren fold must hide from first body line, got start.line={}",
        paren.start.line
    );
    assert!(
        paren.end.line >= 8,
        "paren fold should cover through closing paren line, end.line={}",
        paren.end.line
    );
}

#[test]
fn exactpage_props_then_jsx_visibility() {
    use crate::doc_formatter::{DocumentFormatter, TextFormat};
    use crate::movement::{self, Direction, Movement};
    use crate::selection::Range;
    use crate::text_annotations::TextAnnotations;
    use crate::text_folding::test_utils::new_fold_points;
    use ropey::Rope;

    let text = Rope::from_str(include_str!(
        "/Users/carlo/Desktop/Projects/quarta/src/pages/_error/+Page.tsx"
    ));
    let slice = text.slice(..);

    // Real TSX fold ranges from dump:
    // #2 object props L6-L11
    // #3 arrow_function L6-L22
    // #4 parenthesized_expression L11-L22
    // #5 jsx_element L12-L22
    // (0-based lines: 5,5,10,11)
    // new_fold_points creates folds closed-by-default; open the ones `za` didn't close.
    let folds = vec![
        new_fold_points(slice, "object", 5, 6..=10),
        new_fold_points(slice, "arrow", 5, 6..=21),
        new_fold_points(slice, "paren", 10, 11..=21),
        new_fold_points(slice, "jsx", 11, 12..=21),
    ];
    let mut container = FoldContainer::from(slice, folds);
    for i in 0..container.start_points().len() {
        container.set_closed(i, false);
    }

    // User repro: za on L11 → `}) => (…)` (paren), then za on L8 → props object.
    // (Not jsx-then-object — that path already passed and hid L12–22.)
    let paren_idx = container
        .start_points()
        .iter()
        .position(|s| s.object == crate::text_folding::FoldObject::TextObject("paren"))
        .unwrap();
    let object_idx = container
        .start_points()
        .iter()
        .position(|s| s.object == crate::text_folding::FoldObject::TextObject("object"))
        .unwrap();
    container.set_closed(paren_idx, true);
    container.set_closed(object_idx, true);

    let closed = container.closed_only();
    println!("closed folds:");
    for sfp in closed.start_points() {
        let f = sfp.fold(&closed);
        println!(
            "  {:?} header_line={} start.line={} end.line={} closed={}",
            f.object(),
            slice.char_to_line(f.start.header),
            f.start.line,
            f.end.line,
            f.start.closed
        );
    }

    // Placeholder filter (same logic as document.rs)
    let closed_folds: Vec<_> = closed
        .start_points()
        .iter()
        .map(|s| s.fold(&closed))
        .collect();
    let mut placeholder_lines = Vec::new();
    for fold in &closed_folds {
        let nested_in_closed = fold.super_fold(&closed).is_some()
            || closed_folds.iter().any(|other| {
                other.start.header <= fold.start.header
                    && other.end.target >= fold.end.target
                    && (other.start.header < fold.start.header
                        || other.end.target > fold.end.target)
            })
            || closed.is_adjacent_continuation(slice, *fold);
        let header_line = slice.char_to_line(fold.start.header);
        println!(
            "placeholder candidate {:?} L{} nested={}",
            fold.object(),
            header_line + 1,
            nested_in_closed
        );
        if !nested_in_closed {
            placeholder_lines.push(header_line + 1);
        }
    }
    println!("placeholder lines: {placeholder_lines:?}");

    // Render visible physical lines via DocumentFormatter (soft-wrap off like TSX)
    let mut annotations = TextAnnotations::default();
    annotations.add_folds(&closed);
    let text_fmt = TextFormat {
        soft_wrap: false,
        viewport_width: 120,
        ..TextFormat::default()
    };
    let mut visible_lines = Vec::new();
    let mut last_line = None;
    for g in DocumentFormatter::new_at_prev_checkpoint(slice, &text_fmt, &annotations, 0) {
        if !g.is_virtual() {
            if last_line != Some(g.line_idx) {
                visible_lines.push(g.line_idx + 1);
                last_line = Some(g.line_idx);
            }
        }
    }
    println!("visible physical lines: {visible_lines:?}");

    // Motion from props header L6
    let cursor = slice.line_to_char(5) + slice.line(5).first_non_whitespace_char().unwrap_or(0);
    let mut motion_ann = TextAnnotations::default();
    motion_ann.add_folds(&closed);
    let moved = movement::move_vertically(
        slice,
        Range::point(cursor),
        Direction::Forward,
        1,
        Movement::Move,
        &text_fmt,
        &mut motion_ann,
    );
    let landed = slice.char_to_line(moved.head) + 1;
    println!("j from L6 lands on L{landed}");

    // Nested JSX must stay hidden while closed, and adjacent closed JSX should
    // chain so one `j` from the props header lands past the whole region.
    assert!(
        !visible_lines.iter().any(|&l| (12..=22).contains(&l)),
        "jsx L12–22 should stay hidden under the props fold, visible={visible_lines:?}"
    );
    assert!(
        !placeholder_lines.contains(&11) && !placeholder_lines.contains(&12),
        "paren/JSX after props bridge must not get their own placeholder, placeholders={placeholder_lines:?}"
    );
    assert!(
        landed >= 23,
        "expected j from props header to chain past JSX (L23+), got L{landed}"
    );

    // `k` after that jump must return to the props header, not freeze inside
    // the hidden paren/JSX body.
    let mut back_ann = TextAnnotations::default();
    back_ann.add_folds(&closed);
    let back = movement::move_vertically(
        slice,
        moved,
        Direction::Backward,
        1,
        Movement::Move,
        &text_fmt,
        &mut back_ann,
    );
    let back_line = slice.char_to_line(back.head) + 1;
    println!("k from L{landed} lands on L{back_line}");
    assert_eq!(
        back_line, 6,
        "expected k after chained j to land on props header L6, got L{back_line}"
    );
}

#[test]
fn expand_selection_for_comments_single_closed_fold() {
    use crate::text_folding::test_utils::new_fold_points;
    use crate::{Rope, Selection};

    let doc = Rope::from("fn foo() {\n    let x = 1;\n    let y = 2;\n}\n");
    let text = doc.slice(..);
    let container = FoldContainer::from(text, vec![new_fold_points(text, "fn", 0, 1..=3)]);
    assert!(container.start_points()[0].closed);

    // Cursor on header line should expand to cover hidden body through line 3.
    let cursor = text.line_to_char(0) + 1;
    let sel = Selection::point(cursor);
    let expanded = container.expand_selection_for_comments(text, &sel);
    let (start_line, end_line) = expanded.primary().line_range(text);
    assert_eq!((start_line, end_line), (0, 3), "expanded={expanded:?}");

    // Open fold must not expand.
    let mut open = container.clone();
    open.set_closed(0, false);
    let expanded_open = open.expand_selection_for_comments(text, &sel);
    assert_eq!(expanded_open.primary(), sel.primary());
}

#[test]
fn expand_selection_for_comments_nested_and_adjacent() {
    use crate::text_folding::test_utils::new_fold_points;
    use crate::{Range, Rope, Selection};
    use smallvec::smallvec;

    let src = concat!(
        "fn outer() {\n",       // 0
        "    let a = 1;\n",     // 1
        "    fn inner() {\n",   // 2
        "        let x = 1;\n", // 3
        "    }\n",              // 4
        "    let b = 2;\n",     // 5
        "}\n",                  // 6
        "fn sibling() {\n",     // 7
        "    let z = 3;\n",     // 8
        "}\n",                  // 9
    );
    let doc = Rope::from(src);
    let text = doc.slice(..);
    let container = FoldContainer::from(
        text,
        vec![
            new_fold_points(text, "outer", 0, 1..=6),
            new_fold_points(text, "inner", 2, 3..=4),
            new_fold_points(text, "sibling", 7, 8..=9),
        ],
    );
    // Outer header expands through outer end, covering nested inner too.
    let outer_cursor = text.line_to_char(0) + 1;
    let expanded_outer =
        container.expand_selection_for_comments(text, &Selection::point(outer_cursor));
    assert_eq!(
        expanded_outer.primary().line_range(text),
        (0, 6),
        "outer should cover nested body"
    );

    // Inner-only cursor must not pull in unrelated parent/sibling text.
    let inner_cursor = text.line_to_char(2) + 4;
    let expanded_inner =
        container.expand_selection_for_comments(text, &Selection::point(inner_cursor));
    assert_eq!(
        expanded_inner.primary().line_range(text),
        (2, 4),
        "inner must stay within its own body"
    );

    // Adjacent sibling header alone must not include the other sibling.
    let sibling_cursor = text.line_to_char(7) + 1;
    let expanded_sibling =
        container.expand_selection_for_comments(text, &Selection::point(sibling_cursor));
    assert_eq!(
        expanded_sibling.primary().line_range(text),
        (7, 9),
        "sibling must not leak into outer"
    );

    // Selecting both outer and sibling headers covers everything.
    let both = Selection::new(
        smallvec![
            Range::new(text.line_to_char(0), text.line_to_char(1)),
            Range::new(text.line_to_char(7), text.line_to_char(8)),
        ],
        1,
    );
    let expanded_both = container.expand_selection_for_comments(text, &both);
    assert_eq!(expanded_both.len(), 2);
    assert_eq!(expanded_both.primary_index(), 1);
    let mut lines: Vec<_> = expanded_both
        .ranges()
        .iter()
        .map(|r| r.line_range(text))
        .collect();
    lines.sort();
    assert_eq!(lines, vec![(0, 6), (7, 9)]);
}

#[test]
fn expand_selection_for_comments_direction_and_eof_unicode() {
    use crate::movement::Direction;
    use crate::text_folding::test_utils::new_fold_points;
    use crate::{Range, Rope, Selection};
    use smallvec::smallvec;

    // EOF without trailing newline: fold ends on last line.
    let doc = Rope::from("fn foo() {\n    let x = 1;\n}");
    let text = doc.slice(..);
    assert_eq!(text.len_lines(), 3);
    let container = FoldContainer::from(text, vec![new_fold_points(text, "fn", 0, 1..=2)]);
    let cursor = text.line_to_char(0);
    let expanded = container.expand_selection_for_comments(text, &Selection::point(cursor));
    assert_eq!(expanded.primary().line_range(text), (0, 2));
    assert_eq!(expanded.primary().to(), text.len_chars());

    // Backward direction is preserved.
    let start = text.line_to_char(0) + 2;
    let backward = Selection::new(smallvec![Range::new(start + 1, start)], 0);
    assert_eq!(backward.primary().direction(), Direction::Backward);
    let expanded_backward = container.expand_selection_for_comments(text, &backward);
    assert_eq!(
        expanded_backward.primary().direction(),
        Direction::Backward,
        "direction must survive expansion"
    );
    assert_eq!(expanded_backward.primary().line_range(text), (0, 2));

    // Unicode header/body: char indices, not bytes.
    let udoc = Rope::from("fn föö() { // 🦀\n    let x = \"héllo 🦀\";\n}\n");
    let utext = udoc.slice(..);
    let ucontainer = FoldContainer::from(utext, vec![new_fold_points(utext, "fn", 0, 1..=2)]);
    let ucursor = utext.line_to_char(0) + 2;
    let uexpanded = ucontainer.expand_selection_for_comments(utext, &Selection::point(ucursor));
    assert_eq!(uexpanded.primary().line_range(utext), (0, 2));
    // Expanded range must remain on grapheme/char boundaries.
    assert!(uexpanded.primary().to() <= utext.len_chars());
}

#[test]
fn expand_selection_for_comments_bridge_chain() {
    use crate::text_folding::test_utils::new_fold_points;
    use crate::{Rope, Selection};

    // Props object ending on a syntactic bridge `}) => (` chains into the
    // following paren/JSX fold. Plain adjacent folds must NOT chain.
    let src = concat!(
        "const ErrorDisplay = (props: {\n", // 0
        "  code: string\n",                 // 1
        "  title: string\n",                // 2
        "  message: string\n",              // 3
        "  children?: JSX.Element\n",       // 4
        "}) => (\n",                        // 5 bridge
        "  <div class=\"outer\">\n",        // 6
        "    <h1>x</h1>\n",                 // 7
        "  </div>\n",                       // 8
        ")\n",                              // 9
    );
    let doc = Rope::from(src);
    let text = doc.slice(..);
    let container = FoldContainer::from(
        text,
        vec![
            new_fold_points(text, "object", 0, 1..=5),
            new_fold_points(text, "paren", 5, 6..=9),
        ],
    );
    // Both closed: selecting the first header must chain through the bridge.
    let first = Selection::point(text.line_to_char(0) + 1);
    let expanded = container.expand_selection_for_comments(text, &first);
    assert_eq!(
        expanded.primary().line_range(text),
        (0, 9),
        "bridge-adjacent chain must be included"
    );

    // Selecting only the second header must not pull in the predecessor.
    let second = Selection::point(text.line_to_char(5) + 1);
    let expanded_second = container.expand_selection_for_comments(text, &second);
    assert_eq!(
        expanded_second.primary().line_range(text),
        (5, 9),
        "later chain link must not include predecessor"
    );

    // Plain adjacent folds (no bridge) must not chain.
    let plain = Rope::from("fn a() {\n    x\n}\nfn b() {\n    y\n}\n");
    let ptext = plain.slice(..);
    let pcontainer = FoldContainer::from(
        ptext,
        vec![
            new_fold_points(ptext, "a", 0, 1..=2),
            new_fold_points(ptext, "b", 3, 4..=5),
        ],
    );
    let only_a = pcontainer
        .expand_selection_for_comments(ptext, &Selection::point(ptext.line_to_char(0) + 1));
    assert_eq!(
        only_a.primary().line_range(ptext),
        (0, 2),
        "plain siblings must not merge"
    );
}

#[test]
fn recompute_same_header_nested_inner_only_closed() {
    use crate::text_folding::test_utils::new_fold_points;
    use crate::{Rope, RopeSlice};
    use helix_stdx::rope::RopeSliceExt;

    // Two nested fresh regions share the same header char and object; only
    // their target spans differ. Restoring an inner-only closed fold must
    // prefer the exact inner span, not the first (outer) candidate.
    let doc = Rope::from("h0\nb1\nb2\nb3\nb4\nb5\n");
    let text: RopeSlice = doc.slice(..);
    let header = text.line_to_char(0) + text.line(0).first_non_whitespace_char().unwrap();
    let outer_target = {
        let s = text.line_to_char(1) + text.line(1).first_non_whitespace_char().unwrap();
        let e = text.line_to_char(5) + text.line(5).last_non_whitespace_char().unwrap();
        s..=e
    };
    let inner_target = {
        let s = text.line_to_char(1) + text.line(1).first_non_whitespace_char().unwrap();
        let e = text.line_to_char(3) + text.line(3).last_non_whitespace_char().unwrap();
        s..=e
    };
    let object = FoldObject::TextObject("test");
    let (outer_sfp, outer_efp) =
        Fold::new_points_closed(text, object.clone(), header, &outer_target, false);
    let (inner_sfp, inner_efp) =
        Fold::new_points_closed(text, object.clone(), header, &inner_target, true);
    let mut container =
        FoldContainer::from(text, vec![(outer_sfp, outer_efp), (inner_sfp, inner_efp)]);
    assert_eq!(container.len(), 2);

    // Fresh rescan yields the same two spans, both open.
    let fresh = vec![
        (object.clone(), header, outer_target.clone()),
        (object.clone(), header, inner_target.clone()),
    ];
    container.recompute(text, fresh);

    assert_eq!(container.len(), 2, "one-to-one must keep both regions");
    // Identify outer/inner by target span (same header).
    let mut states: Vec<(usize, usize, bool)> = container
        .start_points()
        .iter()
        .map(|s| {
            let end = container.end_points()[s.link].target;
            (s.target, end, s.closed)
        })
        .collect();
    states.sort();
    assert_eq!(states.len(), 2);
    // Outer (larger span) must stay open; inner (exact) must stay closed.
    let outer_end = text.line_to_char(5) + text.line(5).last_non_whitespace_char().unwrap();
    let inner_end = text.line_to_char(3) + text.line(3).last_non_whitespace_char().unwrap();
    let outer_state = states.iter().find(|(_, e, _)| *e == outer_end).unwrap();
    let inner_state = states.iter().find(|(_, e, _)| *e == inner_end).unwrap();
    assert!(!outer_state.2, "outer must stay open, got {states:?}");
    assert!(
        inner_state.2,
        "inner exact span must restore closed, got {states:?}"
    );
}

#[test]
fn recompute_same_header_nested_both_closed_one_to_one() {
    use crate::{Rope, RopeSlice};
    use helix_stdx::rope::RopeSliceExt;

    let doc = Rope::from("h0\nb1\nb2\nb3\nb4\nb5\n");
    let text: RopeSlice = doc.slice(..);
    let header = text.line_to_char(0) + text.line(0).first_non_whitespace_char().unwrap();
    let outer_target = {
        let s = text.line_to_char(1) + text.line(1).first_non_whitespace_char().unwrap();
        let e = text.line_to_char(5) + text.line(5).last_non_whitespace_char().unwrap();
        s..=e
    };
    let inner_target = {
        let s = text.line_to_char(1) + text.line(1).first_non_whitespace_char().unwrap();
        let e = text.line_to_char(3) + text.line(3).last_non_whitespace_char().unwrap();
        s..=e
    };
    let object = FoldObject::TextObject("test");
    let (o_s, o_e) = Fold::new_points_closed(text, object.clone(), header, &outer_target, true);
    let (i_s, i_e) = Fold::new_points_closed(text, object.clone(), header, &inner_target, true);
    let mut container = FoldContainer::from(text, vec![(o_s, o_e), (i_s, i_e)]);
    assert!(container.start_points().iter().all(|s| s.closed));

    let fresh = vec![
        (object.clone(), header, outer_target),
        (object.clone(), header, inner_target),
    ];
    container.recompute(text, fresh);

    assert_eq!(container.len(), 2);
    assert!(
        container.start_points().iter().all(|s| s.closed),
        "both nested folds must restore closed one-to-one, got {:?}",
        container.start_points()
    );
    // Ensure they are distinct spans (outer vs inner), not both mapped to outer.
    let mut ends: Vec<usize> = container
        .start_points()
        .iter()
        .map(|s| container.end_points()[s.link].target)
        .collect();
    ends.sort();
    ends.dedup();
    assert_eq!(
        ends.len(),
        2,
        "must keep distinct outer/inner ends, got {ends:?}"
    );
}

#[test]
fn recompute_same_header_rescan_edit_prefers_closest_boundaries() {
    use crate::{Rope, RopeSlice};
    use helix_stdx::rope::RopeSliceExt;

    // Rescan after an edit extends the inner body by one line. The old inner
    // closed fold must follow its closest fresh inner span, not the outer,
    // even though overlap sizes tie.
    let doc = Rope::from("h0\nb1\nb2\nb3\nb4\nb5\n");
    let text: RopeSlice = doc.slice(..);
    let header = text.line_to_char(0) + text.line(0).first_non_whitespace_char().unwrap();
    let mk_target = |from_line: usize, to_line: usize| {
        let s = text.line_to_char(from_line)
            + text.line(from_line).first_non_whitespace_char().unwrap();
        let e = text.line_to_char(to_line) + text.line(to_line).last_non_whitespace_char().unwrap();
        s..=e
    };
    let object = FoldObject::TextObject("test");
    let old_outer = mk_target(1, 5);
    let old_inner = mk_target(1, 3);
    let (o_s, o_e) = Fold::new_points_closed(text, object.clone(), header, &old_outer, false);
    let (i_s, i_e) = Fold::new_points_closed(text, object.clone(), header, &old_inner, true);
    let mut container = FoldContainer::from(text, vec![(o_s, o_e), (i_s, i_e)]);

    // Fresh rescan: inner grew to 1..=4, outer unchanged.
    let fresh_inner = mk_target(1, 4);
    let fresh_outer = mk_target(1, 5);
    container.recompute(
        text,
        vec![
            (object.clone(), header, fresh_outer.clone()),
            (object.clone(), header, fresh_inner.clone()),
        ],
    );

    assert_eq!(container.len(), 2);
    let closed: Vec<(usize, usize)> = container
        .start_points()
        .iter()
        .filter(|s| s.closed)
        .map(|s| (s.target, container.end_points()[s.link].target))
        .collect();
    assert_eq!(closed.len(), 1, "only inner must be closed, got {closed:?}");
    assert_eq!(
        closed[0],
        (*fresh_inner.start(), *fresh_inner.end()),
        "closed must be closest fresh inner span, got {closed:?}"
    );
}
