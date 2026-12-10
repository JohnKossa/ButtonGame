use crate::TICK_RATE;

pub fn ticks_to_seconds(ticks: u64) -> f64{
	return ticks as f64 / TICK_RATE as f64;
}

/// Ticks as minutes and seconds, e.g. "3:07"
pub fn format_ticks(ticks: u32) -> String{
	let total_seconds = ticks / TICK_RATE;
	format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
}

#[cfg(test)]
mod tests{
	use super::*;

	#[test]
	fn formats_minutes_and_seconds(){
		assert_eq!(format_ticks(0), "0:00");
		assert_eq!(format_ticks(45 * TICK_RATE), "0:45");
		assert_eq!(format_ticks(67 * TICK_RATE + 5), "1:07");
		assert_eq!(format_ticks(600 * TICK_RATE), "10:00");
	}
}
