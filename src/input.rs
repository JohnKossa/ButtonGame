use std::collections::HashMap;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::controller::{Axis, Button, GameController};
use sdl2::GameControllerSubsystem;

/// One physical input device. Each device drives at most one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceId{
	Keyboard,
	/// SDL joystick instance id. SDL assigns a new id if the controller is unplugged and plugged back in.
	Gamepad(u32),
}

pub struct ControllerSettings{
	pub dead_zone: i16,
	pub left_trigger_activation_threshold: i16,
	pub right_trigger_activation_threshold: i16,
}

impl ControllerSettings{
	pub fn new() -> ControllerSettings{
		ControllerSettings{
			dead_zone: 2000,
			left_trigger_activation_threshold: 10000,
			right_trigger_activation_threshold: 10000,
		}
	}
}

#[derive(Debug)]
pub struct InputState{
	pub left_x_pos: i16,
	pub left_y_pos: i16,
	pub right_x_pos: i16,
	pub right_y_pos: i16,
	pub trig_left_pos: i16,
	pub trig_right_pos: i16,
	pub left_shoulder: bool,
	pub right_shoulder: bool,
	pub dpad_up: bool,
	pub dpad_down: bool,
	pub dpad_left: bool,
	pub dpad_right: bool,
	pub btn_left: bool,
	pub btn_right: bool,
	pub btn_up: bool,
	pub btn_down: bool,
	pub btn_start: bool,
	pub btn_back: bool,
	pub left_stick: bool,
	pub right_stick: bool,
}
impl InputState{
	pub const fn new() -> InputState{
		InputState{
			left_x_pos: 0,
			left_y_pos: 0,
			right_x_pos: 0,
			right_y_pos: 0,
			trig_left_pos: 0,
			trig_right_pos: 0,
			left_shoulder: false,
			right_shoulder: false,
			dpad_up: false,
			dpad_down: false,
			dpad_left: false,
			dpad_right: false,
			btn_left: false,
			btn_right: false,
			btn_up: false,
			btn_down: false,
			btn_start: false,
			btn_back: false,
			left_stick: false,
			right_stick: false,
		}
	}
}

/// Input for a device that isn't connected: nothing pressed. Its player stands idle.
static NO_INPUT: InputState = InputState::new();

/// Tracks input separately for the keyboard and for each connected gamepad.
pub struct InputManager{
	devices: HashMap<DeviceId, InputState>,
	/// Open controller handles. SDL stops sending a controller's events once its handle is dropped.
	controllers: HashMap<u32, GameController>,
	pub shutdown: bool,
	/// Global debug/display keys, set when pressed and cleared when read with take_*
	toggle_fog_pressed: bool,
	toggle_fullscreen_pressed: bool,
	toggle_god_mode_pressed: bool,
	toggle_button_freeze_pressed: bool,
}

impl InputManager{
	pub fn new() -> InputManager{
		let mut devices = HashMap::new();
		devices.insert(DeviceId::Keyboard, InputState::new());
		InputManager{ devices, controllers: HashMap::new(), shutdown: false, toggle_fog_pressed: false, toggle_fullscreen_pressed: false, toggle_god_mode_pressed: false, toggle_button_freeze_pressed: false }
	}

	/// Current input for a device. A disconnected device reads as no input.
	pub fn get(&self, device: DeviceId) -> &InputState{
		self.devices.get(&device).unwrap_or(&NO_INPUT)
	}

	pub fn is_connected(&self, device: DeviceId) -> bool{
		self.devices.contains_key(&device)
	}

	/// Every connected device and its current input
	pub fn connected_devices(&self) -> impl Iterator<Item = (DeviceId, &InputState)>{
		self.devices.iter().map(|(id, state)| (*id, state))
	}

	/// True once per press of the fog of war debug key ('0')
	pub fn take_fog_toggle(&mut self) -> bool{
		std::mem::take(&mut self.toggle_fog_pressed)
	}

	/// True once per press of the god mode debug key ('9')
	pub fn take_god_mode_toggle(&mut self) -> bool{
		std::mem::take(&mut self.toggle_god_mode_pressed)
	}

	/// True once per press of the button freeze debug key ('8')
	pub fn take_button_freeze_toggle(&mut self) -> bool{
		std::mem::take(&mut self.toggle_button_freeze_pressed)
	}

	/// True once per press of the fullscreen key (F11)
	pub fn take_fullscreen_toggle(&mut self) -> bool{
		std::mem::take(&mut self.toggle_fullscreen_pressed)
	}

	/// The first connected device currently holding Start, if any.
	pub fn device_pressing_start(&self) -> Option<DeviceId>{
		self.devices.iter().find(|(_, state)| state.btn_start).map(|(id, _)| *id)
	}

