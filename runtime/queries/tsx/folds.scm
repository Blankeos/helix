; inherits: typescript

; Fragments are jsx_element with empty open/close tags in tree-sitter-tsx.
[
  (jsx_element)
  (jsx_self_closing_element)
] @fold
