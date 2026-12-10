use crate::battle_objects::battle_player::BattlePlayerContext;
use crate::battle_objects::coordinates::{GameCoord, GridCoord};
use crate::utils::render_utils::ui_scale;
use crate::INITIAL_WINDOW_SIZE;

#[derive(Clone)]
pub struct CameraState{
	pub pos: GameCoord,
	/// Pixels per world unit. Already includes the window-size scale.
	pub scale: f32,
	/// Current window size in pixels, updated every frame
	pub viewport: (u32, u32),
}

impl CameraState{
	/// The closest the camera zooms in, at the reference window height. It only zooms out
	/// from here to fit players, and scales with the window so bigger windows show the same view.
	const fn base_max_scale() -> f32{
		1.1
	}

	pub fn new() -> CameraState{
		CameraState{pos: GameCoord{x:0, y:0}, scale: CameraState::base_max_scale(), viewport: INITIAL_WINDOW_SIZE}
	}

	fn max_scale(&self) -> f32{
		CameraState::base_max_scale() * ui_scale(self.viewport)
	}

	/// Called when the window size is known (every frame, and after resizes)
	pub fn set_viewport(&mut self, viewport: (u32, u32)){
		if viewport.0 == 0 || viewport.1 == 0 || viewport == self.viewport{
			return;
		}
		//keep the same view: rescale the current zoom by how much the window changed
		self.scale *= ui_scale(viewport) / ui_scale(self.viewport);
		self.viewport = viewport;
	}

	pub fn smooth_scroll(&mut self, target: &GameCoord){
		let dx = target.x - self.pos.x;
		let dy = target.y - self.pos.y;
		self.pos.x = self.pos.x + (0.1 * dx as f32) as i32;
		self.pos.y = self.pos.y + (0.1 * dy as f32) as i32;
	}

	/// Shared couch co-op camera: centre on everyone and zoom out only as far as
	/// needed to fit every player and their full sight cone.
	/// Dead players are ignored, so they don't stretch the view while waiting to respawn.
	pub fn follow_players(&mut self, players: &[BattlePlayerContext]){
		if !players.iter().any(|player| player.is_alive()){
			return;
		}
		let margin = GridCoord::grid_size();
		let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
		for player in players.iter().filter(|player| player.is_alive()){
			let points = std::iter::once(player.game_coord).chain(player.vision_cone_extent());
			for point in points{
				min_x = min_x.min(point.x - margin);
				min_y = min_y.min(point.y - margin);
				max_x = max_x.max(point.x + margin);
				max_y = max_y.max(point.y + margin);
			}
		}
		let target = GameCoord{x: (min_x + max_x) / 2, y: (min_y + max_y) / 2};
		let fit_scale = (self.viewport.0 as f32 / (max_x - min_x) as f32)
			.min(self.viewport.1 as f32 / (max_y - min_y) as f32);
		let target_scale = fit_scale.min(self.max_scale());

		self.smooth_scroll(&target);
		self.scale += (target_scale - self.scale) * 0.1;
	}
}

#[cfg(test)]
mod tests{
	use super::*;
	use crate::input::DeviceId;

	fn settle(camera: &mut CameraState, players: &[BattlePlayerContext]){
		for _ in 0..300{
			camera.follow_players(players);
		}
	}

	#[test]
	fn a_taller_window_shows_the_same_view_larger(){
		let players = vec![BattlePlayerContext::new(DeviceId::Keyboard, 0)];
		let mut small = CameraState::new();
		small.set_viewport((1080, 720));
		settle(&mut small, &players);
		let mut big = CameraState::new();
		big.set_viewport((1620, 1080));
		settle(&mut big, &players);
		let ratio = big.scale / small.scale;
		assert!((ratio - 1.5).abs() < 0.01, "zoom ratio was {}", ratio);
	}

	#[test]
	fn resizing_keeps_the_view_immediately(){
		let mut camera = CameraState::new();
		camera.set_viewport((1080, 720));
		let before = camera.scale;
		camera.set_viewport((2160, 1440));
		assert!((camera.scale - before * 2.0).abs() < 0.001);
	}

	#[test]
	fn spread_out_players_still_fit_in_a_big_window(){
		let mut far = BattlePlayerContext::new(DeviceId::Gamepad(1), 1);
		far.game_coord = GameCoord{x: 2000, y: 0};
		let players = vec![BattlePlayerContext::new(DeviceId::Keyboard, 0), far];
		let mut camera = CameraState::new();
		camera.set_viewport((1920, 1080));
		settle(&mut camera, &players);
		//the whole span (plus sight cones) must fit in the window width
		let span_pixels = 2000.0 * camera.scale;
		assert!(span_pixels < 1920.0, "span was {} pixels wide", span_pixels);
	}
}
