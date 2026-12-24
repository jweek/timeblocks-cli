/// A row of flags, one for each tick of a range
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bits {
    size: usize,
    words: Vec<u32>,
}

impl Bits {
    pub fn new(size: usize) -> Bits {
        Bits { size, words: vec![0; size.div_ceil(32)] }
    }

    /// the number of flags
    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// the flag at an index. false past the end
    pub fn get(&self, index: usize) -> bool {
        index < self.size && self.words[index >> 5] & (1 << (index & 31)) != 0
    }

    pub fn set(&mut self, index: usize) {
        self.words[index >> 5] |= 1 << (index & 31);
    }

    /// the indexes of the flags that are on
    pub fn ones(&self) -> Vec<usize> {
        (0..self.size).filter(|i| self.get(*i)).collect()
    }
}
