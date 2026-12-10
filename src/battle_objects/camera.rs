use crate::battle_objects::battle_player::BattlePlayerContext;
use crate::battle_objects::coordinates::{GameCoord, GridCoord};
use crate::WINDOW_SIZE;

#[derive(Clone)]
pub struct CameraState{
	pub pos: GameCoord,
	pub scale: f32,
}

impl CameraState{
	/// The closest the camera zooms in. It only zooms out from here to fit players.
	const fn max_scale() -> f32{
		1.1
	}

	pub fn new() -> CameraState{
		CameraState{pos: GameCoord{x:0, y:0}, scale: CameraState::max_scale()}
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
		let fit_scale = (WINDOW_SIZE.0 as f32 / (max_x - min_x) as f32)
			.min(WINDOW_SIZE.1 as f32 / (max_y - min_y) as f32);
		let target_scale = fit_scale.min(CameraState::max_scale());

		self.smooth_scroll(&target);
		self.scale += (target_scale - self.scale) * 0.1;
	}
}
