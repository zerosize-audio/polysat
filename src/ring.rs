//! A fixed-length history with a contiguous view, oldest first.

#[derive(Clone, Debug)]
pub(crate) struct History<T = f64> {
    buf: Vec<T>,
    len: usize,
    pos: usize,
}

impl<T: Copy> History<T> {
    pub(crate) fn new(len: usize, fill: T) -> Self {
        assert!(len > 0, "a history holds at least one value");
        Self { buf: vec![fill; 2 * len], len, pos: 0 }
    }

    /// Stores `x` and returns the value stored `len` pushes ago.
    pub(crate) fn push(&mut self, x: T) -> T {
        let old = std::mem::replace(&mut self.buf[self.pos], x);
        self.buf[self.pos + self.len] = x;
        // `pos` is the number of pushes modulo `len`, kept without a division.
        self.pos += 1;
        if self.pos == self.len {
            self.pos = 0;
        }
        old
    }

    /// The last `len` values, oldest first.
    pub(crate) fn window(&self) -> &[T] {
        &self.buf[self.pos..self.pos + self.len]
    }

    /// Forgets everything, as if `x` had been pushed `len` times.
    pub(crate) fn fill(&mut self, x: T) {
        self.buf.fill(x);
    }
}

/// A fixed delay: `push` returns the value pushed `len` pushes ago. Half the work of a
/// [`History`], for where no view of the past is needed.
#[derive(Clone, Debug)]
pub(crate) struct Delay<T = f64> {
    buf: Vec<T>,
    pos: usize,
}

impl<T: Copy> Delay<T> {
    pub(crate) fn new(len: usize, fill: T) -> Self {
        assert!(len > 0, "a delay holds at least one value");
        Self { buf: vec![fill; len], pos: 0 }
    }

    pub(crate) fn push(&mut self, x: T) -> T {
        let old = std::mem::replace(&mut self.buf[self.pos], x);
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
        old
    }

    /// Forgets everything, as if `x` had been pushed `len` times.
    pub(crate) fn fill(&mut self, x: T) {
        self.buf.fill(x);
    }
}
