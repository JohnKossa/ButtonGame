use sdl2::render::{WindowCanvas, Texture};
use crate::game_context::GameContext::{Battle, StartScreen};
use crate::screens::start::render_start_screen;
use crate::screens::battle::{BattleContext, render_battle};
use crate::screens::start::StartScreenContext;
use crate::input::{InputManager, DeviceId};
use crate::sound_manager::SoundManager;
use crate::battle_objects::ability_icons::AbilityIcons;
use crate::battle_objects::sprites::Sprites;

pub struct GameObject{
	pub phase: GameContext,
	pub player: Option<Player>,
	/// Keyboard debug switches
	pub debug: DebugSettings,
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

	/// Tell the current screen the window's size in pixels
	pub fn set_viewport(&mut self, viewport: (u32, u32)){
		if let Battle(battle) = &mut self.phase{
			battle.camera_state.set_viewport(viewport);
		}
	}

	pub fn render(&self, canvas: &mut WindowCanvas, background_texture: &Texture, icons: &AbilityIcons, sprites: &Sprites){
		match &self.phase{
			Battle(battle) => render_battle(canvas, background_texture, &battle, self.debug, icons, sprites),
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
/// Debug switches toggled from the keyboard. They last until the game is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DebugSettings{
	/// When false, every zombie is drawn even if no player can see it ('0')
	pub fog_of_war: bool,
	/// When true, zombies can't hurt players ('9'). Walls still take damage and the button can still run out.
	/// When true, the button's timers are stopped: it never activates and an active countdown is paused ('8')
	pub button_frozen: bool,
	pub god_mode: bool,
}

impl Default for DebugSettings{
	fn default() -> DebugSettings{
		DebugSettings{ fog_of_war: true, god_mode: false, button_frozen: false }
	}
}
