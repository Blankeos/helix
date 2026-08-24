; inherits: javascript

; Fragments are jsx_element with empty open/close tags in tree-sitter-javascript.
[
  (jsx_element)
  (jsx_self_closing_element)
] @fold
