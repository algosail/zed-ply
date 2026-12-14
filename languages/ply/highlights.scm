; Scan order when reading Ply v3. Loud marks are rare boundaries.
; Quotation brackets [] are the code/value boundary.
; Directives (.def, ..def, ..opaque, .data, ...) and runes (; == = : * >>) mark declarations and updates.
; -- -> => .. and | shape a scheme, a match arm, a constraint, or variants.
; Symbols (.name, .Type) name methods, record fields, variables, renames, and aliases.
; Parentheses, record braces, array angles, qualifier slashes, commas, and dots stay quiet.

(doc_comment) @comment.doc
(comment) @comment
(string) @string
(number) @number
(integer) @number
(boolean) @boolean
(unit) @constant.builtin
(directive) @keyword
(type_identifier) @type
(type_symbol) @type
(symbol) @function
(stack_tail) @variable.special
(field) @property
(operator) @operator
(rune) @keyword
(identifier) @variable

[
  "["
  "]"
] @punctuation.special

[
  "("
  ")"
  "{"
  "}"
  "<"
  ">"
  ","
  "."
] @punctuation

(qualified "/" @punctuation)
