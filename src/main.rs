extern crate sdl2;
extern crate gl;
mod input;
mod screens;
mod sound_manager;
mod game_context;
mod battle_objects;
mod utils;
mod tuning;

use std::time::{Duration, Instant};
use sdl2::image::{LoadTexture};
use sdl2::video::FullscreenType;

use input::{InputManager, ControllerSettings};
use sound_manager::SoundManager;
use game_context::{DebugSettings, GameContext, GameObject};
use crate::screens::start::StartScreenContext;
use crate::battle_objects::ability_icons::AbilityIcons;
use crate::battle_objects::sprites::Sprites;

static TICK_RATE: u32 = 30;
/// Starting window size in pixels. The window can be resized or made fullscreen (F11).
pub const INITIAL_WINDOW_SIZE: (u32, u32) = (1080, 720);

fn main() {
	//Render at the display's real pixel resolution on high-DPI (scaled) Windows displays instead of
	//letting Windows stretch a low-resolution image. Window sizes stay in scaled units.
	sdl2::hint::set("SDL_WINDOWS_DPI_SCALING", "1");
	let sdl_context = sdl2::init().expect("Unable to create sdl context");
	let controller_subsystem = sdl_context
		.game_controller()
		.expect("Unable to create game controller subsystem");
	let video_subsystem = sdl_context.video().expect("Unable to initialize sdl video context");
	let mut my_sound_manager = SoundManager::new();
	let controller_settings = ControllerSettings::new();
	let window = video_subsystem.window("Button Game", INITIAL_WINDOW_SIZE.0, INITIAL_WINDOW_SIZE.1)
		.position_centered()
		.resizable()
		.build()
		.expect("Failed to create window");
	let mut canvas = window.into_canvas()
		.software()
		.build()
		.expect("Failed to create canvas from window");

	let texture_creator = canvas.texture_creator();

	let background_texture = texture_creator.load_texture("assets/images/button_game_splash_art.png")
		.expect("Unable to create background texture.");

	let ability_icons = AbilityIcons::load(&texture_creator);
	let sprites = Sprites::load(&texture_creator);

	let mut events = sdl_context.event_pump()
		.expect("Unable to initialize sdl event pump");
	let target_frame_duration = Duration::from_millis(1000 / TICK_RATE as u64);
	let mut input_manager = InputManager::new();

	let mut game_obj = GameObject{
		phase: GameContext::StartScreen(StartScreenContext::new()),
		player: None,
		debug: DebugSettings::default(),

	};

	'mainloop: loop {
		let frame_start = Instant::now();
		for event in events.poll_iter() {
			input_manager.read_event(&controller_subsystem, &controller_settings, &event);
		}
		if input_manager.shutdown{
			break 'mainloop;
		}

		if input_manager.take_fog_toggle(){
			game_obj.debug.fog_of_war = !game_obj.debug.fog_of_war;
		}
		if input_manager.take_god_mode_toggle(){
			game_obj.debug.god_mode = !game_obj.debug.god_mode;
		}
		if input_manager.take_button_freeze_toggle(){
			game_obj.debug.button_frozen = !game_obj.debug.button_frozen;
		}
		if input_manager.take_fullscreen_toggle(){
			let window = canvas.window_mut();
			let next = match window.fullscreen_state(){
				FullscreenType::Off => FullscreenType::Desktop,
				_ => FullscreenType::Off,
			};
			if let Err(e) = window.set_fullscreen(next){
				println!("Couldn't change fullscreen: {}", e);
			}
		}
		game_obj.set_viewport(canvas.output_size().unwrap_or(INITIAL_WINDOW_SIZE));

		game_obj.handle_tick(&input_manager, &mut my_sound_manager);
		game_obj.render(&mut canvas, &background_texture, &ability_icons, &sprites);

		// Sleep if we finished this frame early, so we lock to the desired framerate
		let frame_duration = frame_start.elapsed();
		if let Some(remaining_duration) = target_frame_duration.checked_sub(frame_duration) {
			std::thread::sleep(remaining_duration);
		} else {
			println!("Dropped framerate. Frame duration: {:?}, Target: {:?}", frame_duration, target_frame_duration);
		}
	}
}
