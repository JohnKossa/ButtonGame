use sdl2::render::{WindowCanvas, Texture};
use crate::game_context::GameContext::{Battle, StartScreen};
use crate::screens::start::render_start_screen;
use crate::screens::battle::{BattleContext, render_battle};
use crate::screens::start::StartScreenContext;
use crate::input::{InputManager, DeviceId};
use crate::sound_manager::SoundManager;

pub struct GameObject{
	pub phase: GameContext,
	pub player: Option<Player>,
}

impl GameObject{
	pub fn handle_tick(&mut self, input_manager: &InputManager, my_sound_manager: &mut SoundManager){
		match &self.phase{
			Battle(_battle_context) =>{
				BattleContext::handle_tick(self, input_manager, my_sound_manager);
			},
			StartScreen(_start_context) =>{
				StartScreenContext::handle_tick(self, input_manager, my_sound_manager);
			}
		}
	}

	pub fn render(&self, canvas: &mut WindowCanvas, background_texture: &Texture){
		match &self.phase{
			Battle(battle) => render_battle(canvas, background_texture, &battle),
			StartScreen(ctx) => render_start_screen(canvas, background_texture, &ctx),
		}
	}
}

pub enum GameContext{
	StartScreen(StartScreenContext),
	Battle(BattleContext),
}

#[derive(Clone, Copy)]
pub struct Player{
	/// The device that controls this player
	pub device: DeviceId,
}