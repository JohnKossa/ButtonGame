use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::collections::HashMap;
use std::io::BufReader;
use std::sync::Arc;
use std::fs::File;
use std::path::Path;

pub struct SoundManager {
	playing_sounds: HashMap<String, Sink>,
	stream_handles: HashMap<String, (OutputStream, OutputStreamHandle)>,
	file_registry: HashMap<String, String>,
	pub effects: EffectPlayer,
}

impl SoundManager {
	pub fn new() -> SoundManager {
		SoundManager {
			playing_sounds: HashMap::new(),
			stream_handles: HashMap::new(),
			file_registry: HashMap::new(),
			effects: EffectPlayer::new(),
		}
	}

	pub fn play(&mut self, name: &str, source: Decoder<BufReader<File>>) -> &mut Sink {
		// First, check if the key exists
		if !self.playing_sounds.contains_key(name) {
			let (stream, stream_handle) = OutputStream::try_default().unwrap();
			let new_sink = match Sink::try_new(&stream_handle){
			//let new_sink = match Sink::try_new(&self.stream_handle){
				Ok(handle)=>handle,
				Err(why) => {
					panic!("{}",why);
				}
			};
			self.playing_sounds.insert(name.to_string(), new_sink);
			self.stream_handles.insert(name.to_string(), (stream, stream_handle));
		}

		let sink_obj = self.playing_sounds.get_mut(name).unwrap();
		if !sink_obj.empty() {
			sink_obj.clear();
		}
		sink_obj.append(source);
		sink_obj.play();
		sink_obj
	}

	pub fn play_registered(&mut self, name: &str, register_name: &str) -> &mut Sink {
		// First, check if the key exists
		if !self.playing_sounds.contains_key(name) {
			let (stream, stream_handle) = OutputStream::try_default().unwrap();
			let new_sink = match Sink::try_new(&stream_handle){
				Ok(handle)=>handle,
				Err(why) => {
					panic!("{}",why);
				}
			};
			self.playing_sounds.insert(name.to_string(), new_sink);
			self.stream_handles.insert(name.to_string(), (stream, stream_handle));
		}

		let sink_obj = self.playing_sounds.get_mut(name).unwrap();
		if !sink_obj.empty() {
			sink_obj.clear();
		}
		sink_obj.append(
			Decoder::new(
				BufReader::new(
					File::open(Path::new(self.file_registry.get(register_name).unwrap())).unwrap()
				)
			).unwrap()
		);
		sink_obj.play();
		sink_obj
	}

	pub fn play_registered_looping(&mut self, name: &str, register_name: &str) -> &mut Sink {
		// First, check if the key exists
		if !self.playing_sounds.contains_key(name) {
			let (stream, stream_handle) = OutputStream::try_default().unwrap();
			let new_sink = match Sink::try_new(&stream_handle){
				//let new_sink = match Sink::try_new(&self.stream_handle){
				Ok(handle)=>handle,
				Err(why) => {
					panic!("{}",why);
				}
			};
			self.playing_sounds.insert(name.to_string(), new_sink);
			self.stream_handles.insert(name.to_string(), (stream, stream_handle));
		}

		let sink_obj = self.playing_sounds.get_mut(name).unwrap();
		if !sink_obj.empty() {
			sink_obj.clear();
		}
		sink_obj.append(
			Decoder::new(
				BufReader::new(
					File::open(Path::new(self.file_registry.get(register_name).unwrap())).unwrap()
				)
			).unwrap().repeat_infinite()
		);
		sink_obj.play();
		sink_obj
	}

	pub fn is_registered(&self, register_name: &str) -> bool{
		self.file_registry.contains_key(register_name)
	}

	pub fn register_file(&mut self, name: &str, filepath: String){
		self.file_registry.insert(String::from(name), filepath);
	}

	pub fn get(&self, name: &str) -> Option<&Sink> {
		self.playing_sounds.get(name)
	}
	pub fn get_mut(&mut self, name: &str) -> Option<&mut Sink> {
		//used if the player needs direct, mutable access to the sink object
		self.playing_sounds.get_mut(name)
	}
	pub fn cleanup(&mut self) {
		//remove all sinks and handles for empty sinks
		//call this periodically to mitigate memory leaks
		//if we had an automatic cleanup callback when sounds end, we wouldn't need this
		let sounds_to_remove: Vec<String> = self.playing_sounds
			.iter()
			.filter(|(_, sink)| sink.empty())
			.map(|(name, _)| name.clone())
			.collect();
		for name in sounds_to_remove {
			self.playing_sounds.remove(&name);
			self.stream_handles.remove(&name);
		}
	}

}

/// Short sound effects (made by tools/make_sounds.rs). Each can have several variants;
/// they take turns so repeats don't sound identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx{
	Bow,
	Build,
	Upgrade,
	Repair,
	Window,
	Door,
	Heal,
	Ward,
	ZombieAttack,
	ButtonAlarm,
	ButtonPress,
	/// Learning an ability from an ability tile
	Learn,
}

