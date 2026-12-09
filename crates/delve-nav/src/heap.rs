//! A binary heap that orders what ties as Go's container/heap does, so a search here takes the same
//! places in the same order as the Go server's, and finds the same ways.

/// Items, least first by `less`, kept as Go's container/heap keeps them.
pub(crate) struct GoHeap<T> {
    items: Vec<T>,
}

impl<T> GoHeap<T> {
    pub(crate) fn new() -> GoHeap<T> {
        GoHeap { items: Vec::new() }
    }

    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// heap.Push.
    pub(crate) fn push(&mut self, x: T, less: impl Fn(&T, &T) -> bool) {
        self.items.push(x);
        let mut j = self.items.len() - 1;
        while j > 0 {
            let i = (j - 1) / 2; // the parent
            if !less(&self.items[j], &self.items[i]) {
                break;
            }
            self.items.swap(i, j);
            j = i;
        }
    }

    /// heap.Pop: the least, or None for none.
    pub(crate) fn pop(&mut self, less: impl Fn(&T, &T) -> bool) -> Option<T> {
        if self.items.is_empty() {
            return None;
        }
        let n = self.items.len() - 1;
        self.items.swap(0, n);
        let mut i = 0;
        loop {
            let j1 = 2 * i + 1;
            if j1 >= n {
                break;
            }
            let mut j = j1; // the left child
            let j2 = j1 + 1;
            if j2 < n && less(&self.items[j2], &self.items[j1]) {
                j = j2;
            }
            if !less(&self.items[j], &self.items[i]) {
                break;
            }
            self.items.swap(i, j);
            i = j;
        }
        self.items.pop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pops_least_first() {
        let mut h = GoHeap::new();
        let less = |a: &(f64, usize), b: &(f64, usize)| a.0 < b.0;
        for (i, r) in [5.0, 1.0, 3.0, 1.0, 4.0].into_iter().enumerate() {
            h.push((r, i), less);
        }
        let mut got = Vec::new();
        while let Some((r, _)) = h.pop(less) {
            got.push(r);
        }
        assert_eq!(got, vec![1.0, 1.0, 3.0, 4.0, 5.0]);
        assert_eq!(h.len(), 0);
    }
}
