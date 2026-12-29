//! Compares the playroutine and Paula with the original 68000 code on an emulated Amiga: random modules full of effects
//! and the examples. The original's results are kept as hashes. With PT_REFERENCE set to "<program> <ptplay> <folder>" the
//! program plays every module again and the test names the first tick and value that differ.
use opendaw_protracker::module::Module;
use opendaw_protracker::output::Output;
use opendaw_protracker::paula::{address, index_of, SLOT};
use opendaw_protracker::routine::Machine;

const TICKS: usize = 6000;
const FRAMES: usize = 40;

struct Random(u32);

impl Random {
    fn next(&mut self, below: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 3) % below
    }
}

fn random_module(seed: u32) -> Vec<u8> {
    let mut random = Random(seed.wrapping_mul(0x9e37_79b9) | 1);
    let mut module = vec![0u8; 1084];
    let mut samples = Vec::new();
    for sample in 0..31 {
        let length = 40 + random.next(3000);
        let at = 20 + 30 * sample;
        let (start, repeat) = match random.next(3) {
            0 => (0, 1),
            1 => (random.next(length / 2), random.next(length)),
            _ => (0, length)
        };
        for (offset, value) in [(22, length), (26, start), (28, repeat)] {
            module[at + offset..at + offset + 2].copy_from_slice(&(value as u16).to_be_bytes());
        }
        module[at + 24] = random.next(16) as u8;
        module[at + 25] = random.next(65) as u8;
        samples.extend((0..length * 2).map(|_| random.next(256) as u8));
    }
    let (length, patterns) = (2 + random.next(8), 1 + random.next(6));
    module[950] = length as u8;
    for position in 0..length {module[952 + position as usize] = random.next(patterns) as u8}
    module[952] = patterns as u8 - 1;
    module[1080..1084].copy_from_slice(b"M.K.");
    const PERIODS: [u32; 36] = [856, 808, 762, 720, 678, 640, 604, 570, 538, 508, 480, 453, 428, 404, 381, 360, 339, 320,
        302, 285, 269, 254, 240, 226, 214, 202, 190, 180, 170, 160, 151, 143, 135, 127, 120, 113];
    for cell in 0..patterns * 64 * 4 {
        let period = if random.next(3) == 0 {PERIODS[random.next(36) as usize] + if random.next(20) == 0 {random.next(30)} else {0}} else {0};
        let sample = if random.next(3) == 0 {random.next(32)} else {0};
        let (effect, argument) = match random.next(40) {
            0..=9 => (0, 0),
            10..=13 => (random.next(8), random.next(256)),
            14..=20 => (random.next(8), 0),
            21..=30 => (14, random.next(256)),
            31..=33 => (random.next(4) + 7, random.next(256)),
            34 => (15, 1 + random.next(12)),
            35 => (12, random.next(80)),
            36 => (9, random.next(8)),
            37 if random.next(12) == 0 => (13, random.next(100)),
            38 if random.next(20) == 0 => (11, random.next(length)),
            39 if random.next(300) == 0 => (15, 0),
            _ => (5, random.next(16) * 16)
        };
        // without a sample a channel plays what lies at address 0 of the Amiga
        if cell / 256 == patterns - 1 && cell % 256 < 4 {
            module.extend([0x11, 0xac, 0x10, 0]);
            continue
        }
        module.extend([(sample as u8 & 0xf0) | (period >> 8) as u8, period as u8, (sample as u8) << 4 | effect as u8, argument as u8]);
    }
    module.extend(samples);
    module
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|chunk| {
        let bits = (0..3).fold(0u32, |bits, index| bits << 8 | *chunk.get(index).unwrap_or(&0) as u32);
        (0..4).map(move |index| if index <= chunk.len() {LETTERS[(bits >> (18 - 6 * index) & 63) as usize] as char} else {'='})
    }).collect()
}

fn hash(hash: &mut u64, value: u32) {*hash = (*hash ^ value as u64).wrapping_mul(0x100_0000_01b3)}

