use sdl2::image::LoadTexture;
use sdl2::rect::Rect;
use sdl2::render::{Texture, WindowCanvas};
use crate::battle_objects::coordinates::GridCoord;
use crate::screens::battle::{BattleContext, BattleRenderable};
use crate::tuning;
use crate::utils::rng::Rng;

#[derive(Clone, Debug, PartialEq)]
pub enum ButtonState{
	/// Setup phase. The first press starts the round.
	NeverPressed,
	/// Safe. Activates when ticks_left runs out. Players aren't shown this timer.
	Inactive{ticks_left: u32},
	/// Counting down to defeat. Pressing returns it to Inactive.
	Active{ticks_left: u32},
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonEvent{
	None,
	/// The button just went active: someone needs to press it
	Activated,
	/// The active countdown ran out: the team loses
	Lost,
}

#[derive(Clone)]
pub struct Button{
	pub pos: GridCoord,
	pub state: ButtonState
}

impl Button {
	pub fn new() -> Button {
		Button {pos: GridCoord{x:0, y:0}, state: ButtonState::NeverPressed}
	}

	/// Advance one tick of an in-progress round. Does nothing during setup.
	pub fn update(&mut self, difficulty: f32) -> ButtonEvent{
		match self.state{
			ButtonState::NeverPressed => ButtonEvent::None,
			ButtonState::Inactive{ticks_left: 0} => {
				self.state = ButtonState::Active{ticks_left: tuning::countdown_ticks(difficulty)};
				ButtonEvent::Activated
			},
			ButtonState::Inactive{ticks_left} => {
				self.state = ButtonState::Inactive{ticks_left: ticks_left - 1};
				ButtonEvent::None
			},
			ButtonState::Active{ticks_left: 0} => ButtonEvent::Lost,
			ButtonState::Active{ticks_left} => {
				self.state = ButtonState::Active{ticks_left: ticks_left - 1};
				ButtonEvent::None
			},
		}
	}

	/// A player finished pressing. Starts the round from setup, or silences an active button.
	/// Pressing an inactive button does nothing. Returns whether the press did anything.
	pub fn press(&mut self, difficulty: f32, rng: &mut Rng) -> bool{
		match self.state{
			ButtonState::NeverPressed | ButtonState::Active{..} => {
				let (min, max) = tuning::inactive_range_ticks(difficulty);
				self.state = ButtonState::Inactive{ticks_left: rng.range(min, max)};
				true
			},
			ButtonState::Inactive{..} => false,
		}
	}

	/// Back to setup after a loss
	pub fn reset(&mut self){
		self.state = ButtonState::NeverPressed;
	}
}

impl BattleRenderable for Button{
	fn render(&self, canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext) {
		let texture_creator = canvas.texture_creator();
		//the bell lights up while it needs pressing
		let button_texture = match self.state {
			ButtonState::Active{..} => texture_creator.load_texture("assets/images/hotel_bell_yellow.png").unwrap(),
			ButtonState::NeverPressed | ButtonState::Inactive{..} => texture_creator.load_texture("assets/images/hotel_bell_gray.png").unwrap(),
		};
		let camera = &ctx.camera_state;
		let display_rect_center = self.pos.center().to_display_coord(camera.pos, camera.scale, canvas.output_size().unwrap());
		let button_rect = Rect::from_center(
			display_rect_center,
			(camera.scale * 16.0) as u32,
			(camera.scale * 16.0) as u32);
		canvas.copy(&button_texture, None, Some(button_rect)).unwrap();
	}
}

#[cfg(test)]
mod tests{
	use super::*;

	#[test]
	fn first_press_starts_the_round_inactive(){
		let mut button = Button::new();
		assert_eq!(button.update(0.0), ButtonEvent::None);
		assert_eq!(button.state, ButtonState::NeverPressed, "setup never times out");
		button.press(0.0, &mut Rng::new(1));
		let (min, max) = tuning::inactive_range_ticks(0.0);
		let ButtonState::Inactive{ticks_left} = button.state else { panic!("expected Inactive, got {:?}", button.state) };
		assert!(ticks_left >= min && ticks_left <= max);
	}

	#[test]
	fn inactive_activates_then_loses_if_never_pressed(){
		let mut button = Button{pos: GridCoord{x: 0, y: 0}, state: ButtonState::Inactive{ticks_left: 2}};
		button.update(0.0);
		button.update(0.0);
		assert_eq!(button.update(0.0), ButtonEvent::Activated, "activating is announced");
		assert_eq!(button.update(0.0), ButtonEvent::None, "but only once");
		assert_eq!(button.state, ButtonState::Active{ticks_left: tuning::countdown_ticks(0.0) - 1});
		button.state = ButtonState::Active{ticks_left: tuning::countdown_ticks(0.0)};
		assert_eq!(button.state, ButtonState::Active{ticks_left: tuning::countdown_ticks(0.0)});
		let mut lost_after = None;
		for tick in 0..tuning::countdown_ticks(0.0) + 5{
			if button.update(0.0) == ButtonEvent::Lost{
				lost_after = Some(tick);
				break;
			}
		}
		assert_eq!(lost_after, Some(tuning::countdown_ticks(0.0)));
	}

	#[test]
	fn pressing_active_button_makes_it_safe_and_pressing_inactive_does_nothing(){
		let mut rng = Rng::new(42);
		let mut button = Button{pos: GridCoord{x: 0, y: 0}, state: ButtonState::Active{ticks_left: 5}};
		assert!(button.press(0.0, &mut rng));
		assert!(matches!(button.state, ButtonState::Inactive{..}));
		button.state = ButtonState::Inactive{ticks_left: 3};
		assert!(!button.press(0.0, &mut rng));
		assert_eq!(button.state, ButtonState::Inactive{ticks_left: 3});
	}

	#[test]
	fn difficulty_shrinks_countdown_to_the_floor(){
		assert!(tuning::countdown_ticks(1.0) < tuning::countdown_ticks(0.0));
		assert_eq!(tuning::countdown_ticks(1.0), tuning::seconds(tuning::COUNTDOWN_MIN_SECONDS));
		assert_eq!(tuning::difficulty(u32::MAX), 1.0);
	}
}
