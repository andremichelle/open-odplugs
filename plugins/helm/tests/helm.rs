//! What is easy to break: who gets a voice, what a route does and when, that a group of voices filters as one alone, the repeats.
use opendaw_helm::curves::{Frames, BLOCK};
use opendaw_helm::filter;
use opendaw_helm::notes::{Allocator, Event, Key, VOICES};
use opendaw_helm::params::*;
use opendaw_helm::routes::{Routes, MONO_LFO_1, MONO_LFO_2};
use opendaw_helm::stutter::Stutter;
use opendaw_helm::voice::Voice;

fn zeroed<T: ?Sized>() -> Box<T> where T: Sized {
    // SAFETY: only used for what the engine zeroes too
    unsafe { Box::new_zeroed().assume_init() }
}

fn key(id: u32) -> Key {Key {id, key: id as f32, velocity: 0.8}}

fn allocator(polyphony: usize) -> Box<Allocator> {
    let mut notes: Box<Allocator> = zeroed();
    notes.init();
    notes.polyphony = polyphony;
    notes
}

fn sounding(notes: &Allocator) -> Vec<f32> {
    notes.active().iter().map(|&voice| &notes.orders[voice as usize]).filter(|order| order.event == Event::On).map(|order| order.key.key).collect()
}

#[test]
fn the_oldest_voice_is_stolen_and_a_held_key_comes_back() {
    let mut notes = allocator(2);
    for id in [60, 62, 64] {
        notes.note_on(key(id), 0);
        notes.limit(2);
    }
    assert_eq!(sounding(&notes), [62.0, 64.0]);
    notes.note_off(64, 0);
    notes.limit(2);
    let mut keys = sounding(&notes);
    keys.sort_by(f32::total_cmp);
    assert_eq!(keys, [60.0, 62.0]);
}

#[test]
fn every_voice_comes_free_again() {
    let mut notes = allocator(32);
    for round in 0..100 {
        for id in 0..40 {
            notes.note_on(key(id + round), 0);
            notes.limit(32);
        }
        for id in 0..40 {notes.note_off(id + round, 0)}
        notes.retire(&[true; VOICES]);
        assert!(notes.is_idle(), "round {round}");
    }
}

#[test]
fn routes_leave_out_what_cannot_be_moved() {
    let mut routes: Box<Routes> = zeroed();
    routes.read(&format!("3 {CUTOFF} 5;99 {CUTOFF} 1;3 {FILTER_ON} 1;nonsense;0 9999 1; 4 {MONO_LFO_1_FREQUENCY} 0.5"));
    let read: Vec<_> = routes.all().iter().map(|route| (route.source, route.target, route.amount, route.late)).collect();
    assert_eq!(read, [(MONO_LFO_1, CUTOFF, 5.0, false), (MONO_LFO_2, MONO_LFO_1_FREQUENCY, 0.5, false)]);
    // LFO 2 moves LFO 1, so it goes first
    let place = |source| routes.mono_order.iter().position(|&other| other == source);
    assert!(place(MONO_LFO_2) < place(MONO_LFO_1));
}

#[test]
fn a_ring_of_routes_is_broken_by_the_block_before() {
    let mut routes: Box<Routes> = zeroed();
    routes.read(&format!("{MONO_LFO_1} {MONO_LFO_2_FREQUENCY} 1;{MONO_LFO_2} {MONO_LFO_1_FREQUENCY} 1"));
    assert_eq!(routes.all().iter().filter(|route| route.late).count(), 1);
}

#[test]
fn voices_filter_side_by_side_as_alone() {
    let sound = |voice: usize| -> Frames {core::array::from_fn(|index| ((index * (voice + 3)) as f32 * 0.07).sin())};
    let voices = || -> Box<[Voice; 4]> {
        let mut voices: Box<[Voice; 4]> = zeroed();
        for (index, voice) in voices.iter_mut().enumerate() {
            let (g, k) = (0.05 + index as f32 * 0.1, 0.4);
            let first = 1.0 / (1.0 + g * (g + k));
            voice.filter.coefficients = [first, g * first, g * g * first];
            voice.filter.mix_to = [0.1 * index as f32, 0.5, 1.0];
            voice.filter.drive_to = 1.0 + index as f32;
        }
        voices
    };
    for steep in [false, true] {
        let (mut together, mut alone) = (voices(), voices());
        for block in 0..3 {
            // a note can cut the block at any frame
            let frames = [BLOCK, 37, 1][block];
            let mut group: [Frames; 4] = core::array::from_fn(sound);
            filter::process(&mut *together, &mut group, &[0, 1, 2, 3], steep, block == 0, frames);
            for (voice, together) in group.iter().enumerate() {
                let mut single: [Frames; 4] = core::array::from_fn(sound);
                filter::process(&mut *alone, &mut single, &[voice as u8], steep, block == 0, frames);
                assert!(together[..frames].iter().any(|value| value.abs() > 1e-4));
                assert_eq!(together[..frames], single[voice][..frames], "voice {voice} steep {steep}");
            }
        }
    }
}

#[test]
fn the_stutter_repeats_what_it_recorded() {
    let mut stutter: Box<Stutter> = zeroed();
    stutter.set(1000.0, 5000.0, 0.02);
    let mut sound: Vec<f32> = Vec::new();
    for block in 0..38 {
        let mut audio: Frames = core::array::from_fn(|index| (block * BLOCK + index) as f32);
        stutter.process(BLOCK, block == 0, &mut audio);
        sound.extend(&audio[..BLOCK]);
    }
    for frame in 300..700 {
        for repeat in 1..4 {assert!((sound[frame + repeat * 1000] - frame as f32).abs() < 0.1 * frame as f32, "{frame} {repeat}: {}", sound[frame + repeat * 1000])}
    }
}
