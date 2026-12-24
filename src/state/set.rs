use std::collections::BTreeMap;

use crate::primitives::{OutPoint, UtxoEntry};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UtxoSet {
    entries: BTreeMap<OutPoint, UtxoEntry>,
}

impl UtxoSet {
    pub fn get(&self, outpoint: &OutPoint) -> Option<&UtxoEntry> {
        self.entries.get(outpoint)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_value(&self) -> u128 {
        self.entries.values().map(|entry| entry.value as u128).sum()
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::OutPoint;

    #[test]
    fn empty_set_works() {
        let set = UtxoSet::default();
        let point = OutPoint {
            txid: [0u8; 32],
            index: 0,
        };

        assert!(set.get(&point).is_none());
        assert_eq!(set.len(), 0);
        assert!(set.is_empty());
        assert_eq!(set.total_value(), 0);
    }
}
