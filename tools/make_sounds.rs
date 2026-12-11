//! Generates the game's sound effects as WAV files in assets/sounds/sfx.
//! Everything is synthesised from scratch (no samples), so the results are ours to use freely.
//!
//! Run with: cargo run --example make_sounds
//!
//! Every sound is built from a few small pieces: oscillators, noise, envelopes and simple filters.
//! A fixed random seed keeps the output the same on every run.

use std::f32::consts::TAU;
use std::fs;
use std::io::Write;

const RATE: u32 = 22050;
const OUT_DIR: &str = "assets/sounds/sfx";

/// Deterministic noise (xorshift), so regenerating gives identical files
struct Noise(u64);
impl Noise{
	fn next(&mut self) -> f32{
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		(self.0 >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
	}
}

fn samples(seconds: f32) -> usize{
	(seconds * RATE as f32) as usize
}

fn time(i: usize) -> f32{
	i as f32 / RATE as f32
}

/// A buffer of silence to mix sounds into
fn silence(seconds: f32) -> Vec<f32>{
	vec![0.0; samples(seconds)]
}

/// Add `sound` into `into`, starting `at` seconds in, scaled by `gain`
fn mix(into: &mut Vec<f32>, sound: &[f32], at: f32, gain: f32){
	let start = samples(at);
	if into.len() < start + sound.len(){
		into.resize(start + sound.len(), 0.0);
	}
	for (i, s) in sound.iter().enumerate(){
		into[start + i] += s * gain;
	}
}

/// Exponential decay: drops to about 1/1000 (-60 dB) after `t60` seconds
fn decay(t: f32, t60: f32) -> f32{
	(-6.9 * t / t60).exp()
}

/// Fade in over `attack` seconds, so nothing starts with a click
fn attack(t: f32, attack: f32) -> f32{
	(t / attack).min(1.0)
}

/// One-pole low-pass filter: `amount` near 0 smooths heavily, 1 lets everything through
fn lowpass(sound: &[f32], amount: f32) -> Vec<f32>{
	let mut y = 0.0;
	sound.iter().map(|&x| { y += amount * (x - y); y }).collect()
}

/// Resonant band-pass (a biquad) centred on `freq`, `q` sets how narrow
fn bandpass(sound: &[f32], freq: f32, q: f32) -> Vec<f32>{
	let w = TAU * freq / RATE as f32;
	let alpha = w.sin() / (2.0 * q);
	let (b0, b2) = (alpha, -alpha);
	let (a0, a1, a2) = (1.0 + alpha, -2.0 * w.cos(), 1.0 - alpha);
	let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
	sound.iter().map(|&x| {
		let y = (b0 * x + b2 * x2 - a1 * y1 - a2 * y2) / a0;
		x2 = x1; x1 = x; y2 = y1; y1 = y;
		y
	}).collect()
}

/// A sum of sine partials at the given (frequency ratio, level, decay time) over `base`:
/// inharmonic ratios give metal, glass and wood their ring
fn partials(base: f32, parts: &[(f32, f32, f32)], seconds: f32) -> Vec<f32>{
	(0..samples(seconds)).map(|i| {
		let t = time(i);
		parts.iter().map(|&(ratio, level, t60)| (TAU * base * ratio * t).sin() * level * decay(t, t60)).sum::<f32>() * attack(t, 0.002)
	}).collect()
}

/// A short burst of noise, coloured by a low-pass filter
fn noise_burst(noise: &mut Noise, seconds: f32, t60: f32, colour: f32) -> Vec<f32>{
	let raw: Vec<f32> = (0..samples(seconds)).map(|i| noise.next() * decay(time(i), t60) * attack(time(i), 0.001)).collect();
	lowpass(&raw, colour)
}

/// A low thud: a sine whose pitch drops quickly, like something heavy landing
fn thud(from: f32, to: f32, seconds: f32) -> Vec<f32>{
	let mut phase = 0.0;
	(0..samples(seconds)).map(|i| {
		let t = time(i);
		let freq = to + (from - to) * (-t * 30.0).exp();
		phase += TAU * freq / RATE as f32;
		phase.sin() * decay(t, seconds) * attack(t, 0.002)
	}).collect()
}

/// A note with a soft attack and a ringing decay, with a quiet octave on top for sparkle
fn chime(freq: f32, seconds: f32) -> Vec<f32>{
	(0..samples(seconds)).map(|i| {
		let t = time(i);
		((TAU * freq * t).sin() + 0.3 * (TAU * freq * 2.0 * t).sin() + 0.1 * (TAU * freq * 3.0 * t).sin())
			* decay(t, seconds) * attack(t, 0.01)
	}).collect()
}

/// Scale so the loudest sample sits at `peak` (0..1), so every effect starts out evenly loud
fn normalise(mut sound: Vec<f32>, peak: f32) -> Vec<f32>{
	let max = sound.iter().fold(0.0f32, |m, s| m.max(s.abs()));
	if max > 0.0{
		for s in &mut sound{
			*s *= peak / max;
		}
	}
	//a few milliseconds of fade at the end so nothing cuts off with a click
	let fade = samples(0.01).min(sound.len());
	let len = sound.len();
	for i in 0..fade{
		sound[len - fade + i] *= 1.0 - i as f32 / fade as f32;
	}
	sound
}

fn write_wav(name: &str, sound: &[f32]){
	let path = format!("{}/{}.wav", OUT_DIR, name);
	let data: Vec<u8> = sound.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
	let mut file = fs::File::create(&path).unwrap();
	file.write_all(b"RIFF").unwrap();
	file.write_all(&(36 + data.len() as u32).to_le_bytes()).unwrap();
	file.write_all(b"WAVEfmt ").unwrap();
	file.write_all(&16u32.to_le_bytes()).unwrap(); //format chunk size
	file.write_all(&1u16.to_le_bytes()).unwrap(); //PCM
	file.write_all(&1u16.to_le_bytes()).unwrap(); //mono
	file.write_all(&RATE.to_le_bytes()).unwrap();
	file.write_all(&(RATE * 2).to_le_bytes()).unwrap(); //bytes per second
	file.write_all(&2u16.to_le_bytes()).unwrap(); //bytes per sample frame
	file.write_all(&16u16.to_le_bytes()).unwrap(); //bits per sample
	file.write_all(b"data").unwrap();
	file.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
	file.write_all(&data).unwrap();
	println!("{} ({:.2} s)", path, sound.len() as f32 / RATE as f32);
}

/// Bow: a quick "fwip" as the arrow leaves. Noise through a resonant filter whose pitch sweeps
/// sharply down, with a soft tap of the string underneath.
fn bow(noise: &mut Noise) -> Vec<f32>{
	let seconds = 0.17;
	//state-variable filter, so the band can sweep smoothly sample by sample
	let (mut low, mut band) = (0.0f32, 0.0f32);
	let whoosh: Vec<f32> = (0..samples(seconds)).map(|i| {
		let t = time(i) / seconds;
		let freq = 3800.0 * 0.18f32.powf(t);
		let f = 2.0 * (std::f32::consts::PI * freq / RATE as f32).sin();
		low += f * band;
		let high = noise.next() - low - 0.3 * band;
		band += f * high;
		band * attack(time(i), 0.012) * (1.0 - t).powi(2)
	}).collect();
	let mut out = silence(0.25);
	mix(&mut out, &whoosh, 0.0, 1.0);
	mix(&mut out, &thud(220.0, 130.0, 0.07), 0.0, 0.15);
	normalise(out, 0.8)
}

/// Build: setting a new block down, a solid thunk with a gritty scrape
fn build(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.35);
	mix(&mut out, &thud(160.0, 70.0, 0.3), 0.0, 1.0);
	mix(&mut out, &noise_burst(noise, 0.12, 0.08, 0.25), 0.0, 0.5);
	//a smaller knock as it settles
	mix(&mut out, &thud(220.0, 110.0, 0.1), 0.09, 0.35);
	normalise(out, 0.85)
}

