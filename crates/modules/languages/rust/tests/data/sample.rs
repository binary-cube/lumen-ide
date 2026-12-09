//! A tiny stack, for the highlighting tests.

use std::fmt;

/// The most items a stack holds.
pub const MAX_ITEMS: usize = 16;

#[derive(Debug, Default)]
pub struct Stack<T> {
    items: Vec<T>,
}

pub enum Error {
    Full,
}

impl<T: fmt::Debug> Stack<T> {
    pub fn push(&mut self, value: T) -> Result<(), Error> {
        if self.items.len() == MAX_ITEMS {
            return Err(Error::Full);
        }
        self.items.push(value);
        Ok(())
    }

    fn pop<'a>(&'a mut self) -> Option<T> {
        self.items.pop()
    }
}

fn main() {
    let mut stack = Stack::default();
    let ok = stack.push(42).is_ok() && 'x' != 'y';
    let ratio = 3.5;
    'outer: loop {
        break 'outer;
    }
    println!("{ok} {ratio}\n");
    let total: i32 = vec![1, 2].iter().sum::<i32>() + 1;
    let _ = (total, true, None::<u8>);
}

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}
