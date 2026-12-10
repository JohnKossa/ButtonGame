use crate::battle_objects::battle_player::BattlePlayerContext;
use crate::battle_objects::coordinates::{GameCoord, GridCoord};
use crate::battle_objects::ward::Ward;
use crate::tuning;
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

	/// Shared couch co-op camera: stays centred on the button and only zooms, out as far as
	/// needed to fit everything the team can see: every living player with their full sight,
	/// and every ward with the block it reveals. Keeping the centre fixed stops the whole world
	/// sliding around as players move.
	/// Dead players are ignored, so they don't stretch the view while waiting to respawn.
	pub fn follow_players(&mut self, players: &[BattlePlayerContext], wards: &[Ward], centre: GameCoord){
		self.pos = centre;
		let tile = GridCoord::grid_size();
		let player_points = players.iter()
			.filter(|player| player.is_alive())
			.flat_map(|player| std::iter::once(player.game_coord).chain(player.sight_extent()));
		let ward_reach = tuning::WARD_SIGHT_RADIUS * tile;
		let ward_points = wards.iter().flat_map(|ward| {
			let c = ward.pos.center();
			[
				GameCoord{x: c.x - ward_reach, y: c.y - ward_reach},
				GameCoord{x: c.x + ward_reach, y: c.y + ward_reach},
			]
		});
		let points: Vec<GameCoord> = player_points.chain(ward_points).collect();
		if points.is_empty(){
			return;
		}
		let margin = tile;
		//furthest anything needs to be shown from the centre, horizontally and vertically
		let (mut reach_x, mut reach_y) = (margin, margin);
		for point in points{
			reach_x = reach_x.max((point.x - centre.x).abs() + margin);
			reach_y = reach_y.max((point.y - centre.y).abs() + margin);
		}
		//the centre is fixed, so each reach has to fit in half the window
		let fit_scale = (self.viewport.0 as f32 / 2.0 / reach_x as f32)
			.min(self.viewport.1 as f32 / 2.0 / reach_y as f32);
		let target_scale = fit_scale.min(self.max_scale());

		self.scale += (target_scale - self.scale) * 0.1;
	}
}

#[cfg(test)]
mod tests{
	use super::*;
	use crate::input::DeviceId;

	fn settle(camera: &mut CameraState, players: &[BattlePlayerContext]){
		for _ in 0..300{
			camera.follow_players(players, &[], GameCoord{x: 0, y: 0});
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
		//the far player (plus sight cone) must fit in the half of the window right of the button
		let span_pixels = 2000.0 * camera.scale;
		assert!(span_pixels < 960.0, "span was {} pixels wide", span_pixels);
		assert_eq!(camera.pos, GameCoord{x: 0, y: 0}, "camera stays on the button");
	}
}