/// Upgrade: a heavier thunk, then a metal brace clanking into place
fn upgrade(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.7);
	mix(&mut out, &thud(130.0, 55.0, 0.35), 0.0, 1.0);
	mix(&mut out, &noise_burst(noise, 0.15, 0.1, 0.2), 0.0, 0.5);
	let clank = partials(420.0, &[(1.0, 1.0, 0.45), (2.76, 0.6, 0.3), (5.4, 0.35, 0.2), (8.93, 0.2, 0.12)], 0.55);
	mix(&mut out, &clank, 0.11, 0.5);
	mix(&mut out, &noise_burst(noise, 0.02, 0.015, 0.7), 0.11, 0.4);
	normalise(out, 0.85)
}

/// Repair: three hammer taps on a nail, each a little different
fn repair(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.5);
	for (n, (at, pitch)) in [(0.0, 1.0), (0.13, 1.06), (0.26, 0.97)].into_iter().enumerate(){
		let tap = partials(1150.0 * pitch, &[(1.0, 1.0, 0.12), (2.3, 0.5, 0.08), (3.9, 0.3, 0.05)], 0.2);
		let gain = if n == 2 { 1.0 } else { 0.8 };
		mix(&mut out, &tap, at, 0.6 * gain);
		mix(&mut out, &noise_burst(noise, 0.015, 0.01, 0.8), at, 0.5 * gain);
		mix(&mut out, &thud(300.0, 180.0, 0.06), at, 0.4 * gain);
	}
	normalise(out, 0.8)
}

