use std::ops::{Index, IndexMut};

/// The parts of one kind in a Lua state, each named by its place. A place the collector frees goes to the next part
/// made, the lowest first, so a run makes the same places each time it is run.
#[derive(Debug, Clone)]
pub(crate) struct Slots<T> {
    items: Vec<T>,
    /// The free places, the lowest last.
    free: Vec<usize>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self { items: Vec::new(), free: Vec::new() }
    }
}

impl<T> Slots<T> {
    /// Slots of these parts, the free places among them in rising order: None where one is out of order or out of
    /// range.
    pub(crate) fn from_parts(items: Vec<T>, free: &[usize]) -> Option<Self> {
        let rising = free.windows(2).all(|pair| pair[0] < pair[1]);
        (rising && free.last().is_none_or(|&last| last < items.len()))
            .then(|| Self { items, free: free.iter().rev().copied().collect() })
    }

    /// Puts a part in the lowest free place, or a new one.
    pub(crate) fn add(&mut self, item: T) -> usize {
        if let Some(place) = self.free.pop() {
            self.items[place] = item;
            return place;
        }
        self.items.push(item);
        self.items.len() - 1
    }

    /// Every place's part, a free place's one left empty.
    pub(crate) fn items(&self) -> &[T] {
        &self.items
    }

    pub(crate) fn items_mut(&mut self) -> &mut [T] {
        &mut self.items
    }

    pub(crate) const fn len(&self) -> usize {
        self.items.len()
    }

    /// The free places, in rising order.
    pub(crate) fn free(&self) -> impl Iterator<Item = usize> + '_ {
        self.free.iter().rev().copied()
    }

    /// Each part not in a free place, with its place, in order.
    pub(crate) fn live(&self) -> impl Iterator<Item = (usize, &T)> {
        let mut free = self.free().peekable();
        self.items.iter().enumerate().filter(move |&(place, _)| free.next_if_eq(&place).is_none())
    }

    /// Frees each place not kept, leaving `empty` there; free places past the last kept are dropped.
    pub(crate) fn sweep(&mut self, kept: &[bool], empty: impl Fn() -> T) {
        let length = kept.iter().rposition(|&kept| kept).map_or(0, |last| last + 1);
        self.items.truncate(length);
        self.free = (0..length).rev().filter(|&place| !kept[place]).collect();
        for &place in &self.free {
            self.items[place] = empty();
        }
    }
}

impl<T> Index<usize> for Slots<T> {
    type Output = T;

    fn index(&self, place: usize) -> &T {
        &self.items[place]
    }
}

impl<T> IndexMut<usize> for Slots<T> {
    fn index_mut(&mut self, place: usize) -> &mut T {
        &mut self.items[place]
    }
}
