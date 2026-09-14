; inherits: javascript

; Fragments are jsx_element with empty open/close tags in tree-sitter-javascript.
; Opening/self-closing elements fold multi-line attributes (Zed-like `<Tag…>`).
; jsx_expression folds `{ … }` prop values (e.g. `fallback={…}`).
[
  (jsx_element)
  (jsx_self_closing_element)
  (jsx_opening_element)
  (jsx_expression)
] @fold