/// Window: two light glassy clinks
fn window(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.8);
	let glass = |base: f32| partials(base, &[(1.0, 1.0, 0.6), (1.59, 0.6, 0.5), (2.37, 0.45, 0.35), (3.61, 0.25, 0.25)], 0.65);
	mix(&mut out, &glass(2100.0), 0.0, 0.6);
	mix(&mut out, &noise_burst(noise, 0.01, 0.006, 0.9), 0.0, 0.3);
	mix(&mut out, &glass(2550.0), 0.12, 0.45);
	normalise(out, 0.7)
}

/// Door: a creaking hinge, then the latch clicking shut
fn door(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.75);
	//creak: a train of tiny clicks whose rate wobbles, rung through a couple of wooden resonances
	let length = samples(0.5);
	let mut phase = 0.0;
	let clicks: Vec<f32> = (0..length).map(|i| {
		let t = time(i);
		let rate = 55.0 + 25.0 * (t * 9.0).sin() + 15.0 * (t * 23.0).sin();
		phase += rate / RATE as f32;
		let envelope = (t / 0.5 * std::f32::consts::PI).sin();
		if phase >= 1.0 { phase -= 1.0; envelope } else { 0.0 }
	}).collect();
	let creak: Vec<f32> = bandpass(&clicks, 900.0, 18.0).iter().zip(bandpass(&clicks, 1700.0, 24.0))
		.map(|(a, b)| a + 0.6 * b).collect();
	mix(&mut out, &creak, 0.0, 1.0);
	//latch
	mix(&mut out, &thud(260.0, 140.0, 0.12), 0.55, 0.5);
	mix(&mut out, &partials(1800.0, &[(1.0, 1.0, 0.06), (2.1, 0.5, 0.04)], 0.1), 0.55, 0.35);
	mix(&mut out, &noise_burst(noise, 0.02, 0.01, 0.6), 0.55, 0.3);
	normalise(out, 0.75)
}

/// Heal: a quick rising arpeggio of soft chimes
fn heal(_noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(0.9);
	//C5, E5, G5, C6
	for (n, freq) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate(){
		mix(&mut out, &chime(freq, 0.6), n as f32 * 0.07, 1.0);
	}
	normalise(out, 0.6)
}