impl Sfx{
	pub const ALL: [Sfx; 12] = [Sfx::Bow, Sfx::Build, Sfx::Upgrade, Sfx::Repair, Sfx::Window, Sfx::Door, Sfx::Heal, Sfx::Ward, Sfx::ZombieAttack,
		Sfx::ButtonAlarm, Sfx::ButtonPress, Sfx::Learn];

	pub fn files(self) -> &'static [&'static str]{
		match self{
			Sfx::Bow => &["assets/sounds/sfx/bow.wav"],
			Sfx::Build => &["assets/sounds/sfx/build.wav"],
			Sfx::Upgrade => &["assets/sounds/sfx/upgrade.wav"],
			Sfx::Repair => &["assets/sounds/sfx/repair.wav"],
			Sfx::Window => &["assets/sounds/sfx/window.wav"],
			Sfx::Door => &["assets/sounds/sfx/door.wav"],
			Sfx::Heal => &["assets/sounds/sfx/heal.wav"],
			Sfx::Ward => &["assets/sounds/sfx/ward.wav"],
			Sfx::ZombieAttack => &[
				"assets/sounds/sfx/zombie_attack_1.wav",
				"assets/sounds/sfx/zombie_attack_2.wav",
				"assets/sounds/sfx/zombie_attack_3.wav",
			],
			Sfx::ButtonAlarm => &["assets/sounds/sfx/button_alarm.wav"],
			Sfx::ButtonPress => &["assets/sounds/sfx/button_press.wav"],
			Sfx::Learn => &["assets/sounds/sfx/learn.wav"],
		}
	}

	/// Playback volume, to balance the effects against each other and the music
	pub fn volume(self) -> f32{
		match self{
			Sfx::Door => 0.9,
			Sfx::ZombieAttack => 0.4,
			//a sustained tone, so already the loudest effect even at a lower volume
			Sfx::ButtonAlarm => 0.35,
			_ => 0.5,
		}
	}
}

/// Plays sound effects through one shared output. Effects fire and forget: each gets its own
/// sink, which is dropped once it finishes. Files are read once and kept in memory.
pub struct EffectPlayer{
	output: Option<(OutputStream, OutputStreamHandle)>,
	/// Couldn't open an audio device: stay silent rather than retrying every time
	unavailable: bool,
	loaded: HashMap<Sfx, Vec<Arc<[u8]>>>,
	next_variant: HashMap<Sfx, usize>,
	/// Every effect played, in order (tests check this instead of listening)
	#[cfg(test)]
	pub played: Vec<Sfx>,
}

impl EffectPlayer{
	pub fn new() -> EffectPlayer{
		EffectPlayer{
			output: None,
			unavailable: false,
			loaded: HashMap::new(),
			next_variant: HashMap::new(),
			#[cfg(test)]
			played: Vec::new(),
		}
	}

	#[cfg(test)]
	pub fn play(&mut self, sfx: Sfx){
		//tests never open an audio device
		self.played.push(sfx);
	}

	#[cfg(not(test))]
	pub fn play(&mut self, sfx: Sfx){
		if self.unavailable{
			return;
		}
		if self.output.is_none(){
			match OutputStream::try_default(){
				Ok(output) => self.output = Some(output),
				Err(why) => {
					eprintln!("No audio output, sound effects are off: {}", why);
					self.unavailable = true;
					return;
				},
			}
		}
		let variants = self.loaded.entry(sfx).or_insert_with(|| sfx.files().iter()
			.filter_map(|path| std::fs::read(path).map_err(|e| eprintln!("Couldn't load {}: {}", path, e)).ok())
			.map(Arc::from)
			.collect());
		if variants.is_empty(){
			return;
		}
		let turn = self.next_variant.entry(sfx).or_insert(0);
		let bytes = variants[*turn % variants.len()].clone();
		*turn += 1;
		let Some((_, handle)) = &self.output else { return };
		let (Ok(sink), Ok(source)) = (Sink::try_new(handle), Decoder::new(std::io::Cursor::new(bytes))) else { return };
		sink.set_volume(sfx.volume());
		sink.append(source);
		sink.detach();
	}
}

#[cfg(test)]
mod tests{
	use super::*;

	#[test]
	fn every_effect_file_decodes_and_is_short(){
		for sfx in Sfx::ALL{
			assert!(!sfx.files().is_empty(), "{:?} has no files", sfx);
			for path in sfx.files(){
				let file = File::open(path).unwrap_or_else(|e| panic!("can't open {}: {}", path, e));
				let decoder = Decoder::new(BufReader::new(file)).unwrap_or_else(|e| panic!("can't decode {}: {}", path, e));
				let rate = decoder.sample_rate() as f32;
				let seconds = decoder.count() as f32 / rate;
				assert!(seconds > 0.2 && seconds < 1.5, "{} lasts {} s", path, seconds);
			}
		}
	}

	#[test]
	fn zombie_attacks_have_variants(){
		assert!(Sfx::ZombieAttack.files().len() >= 3);
	}
}
