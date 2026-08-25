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
    // additional points will be removed
    points.extend(
        [("rm", 73, 77..=77)]
            .into_iter()
            .map(|(object, header_line, target_lines)| {
                new_fold_points(*TEXT_SAMPLE, object, header_line, target_lines)
            }),
    );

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
    let cases = [
        (0, 0, &[][..]),
        (2, 3, &[][..]),
        (5, 6, &[][..]),
        (6, 7, &[][..]),
        (8, 8, &[2][..]),
        (17, 19, &[2, 4][..]),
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
        ((1, 1), Range::new(15, 15)),     // fold0 header 0
        ((4, 4), Range::new(49, 49)),     // fold1 header 3
        ((1, 4), Range::new(15, 49)),     // fold0 / fold1
        // line 19 is before fold5's first non-ws, so innermost closed is fold2
        ((19, 63), Range::new(82, 826)),  // fold2 header 6 / fold18 header 62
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
    let cases = [
        (0, None),
        (1, Some(0)),
        (7, None),
        (11, Some(3)),
        (9, Some(2)),
        (57, None),
        (78, Some(21)),
        (12, Some(2)),
        (19, Some(2)),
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
            (737, 740, None),
            Box::new(|| {
                let container = container.borrow();
                let fold = container.start_points[15].fold(&container);

                assert!(
                    object_eq(fold, "15") && decrease_eq(0) && fold.end.line == 54,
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
        (text.line_to_char(1), text.line_to_char(2)..=text.line_to_char(5) - 1),
        // inner body line 3
        (text.line_to_char(2), text.line_to_char(3)..=text.line_to_char(4) - 1),
    ];
    let points: Vec<_> = regions
        .into_iter()
        .map(|(header, target)| {
            Fold::new_points_closed(slice, FoldObject::TextObject("object"), header, &target, false)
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
    let cursor = slice.line_to_char(5)
        + slice.line(5).first_non_whitespace_char().unwrap_or(0);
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