/// Ward: a low magical hum swelling up, with sparkles over it
fn ward(noise: &mut Noise) -> Vec<f32>{
	let seconds = 1.0;
	let hum: Vec<f32> = (0..samples(seconds)).map(|i| {
		let t = time(i);
		let swell = (t / seconds * std::f32::consts::PI).sin().powf(0.7);
		let tremolo = 0.75 + 0.25 * (TAU * 7.0 * t).sin();
		((TAU * 220.0 * t).sin() + 0.6 * (TAU * 330.0 * t).sin() + 0.25 * (TAU * 440.5 * t).sin()) * swell * tremolo
	}).collect();
	let mut out = silence(seconds);
	mix(&mut out, &hum, 0.0, 0.5);
	//sparkles: short high chimes scattered through the swell
	for n in 0..7{
		let at = 0.08 + n as f32 * 0.11 + noise.next().abs() * 0.04;
		let freq = 1800.0 + noise.next().abs() * 1600.0;
		mix(&mut out, &chime(freq, 0.18), at, 0.18);
	}
	normalise(out, 0.6)
}

/// Zombie attack: a rough growl with a swipe and a hit. `pitch` and `seed` make each variant
/// sound a little different.
fn zombie(noise: &mut Noise, pitch: f32, length: f32) -> Vec<f32>{
	let mut out = silence(length + 0.1);
	//growl: a buzzy, wobbling low voice (sawtooth plus noise) through a mouth-like resonance
	let mut phase = 0.0;
	let voice: Vec<f32> = (0..samples(length)).map(|i| {
		let t = time(i);
		let freq = pitch * (1.0 + 0.12 * (TAU * 6.0 * t).sin() + 0.05 * noise.next()) * (1.0 - 0.25 * t / length);
		phase = (phase + freq / RATE as f32) % 1.0;
		let saw = phase * 2.0 - 1.0;
		let envelope = attack(t, 0.04) * (1.0 - t / length).powf(0.8);
		(saw + 0.5 * noise.next()) * envelope
	}).collect();
	let growl: Vec<f32> = bandpass(&voice, 500.0, 1.2).iter().zip(bandpass(&voice, 1100.0, 2.0))
		.map(|(a, b)| a + 0.5 * b).collect();
	mix(&mut out, &growl, 0.0, 1.0);
	//the swipe and the hit
	let swipe: Vec<f32> = (0..samples(0.12)).map(|i| noise.next() * (time(i) / 0.12 * std::f32::consts::PI).sin()).collect();
	mix(&mut out, &bandpass(&swipe, 1400.0, 1.0), length * 0.3, 0.35);
	mix(&mut out, &thud(140.0, 60.0, 0.15), length * 0.3 + 0.1, 0.6);
	mix(&mut out, &noise_burst(noise, 0.05, 0.03, 0.3), length * 0.3 + 0.1, 0.4);
	normalise(out, 0.75)
}

/// Button alarm: one low klaxon blast, like an alert on a ship or a factory floor. Two slightly
/// detuned buzzy oscillators (the detuning gives a rough beating) swoop up to pitch as the horn
/// spins up, rasp like a vibrating diaphragm, and sag a little as it winds down. Band-pass
/// resonances give it a horn's nasal honk.
fn button_alarm(noise: &mut Noise) -> Vec<f32>{
	let seconds = 1.2;
	let pitch = 233.0;
	let (mut phase_a, mut phase_b) = (0.0f32, 0.0f32);
	let raw: Vec<f32> = (0..samples(seconds)).map(|i| {
		let t = time(i);
		//spin up over the first tenth of a second, droop over the last fifth
		let spin_up = 0.75 + 0.25 * (1.0 - (-t / 0.035).exp());
		let wind_down = 1.0 - 0.08 * ((t - (seconds - 0.22)) / 0.22).max(0.0);
		let freq = pitch * spin_up * wind_down;
		phase_a = (phase_a + freq / RATE as f32) % 1.0;
		phase_b = (phase_b + freq * 1.012 / RATE as f32) % 1.0;
		//a sawtooth and a square, for a brassy buzz
		let saw = phase_a * 2.0 - 1.0;
		let square = if phase_b < 0.5 { 0.8 } else { -0.8 };
		//the diaphragm's rasp: a fast flutter in loudness, plus a little hiss
		let rasp = 1.0 + 0.3 * (TAU * 38.0 * t).sin();
		let envelope = attack(t, 0.04) * attack(seconds - t, 0.18);
		((saw + square) * rasp + 0.15 * noise.next()) * envelope
	}).collect();
	//a horn's resonances, and a smoothed copy of the raw buzz for body
	let honk: Vec<f32> = bandpass(&raw, 650.0, 2.0).iter()
		.zip(bandpass(&raw, 1300.0, 3.0))
		.zip(lowpass(&raw, 0.15))
		.map(|((a, b), body)| a + 0.6 * b + 0.5 * body)
		.collect();
	normalise(honk, 0.8)
}

