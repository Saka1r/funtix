pub const MIN_UNITS_PER_FNT: u64 = 100_000_000;
pub const INITIAL_SUBSIDY: u64 = 50 * MIN_UNITS_PER_FNT;
pub const HALVING_INTERVAL: u32 = 100; // for testing 100, 
// main 210000

pub fn subsidy(height: u32) -> u64 {
    let halvings = height / HALVING_INTERVAL;

    if halvings >= 64 {
        return 0;
    }

    INITIAL_SUBSIDY >> halvings
}
