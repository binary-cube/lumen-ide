# Visitor

## Intent

Separate an operation from the structure it runs over, so that new operations can be added
without changing the node types: each node "accepts" a visitor and calls the method meant
for its own type.

## The problem it solves

A syntax tree or a query plan has a fixed set of node kinds and many operations over them
(collect symbols, find unused names, export, highlight). Putting each operation into every
node type spreads it everywhere.

## When not to use it

When node kinds change often, every visitor must change too. In languages with exhaustive
`match`, the double dispatch that the pattern exists for is mostly unneeded.

## In Rust

Usually not as a pattern of its own: a closed set of nodes is an `enum`, and an operation is
a function that `match`es on it recursively, the compiler checking every kind is handled.
A visitor trait (one method per kind, with default methods that walk the children) is worth
it only for large trees with many operations that each care about a few kinds.

```rust
pub enum Expr {
    Num(f64),
    Add(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

// One operation: a function with a match, no accept/visit pair.
pub fn eval(e: &Expr) -> f64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Add(a, b) => eval(a) + eval(b),
        Expr::Neg(a) => -eval(a),
    }
}

// Another operation over the same nodes, added without touching them.
pub fn count(e: &Expr) -> usize {
    match e {
        Expr::Num(_) => 1,
        Expr::Add(a, b) => 1 + count(a) + count(b),
        Expr::Neg(a) => 1 + count(a),
    }
}
```

## In this project

Not used in its classic form. Trees are walked by functions that `match` on the node's kind
and recurse, which gives the same separation (operations outside the nodes) without
accept/visit methods:

- `Extractor::walk` in `crates/modules/languages/php/src/intelligence/extract.rs`: walks a
  file's syntax tree and `match`es on `node.kind()` to collect namespaces, imports, types
  and functions.
- `SplitTree` in `crates/platform/workbench/model/domain/src/split_tree.rs`: operations
  (`renumber` and the others) are recursive functions over its `Node` enum.

The syntax trees come from a parsing library whose node kinds are strings, so a typed
visitor trait would have to be generated and kept in step with each grammar; the `match`
keeps each operation in one file instead.

## Related patterns

- [Composite](composite.md): the structure a visitor walks.
- [Iterator](iterator.md): pulls the elements; a visitor pushes an operation to them.
- [Strategy](strategy.md): an operation passed in, for a single algorithm.