/// Button press: a chunky mechanical click, then a bell ringing out in relief
fn button_press(noise: &mut Noise) -> Vec<f32>{
	let mut out = silence(1.0);
	mix(&mut out, &noise_burst(noise, 0.02, 0.012, 0.8), 0.0, 0.6);
	mix(&mut out, &thud(200.0, 90.0, 0.12), 0.0, 0.8);
	mix(&mut out, &noise_burst(noise, 0.015, 0.01, 0.6), 0.05, 0.35);
	let bell = partials(880.0, &[(1.0, 1.0, 0.85), (2.0, 0.5, 0.6), (3.01, 0.3, 0.4), (4.17, 0.2, 0.3), (5.43, 0.1, 0.2)], 0.9);
	mix(&mut out, &bell, 0.07, 0.6);
	normalise(out, 0.8)
}

/// Learning an ability: a rising "bwoop", then two bright notes, like picking up a power-up
fn learn(_noise: &mut Noise) -> Vec<f32>{
	let sweep_seconds = 0.16;
	let mut phase = 0.0;
	let sweep: Vec<f32> = (0..samples(sweep_seconds)).map(|i| {
		let t = time(i);
		let freq = 300.0 * 3.0f32.powf(t / sweep_seconds);
		phase += TAU * freq / RATE as f32;
		(phase.sin() + 0.2 * (2.0 * phase).sin()) * attack(t, 0.01) * attack(sweep_seconds - t, 0.03)
	}).collect();
	let mut out = silence(0.55);
	mix(&mut out, &sweep, 0.0, 0.8);
	mix(&mut out, &chime(1174.66, 0.3), 0.15, 0.5);
	mix(&mut out, &chime(1567.98, 0.35), 0.21, 0.5);
	normalise(out, 0.7)
}

fn main(){
	fs::create_dir_all(OUT_DIR).unwrap();
	let mut noise = Noise(0x2545F4914F6CDD1D);
	//the bow has its own noise. The sounds after it were made with the shared noise the old
	//(plucked string) bow used up, so skip that much to keep them exactly as they were.
	write_wav("bow", &bow(&mut Noise(0x9E3779B97F4A7C15)));
	for _ in 0..(133 + 66 + 4410){
		noise.next();
	}
	write_wav("build", &build(&mut noise));
	write_wav("upgrade", &upgrade(&mut noise));
	write_wav("repair", &repair(&mut noise));
	write_wav("window", &window(&mut noise));
	write_wav("door", &door(&mut noise));
	write_wav("heal", &heal(&mut noise));
	write_wav("ward", &ward(&mut noise));
	write_wav("zombie_attack_1", &zombie(&mut noise, 85.0, 0.45));
	write_wav("zombie_attack_2", &zombie(&mut noise, 70.0, 0.55));
	write_wav("zombie_attack_3", &zombie(&mut noise, 100.0, 0.4));
	//newer sounds each get their own noise, so adding or changing one never alters the others
	write_wav("button_alarm", &button_alarm(&mut Noise(0xD1B54A32D192ED03)));
	write_wav("button_press", &button_press(&mut Noise(0xABCDEF1234567891)));
	write_wav("learn", &learn(&mut Noise(0x6C8E9CF570932BD5)));
}