	pub fn read_event(&mut self, controller_subsystem: &GameControllerSubsystem, controller_settings: &ControllerSettings, event: &Event){
		match event {
			Event::KeyDown {keycode: Some(Keycode::Escape), .. } | Event::Quit { .. } => { self.shutdown = true; },
			//global keys, not tied to a player. Key repeat is ignored so holding them toggles once.
			Event::KeyDown {keycode: Some(Keycode::Num0 | Keycode::Kp0), repeat: false, .. } => { self.toggle_fog_pressed = true; },
			Event::KeyDown {keycode: Some(Keycode::F11), repeat: false, .. } => { self.toggle_fullscreen_pressed = true; },
			Event::KeyDown {keycode: Some(Keycode::Num9 | Keycode::Kp9), repeat: false, .. } => { self.toggle_god_mode_pressed = true; },
			Event::KeyDown {keycode: Some(Keycode::Num8 | Keycode::Kp8), repeat: false, .. } => { self.toggle_button_freeze_pressed = true; },
			Event::KeyDown {keycode: Some(Keycode::Num0 | Keycode::Kp0 | Keycode::Num9 | Keycode::Kp9 | Keycode::Num8 | Keycode::Kp8 | Keycode::F11), .. } => (),
			Event::KeyDown {keycode: Some(code), .. } => set_key(self.device_mut(DeviceId::Keyboard), *code, true),
			Event::KeyUp {keycode: Some(code), .. } => set_key(self.device_mut(DeviceId::Keyboard), *code, false),
			Event::ControllerAxisMotion { which, axis, value, .. } => {
				set_axis(self.device_mut(DeviceId::Gamepad(*which)), controller_settings, *axis, *value);
			},
			Event::ControllerButtonDown { which, button, .. } => set_button(self.device_mut(DeviceId::Gamepad(*which)), *button, true),
			Event::ControllerButtonUp { which, button, .. } => set_button(self.device_mut(DeviceId::Gamepad(*which)), *button, false),
			// SDL also sends this at startup for controllers that are already plugged in.
			// `which` is the joystick index here, not the instance id.
			Event::ControllerDeviceAdded { which, .. } => {
				match controller_subsystem.open(*which) {
					Ok(controller) => {
						let id = controller.instance_id();
						println!("Controller added: {} (id {})", controller.name(), id);
						self.devices.insert(DeviceId::Gamepad(id), InputState::new());
						self.controllers.insert(id, controller);
					},
					Err(e) => println!("Couldn't open controller {}: {}", which, e),
				}
			},
			Event::ControllerDeviceRemoved { which, .. } => {
				println!("Controller removed (id {})", which);
				self.controllers.remove(which);
				self.devices.remove(&DeviceId::Gamepad(*which));
			},
			_ => {}
		}
	}

	/// Tests: set a device's input directly, connecting it if needed
	#[cfg(test)]
	pub fn input_for_test(&mut self, device: DeviceId) -> &mut InputState{
		self.device_mut(device)
	}

	/// Tests: simulate a controller being unplugged
	#[cfg(test)]
	pub fn disconnect_for_test(&mut self, device: DeviceId){
		self.devices.remove(&device);
	}

	fn device_mut(&mut self, device: DeviceId) -> &mut InputState{
		self.devices.entry(device).or_insert_with(InputState::new)
	}
}

pub fn get_player_intent_vector(input: &InputState) -> Option<f32>{
	let pi = std::f32::consts::PI;
	if input.left_y_pos != 0 || input.left_x_pos != 0 {
		let theta = (-1.0 * input.left_y_pos as f32).atan2(input.left_x_pos as f32);
		return Some(theta);
	}
	match (&input.dpad_left, &input.dpad_right, &input.dpad_up, &input.dpad_down){
		(false, false, false, false) =>  None,
		(false, true, false, false)  =>  Some(0.0),
		(false, true, true, false)   =>  Some(0.25*pi),
		(false, false, true, false)  =>  Some(0.5*pi),
		(true, false, true, false)   =>  Some(0.75*pi),
		(true, false, false, false)  =>  Some(pi),
		(true, false, false, true)   =>  Some(1.25*pi),
		(false, false, false, true)  =>  Some(1.5*pi),
		(false, true, false, true)   =>  Some(1.75*pi),
		_                            =>  None
	}
}

fn set_key(input: &mut InputState, code: Keycode, down: bool){
	match code{
		Keycode::W => input.dpad_up = down,
		Keycode::A => input.dpad_left = down,
		Keycode::D => input.dpad_right = down,
		Keycode::S => input.dpad_down = down,
		Keycode::I => input.btn_up = down,
		Keycode::J => input.btn_left = down,
		Keycode::K => input.btn_down = down,
		Keycode::L => input.btn_right = down,
		Keycode::E => input.left_shoulder = down,
		Keycode::U => input.right_shoulder = down,
		Keycode::Return => input.btn_start = down,
		_ => ()
	}
}

fn set_axis(input: &mut InputState, controller_settings: &ControllerSettings, axis: Axis, val: i16){
	let dead_zone = controller_settings.dead_zone;
	let val = if val < dead_zone && val > -dead_zone { 0 } else { val };
	match axis {
		Axis::LeftX => input.left_x_pos = val,
		Axis::LeftY => input.left_y_pos = val,
		Axis::RightX => input.right_x_pos = val,
		Axis::RightY => input.right_y_pos = val,
		Axis::TriggerLeft => input.trig_left_pos = val,
		Axis::TriggerRight => input.trig_right_pos = val,
	}
}

fn set_button(input: &mut InputState, button: Button, down: bool){
	match button {
		Button::A => input.btn_down = down,
		Button::X => input.btn_left = down,
		Button::Y => input.btn_up = down,
		Button::B => input.btn_right = down,
		Button::LeftShoulder => input.left_shoulder = down,
		Button::RightShoulder => input.right_shoulder = down,
		Button::DPadDown => input.dpad_down = down,
		Button::DPadLeft => input.dpad_left = down,
		Button::DPadRight => input.dpad_right = down,
		Button::DPadUp => input.dpad_up = down,
		Button::Start => input.btn_start = down,
		Button::Back => input.btn_back = down,
		Button::LeftStick => input.left_stick = down,
		Button::RightStick => input.right_stick = down,
		_ => ()
	}
}
