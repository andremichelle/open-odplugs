//! The player: jumps land where playing on would be, whatever the tempo, and the ticks of a beat spread evenly.
use opendaw_protracker::module::Module;
use opendaw_protracker::output::Output;
use opendaw_protracker::player::Player;

const RATE: f64 = 48000.0;

struct Setup {module: Box<Module>, player: Box<Player>, output: Box<Output>, frame: f64, tempo: f64}

impl Setup {
    fn new(tempo: f64) -> Self {
        // SAFETY: numbers, bools and arrays of them
        let (mut module, mut player, mut output): (Box<Module>, Box<Player>, Box<Output>) =
            unsafe { (Box::new_zeroed().assume_init(), Box::new_zeroed().assume_init(), Box::new_zeroed().assume_init()) };
        assert!(module.settle());
        player.rescan();
        output.init(RATE);
        output.filter = false;
        output.mix([[0.5, 0.5]; 4], 0);
        Self {module, player, output, frame: 0.0, tempo}
    }

    fn beats(&self) -> f64 {self.frame / RATE * self.tempo / 60.0}

    fn jump(&mut self, beats: f64) {self.frame = beats * 60.0 / self.tempo * RATE}

    fn block(&mut self) -> [f32; 128] {
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        let (beats, frame, tempo) = (self.beats(), self.frame, self.tempo);
        let (song, samples) = self.module.parts();
        self.player.play(song, samples, &mut self.output, false, beats, tempo as f32, RATE as f32,
            |beat| beat * 60.0 / tempo * RATE - frame, &mut left, &mut right);
        self.player.prepare(song, samples, tempo as f32);
        self.frame += 128.0;
        left
    }

    fn sound(&mut self, blocks: usize) -> Vec<f32> {(0..blocks).flat_map(|_| self.block()).collect()}
}

fn difference(left: &[f32], right: &[f32]) -> f32 {
    let energy: f32 = left.iter().map(|value| value * value).sum();
    let error: f32 = left.iter().zip(right).map(|(left, right)| (left - right).powi(2)).sum();
    (error / energy).sqrt()
}

#[test]
fn a_jump_lands_where_playing_on_is() {
    for tempo in [90.0, 125.0, 180.0] {
        // 32 blocks at a time, so every start is a whole number of blocks
        let mut straight = Setup::new(tempo);
        let whole = straight.sound(6000);
        let mut jumping = Setup::new(tempo);
        for start in [5000usize, 37, 2111, 0, 3777, 640] {
            jumping.jump(start as f64 * 128.0 / RATE * tempo / 60.0);
            let part = jumping.sound(200);
            let error = difference(&whole[start * 128..][..part.len()], &part);
            assert!(error < 0.12, "{tempo} bpm, block {start}: {error}");
        }
    }
}

#[test]
fn a_new_tempo_lands_there_too() {
    let mut slow = Setup::new(125.0);
    slow.sound(3000);
    // the scan ran at 125, now the tempo is another
    slow.tempo = 150.0;
    slow.jump(20.3);
    let part = slow.sound(300);
    let mut straight = Setup::new(150.0);
    let mut fresh = straight.sound(((20.3 * 60.0 / 150.0 * RATE) / 128.0) as usize);
    fresh.clear();
    straight.jump(20.3);
    fresh.extend(straight.sound(300));
    assert!(difference(&fresh, &part) < 0.05);
}

#[test]
fn a_stop_and_a_start_repeat_the_sound() {
    let mut setup = Setup::new(125.0);
    let first = setup.sound(500);
    setup.player.stop();
    setup.jump(0.0);
    // the clocks of a frame are where they were left
    assert!(difference(&first, &setup.sound(500)) < 0.05);
}
