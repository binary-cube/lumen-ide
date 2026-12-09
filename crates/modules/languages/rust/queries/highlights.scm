; Rust. On the same node the first pattern wins: the specific ones come first.

[
  (line_comment)
  (block_comment)
] @comment

; Literals.
(escape_sequence) @string.escape
[
  (string_literal)
  (raw_string_literal)
] @string
(char_literal) @string
[
  (integer_literal)
  (float_literal)
] @number
(boolean_literal) @boolean

; Attributes (`#[derive(Debug)]`, `#![allow(…)]`): the whole of them.
(attribute_item) @attribute
(inner_attribute_item) @attribute

; Macros (`println!`, `vec!`, `macro_rules!`).
(macro_invocation
  macro: (identifier) @function.builtin
  "!" @function.builtin)
(macro_invocation
  macro: (scoped_identifier
    name: (identifier) @function.builtin)
  "!" @function.builtin)
"macro_rules!" @keyword
(macro_definition
  name: (identifier) @function.builtin)
(metavariable) @variable.parameter

; Functions: declared, called (also through a path, a method, a turbofish).
(function_item
  name: (identifier) @function)
(function_signature_item
  name: (identifier) @function)
(call_expression
  function: (identifier) @function.call)
(call_expression
  function: (scoped_identifier
    name: (identifier) @function.call))
(call_expression
  function: (field_expression
    field: (field_identifier) @function.method))
(generic_function
  function: (identifier) @function.call)
(generic_function
  function: (scoped_identifier
    name: (identifier) @function.call))
(generic_function
  function: (field_expression
    field: (field_identifier) @function.method))

; Types.
(primitive_type) @type.builtin
(type_identifier) @type
(scoped_identifier
  path: (identifier) @type
  (#match? @type "^[A-Z]"))
(enum_variant
  name: (identifier) @constant)
((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))
((identifier) @type
  (#match? @type "^[A-Z][a-zA-Z0-9_]*$"))
(const_item
  name: (identifier) @constant)
(static_item
  name: (identifier) @constant)

; Names.
(parameter
  pattern: (identifier) @variable.parameter)
(closure_parameters
  (identifier) @variable.parameter)
(field_identifier) @property
(shorthand_field_identifier) @property
(lifetime) @label
(label) @label
(self) @variable.builtin
[
  (crate)
  (super)
] @keyword
(mutable_specifier) @keyword

; Keywords.
[
  "as"
  "async"
  "await"
  "break"
  "const"
  "continue"
  "default"
  "dyn"
  "else"
  "enum"
  "extern"
  "fn"
  "for"
  "gen"
  "if"
  "impl"
  "in"
  "let"
  "loop"
  "match"
  "mod"
  "move"
  "pub"
  "raw"
  "ref"
  "return"
  "static"
  "struct"
  "trait"
  "try"
  "type"
  "union"
  "unsafe"
  "use"
  "where"
  "while"
  "yield"
] @keyword

[
  "="
  "+="
  "-="
  "*="
  "/="
  "%="
  "&="
  "|="
  "^="
  "<<="
  ">>="
  "!"
  "-"
  "&"
  "=="
  "!="
  ">"
  ">="
  "<="
  "<"
  "^"
  "|"
  "<<"
  ">>"
  "+"
  "*"
  "/"
  "%"
  "&&"
  "||"
  "?"
  ".."
  "..="
  "=>"
  "->"
] @operator

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ";"
  "."
  ","
  ":"
  "::"
] @punctuation.delimiter
