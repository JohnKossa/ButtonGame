use std::time::{SystemTime, UNIX_EPOCH};

/// Small xorshift random number generator. Good enough for gameplay randomness,
/// and seedable so tests are repeatable.
#[derive(Clone, Debug)]
pub struct Rng{
	state: u64,
}

impl Rng{
	pub fn new(seed: u64) -> Rng{
		//xorshift must never be seeded with 0
		Rng{ state: seed.max(1) }
	}

	pub fn from_time() -> Rng{
		let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
		Rng::new(nanos)
	}

	pub fn next_u64(&mut self) -> u64{
		let mut x = self.state;
		x ^= x << 13;
		x ^= x >> 7;
		x ^= x << 17;
		self.state = x;
		x
	}

	/// Uniform in min..=max
	pub fn range(&mut self, min: u32, max: u32) -> u32{
		if max <= min{
			return min;
		}
		min + (self.next_u64() % (max - min + 1) as u64) as u32
	}
}
