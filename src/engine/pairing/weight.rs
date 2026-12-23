//! Weights that keep several criteria in strict priority order.
//!
//! The rules say that no improvement in a criterion can make up for a loss in a more important
//! one. Every criterion is a digit of one big number, and the more important ones take the
//! higher digits. The number does not fit in an i128, so it is split in several of them, which
//! are compared from first to last.

/// Room left in each i128 for the sums the matching algorithm makes.
const USABLE_BITS: u32 = 90;

pub type Weight = Vec<i128>;

#[derive(Default)]
pub struct WeightBuilder {
    parts: Weight,
    bits_used: u32,
}

impl WeightBuilder {
    /// Adds the next criterion. `limit` is the largest absolute value that the criterion can add
    /// up to in a whole pairing. The same criteria and limits must be pushed for every pair.
    pub fn push(&mut self, value: i64, limit: usize) {
        // The digit must be able to hold any difference between -limit and +limit
        let bits = usize::BITS - (2 * limit + 1).leading_zeros();
        self.push_bits(value, bits);
    }

    /// Adds a yes/no criterion that at most one pair of the pairing can fulfil.
    pub fn push_wanted(&mut self, fulfilled: bool) {
        self.push_bits(i64::from(fulfilled), 1);
    }

    /// The opposite of `push_wanted`, something to avoid.
    pub fn push_unwanted(&mut self, fulfilled: bool) {
        self.push_bits(-i64::from(fulfilled), 1);
    }

    fn push_bits(&mut self, value: i64, bits: u32) {
        if self.parts.is_empty() || self.bits_used + bits > USABLE_BITS {
            self.parts.push(0);
            self.bits_used = 0;
        }
        if let Some(part) = self.parts.last_mut() {
            *part = (*part << bits) + i128::from(value);
        }
        self.bits_used += bits;
    }

    pub fn build(self) -> Weight {
        self.parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weight(values: &[i64]) -> Weight {
        let mut builder = WeightBuilder::default();
        for &value in values {
            builder.push(value, 1000);
        }
        builder.build()
    }

    #[test]
    fn an_important_criterion_always_wins() {
        assert!(weight(&[1, -1000]) > weight(&[0, 1000]));
        assert!(weight(&[0, 1]) > weight(&[0, 0]));
        assert!(weight(&[-1, 1000]) < weight(&[0, -1000]));
    }

    #[test]
    fn many_criteria_keep_their_order() {
        let mut better = vec![0; 40];
        let mut worse = vec![0; 40];
        better[20] = 1;
        worse[21..].fill(1000);
        assert!(weight(&better) > weight(&worse));
    }
}