fn play(file: &[u8], declick: bool, mut each: impl FnMut(usize, [u32; 24], &[[f32; 2]])) -> u64 {
    // SAFETY: numbers, bools and arrays of them
    let mut module: Box<Module> = unsafe { Box::new_zeroed().assume_init() };
    let mut machine: Box<Machine> = unsafe { Box::new_zeroed().assume_init() };
    let mut output: Box<Output> = unsafe { Box::new_zeroed().assume_init() };
    module.set_header(&base64(&file[..1084]));
    let patterns = file[952..1080].iter().copied().max().unwrap() as usize + 1;
    for index in 0..patterns {module.set_pattern(index, &base64(&file[1084 + index * 1024..][..1024]))}
    let mut at = 1084 + patterns * 1024;
    // where the original puts the samples
    let mut start = 0x80000 + 1084 + 128 * 1024;
    let starts: Vec<u32> = (0..31).map(|index| {
        let length = u16::from_be_bytes([file[42 + 30 * index], file[43 + 30 * index]]) as usize * 2;
        module.set_sample(index, &base64(&file[at.min(file.len())..(at + length).min(file.len())]));
        at += length;
        start += length as u32;
        start - length as u32
    }).collect();
    assert!(!module.settle());
    let (song, samples) = module.parts();
    machine.start();
    output.init(48000.0);
    output.mix(std::array::from_fn(|channel| [(channel + 1) as f32 * 0.25, (4 - channel) as f32 * 0.2]), 0);
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for tick in 0..TICKS {
        machine.paula.declick = declick;
        machine.tick(&song, &mut |address, _| if let Some(index) = index_of(address) {samples[index] = !samples[index]});
        let mut registers = [0u32; 24];
        for (channel, target) in machine.paula.channels.iter().zip(registers.chunks_exact_mut(5)) {
            let location = index_of(channel.location).map_or(channel.location, |index| starts[index / SLOT] + (channel.location - address(index / SLOT)));
            target.copy_from_slice(&[location, channel.length as u32, channel.period as u32, channel.level() as u32, channel.on as u32]);
        }
        registers[20..].copy_from_slice(&[machine.position as u32, machine.row() as u32, machine.ticks_per_row(), machine.paula.filter_off as u32]);
        let led = !machine.paula.filter_off;
        let sound: Vec<[f32; 2]> = (0..FRAMES).map(|_| {
            let channels = machine.paula.frame(output.clocks(), 1000.0 / 48000.0, samples);
            output.frame(channels, led)
        }).collect();
        for value in registers {hash(&mut sum, value)}
        // rounded far below hearing, so another compiler's last bits do not matter
        for frame in &sound {for value in frame {hash(&mut sum, (value * 4096.0).round() as i32 as u32)}}
        each(tick, registers, &sound);
    }
    sum
}

fn compare(name: &str, file: &[u8], declick: bool, expected: u64) {
    if let Ok(setting) = std::env::var("PT_REFERENCE") {
        let [program, routine, folder] = setting.split(' ').collect::<Vec<_>>().try_into().unwrap();
        let (module, out) = (format!("{folder}/{name}.mod"), format!("{folder}/{name}.out"));
        std::fs::write(&module, file).unwrap();
        assert!(std::process::Command::new(program).args([routine, &module, &TICKS.to_string(), &FRAMES.to_string(), &out,
            if declick {"1"} else {"0"}]).status().unwrap().success());
        let result = std::fs::read(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        let word = |index: usize| u32::from_le_bytes(result[index * 4..index * 4 + 4].try_into().unwrap());
        let (mut largest, mut level) = (0.0f32, 0.0f32);
        let sum = play(file, declick, |tick, registers, sound| {
            let base = tick * (24 + 2 * FRAMES);
            let theirs: [u32; 24] = std::array::from_fn(|index| word(base + index));
            assert_eq!(registers, theirs, "{name} tick {tick}");
            for (index, frame) in sound.iter().enumerate() {
                for (side, value) in frame.iter().enumerate() {
                    let reference = f32::from_bits(word(base + 24 + side * FRAMES + index));
                    largest = largest.max((value - reference).abs());
                    level = level.max(reference.abs());
                    assert!((value - reference).abs() < 1.0e-5, "{name} tick {tick} frame {index}: {value} not {reference}");
                }
            }
        });
        println!("(\"{name}\", {sum:#x}), // level {level}, difference {largest:e}");
        return
    }
    assert_eq!(play(file, declick, |_, _, _| {}), expected, "{name}");
}

const RANDOM: [u64; 24] = [
    0x84d7010e1d5c0e0, 0xcbbeca3bdb31ae5a, 0x9dae82b9c6c4e384, 0xa045a437717e447f,
    0x5ef0b128edda27ae, 0xdfa67f859ab349af, 0x2057a467f3722c7e, 0x654f88c6a7478a85,
    0x95ea16d5caed6c23, 0x79a54363a138e4ed, 0x6681ccecdb858925, 0xff5e91c3b2fa8015,
    0x1d12d01bb2647768, 0x65539850988e3516, 0x5dba76237f794b7a, 0xcdc430cfff6cdae8,
    0x5f783e98cf63e024, 0xd3bb51edd921ed4b, 0x719730e16f4bc8ff, 0x320d0b072e8e9ff5,
    0xbfd48d672e022715, 0x68d4bde50194e305, 0x9662cac04874dc61, 0x4c8ad2dd68ddaa9d
];

#[test]
fn random_modules() {
    for (index, expected) in RANDOM.into_iter().enumerate() {
        compare(&format!("random-{index}"), &random_module(index as u32 + 1), index % 4 == 3, expected)
    }
}

#[test]
fn examples() {
    for (name, expected) in [("8bit_castle", 0x4b025fff08f25ab6), ("jam_-_heatwave_cruise", 0x78a8020cdac85253),
        ("jam_-_highway_encounter", 0xab16b6d44684c136), ("kc-dancinonamiga", 0xa39fc8b55a62f0b2)] {
        compare(name, &std::fs::read(format!("assets/{name}.mod")).unwrap(), false, expected)
    }
}
