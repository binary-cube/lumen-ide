# Composite

## Intent

Compose objects into trees and let callers treat a single object and a group of objects the
same way, through one interface.

## The problem it solves

A layout of nested splits, a view made of parts that are themselves views, a menu with
submenus: code that walks them should not care whether it holds a leaf or a branch.

## When not to use it

When the structure is flat, a `Vec` is enough. Forcing leaves and branches into one
interface can make leaves answer operations that only make sense for groups; then two
types are clearer.

## In Rust

An `enum` with a leaf and a branch variant (the branch holding children of the same
`enum`) and recursive functions over it; or a trait implemented both by leaves and by a
container that forwards to its children.

```rust
#[derive(Debug, Clone)]
pub enum Node {
    Leaf { name: String, size: u64 },
    Group { name: String, children: Vec<Node> },
}

impl Node {
    /// The same question for a leaf and for a whole group.
    pub fn size(&self) -> u64 {
        match self {
            Node::Leaf { size, .. } => *size,
            Node::Group { children, .. } => children.iter().map(Node::size).sum(),
        }
    }

    pub fn count(&self) -> usize {
        match self {
            Node::Leaf { .. } => 1,
            Node::Group { children, .. } => children.iter().map(Node::count).sum(),
        }
    }
}
```

## In this project

- `SplitTree` in `crates/platform/workbench/model/domain/src/split_tree.rs`: the editor
  groups' layout, a private `Node` enum of `Leaf(group)` and `Branch { dir, children }`;
  splitting, removing and laying out walk it the same at every depth.
- `Control` and `Controls` in `crates/platform/ui/components/ui-components/src/control/`:
  a view hands its parts as one list (`Parts`), and a part can itself be a view
  (`Embedded`, `TabView` in `control/views.rs`) or an optional part (`impl Control for
  Option<C>` in `control/wrappers.rs`) answering the same contract.
- `Node` in `crates/modules/project/folder-sizes/domain/src/lib.rs`: a measured folder,
  its children folders and files, each with its size.

## Related patterns

- [Iterator](iterator.md): walks a composite.
- [Visitor](visitor.md): runs an operation over a composite's nodes.
- [Chain of Responsibility](chain-of-responsibility.md): often runs along a composite's path.
- [Decorator](decorator.md): one child, same interface; a composite has many.
- [Flyweight](flyweight.md): shared leaves.
