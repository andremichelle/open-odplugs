use abi::{BlockFlags, EventRecord, GrooveFollower, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use opendaw_ro_mono_303::sequencer::{is_own, Sequencer, STEPS};

const PLAY: BlockFlags = BlockFlags(BlockFlags::TRANSPORTING | BlockFlags::PLAYING);
const JUMP: BlockFlags = BlockFlags(BlockFlags::TRANSPORTING | BlockFlags::PLAYING | BlockFlags::DISCONTINUOUS);
const STOP: BlockFlags = BlockFlags(0);
const EMPTY: EventRecord = EventRecord {position: 0.0, offset: 0, kind: 0, id: 0, pitch: 0, velocity: 0.0, cent: 0.0, duration: 0.0};

fn sequencer() -> Sequencer {
    let mut sequencer = Sequencer::new(GrooveFollower::observe(&[22]));
    sequencer.selected = 1;
    let pattern = &mut sequencer.patterns[0];
    pattern.lists[0] = [0, 12, 3, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5]; // notes
    pattern.lists[2] = [1; STEPS];
    pattern.lists[2][5] = 0; // a rest
    pattern.lists[3][1] = 1; // an accent
    pattern.lists[4][2] = 1; // slides into step 3
    pattern.lists[4][4] = 1; // slides into the rest, plays as usual
    pattern.lists[4][15] = 1; // slides over the end
    sequencer
}

fn play(sequencer: &mut Sequencer, from: f64, to: f64, block: f64) -> Vec<EventRecord> {
    let mut events = Vec::new();
    let mut position = from;
    while position < to {
        let end = (position + block).min(to);
        let mut out = [EMPTY; 64];
        let count = sequencer.generate(position, end, if position == from {JUMP} else {PLAY}, &mut out);
        for event in &out[..count] {assert!(event.position >= position && event.position < end + 1e-9)}
        events.extend_from_slice(&out[..count]);
        position = end;
    }
    events.sort_by(|a, b| (a.position, a.kind == EVENT_NOTE_ON).partial_cmp(&(b.position, b.kind == EVENT_NOTE_ON)).unwrap());
    events
}

#[test]
fn steps_play_in_time_with_accent_slide_and_rest() {
    let events = play(&mut sequencer(), 0.0, 3840.0, 5.12);
    let ons: Vec<_> = events.iter().filter(|event| event.kind == EVENT_NOTE_ON).collect();
    assert_eq!(ons.iter().map(|event| (event.position / 240.0) as usize).collect::<Vec<_>>(),
        (0..16).filter(|step| *step != 5).collect::<Vec<_>>());
    assert_eq!([ons[0].pitch, ons[1].pitch, ons[2].pitch, ons[3].pitch], [36, 48, 39, 43]);
    assert!(ons[1].velocity * 127.0 >= 100.0 && ons[0].velocity * 127.0 < 100.0);
    let off = |id: u32| events.iter().find(|event| event.kind == EVENT_NOTE_OFF && event.id == id).unwrap().position;
    assert!((off(ons[0].id) - 120.0).abs() < 0.01);
    assert!(off(ons[2].id) > 3.0 * 240.0, "a slide reaches into the next step");
    assert!((off(ons[4].id) - 4.5 * 240.0).abs() < 0.01, "a slide into a rest does not");
}

#[test]
fn every_note_ends_once_whatever_the_blocks() {
    for block in [1.0, 5.12, 77.7, 240.0, 1000.0] {
        let mut sequencer = sequencer();
        let mut events = play(&mut sequencer, 0.0, 7000.0, block);
        let mut out = [EMPTY; 8];
        let count = sequencer.generate(7000.0, 7000.0, STOP, &mut out);
        events.extend_from_slice(&out[..count]);
        assert!(!sequencer.playing());
        let mut held = Vec::new();
        for event in events {
            assert!(is_own(event.id));
            if event.kind == EVENT_NOTE_ON {held.push(event.id)} else {
                let index = held.iter().position(|id| *id == event.id).expect("ends a note that sounds");
                held.remove(index);
            }
            assert!(held.len() <= 2);
        }
        assert!(held.is_empty(), "{block}: {held:?}");
    }
}

#[test]
fn a_jump_a_stop_and_off_end_the_notes() {
    for (flags, selected) in [(JUMP, 1), (STOP, 1), (PLAY, 0)] {
        let mut sequencer = sequencer();
        let mut out = [EMPTY; 8];
        assert_eq!(sequencer.generate(0.0, 10.0, JUMP, &mut out), 1);
        sequencer.selected = selected;
        assert_eq!(sequencer.generate(10.0, 20.0, flags, &mut out), 1);
        assert_eq!(out[0].kind, EVENT_NOTE_OFF);
    }
}

#[test]
fn length_and_rate_set_the_repeat() {
    let mut sequencer = sequencer();
    sequencer.patterns[0].length = 3;
    sequencer.rate = 0; // 1/8
    let events = play(&mut sequencer, 0.0, 480.0 * 6.0, 13.0);
    let pitches: Vec<_> = events.iter().filter(|event| event.kind == EVENT_NOTE_ON).map(|event| event.pitch).collect();
    assert_eq!(pitches, [36, 48, 39, 36, 48, 39]);
    assert_eq!(sequencer.step_at(480.0 * 4.5), 1);
}
