import type {KindName} from "./kinds"

export type Explanation = {
    readonly what: string
    /** by field name */
    readonly knobs: Readonly<Record<string, string>>
    readonly attempt: string
}
export namespace Explain {
    export const Texts: Readonly<Record<KindName, Explanation>> = {
        Keys: {
            what: "The note you play. Pitch is its number: 60 is C3, one more is the next semitone. Gate is 1 while the key is down, Velocity is how hard you hit it, from 0 to 1.",
            knobs: {legato: "Retrigger starts the envelopes with every key. Legato leaves them running while another key is down. It matters with one voice."},
            attempt: "Plug Velocity into Level of an Amp and play soft and hard."
        },
        Oscillator: {
            what: "The raw tone. All four waves come out at once: Sine is the plain tone, Triangle is soft, Saw is bright, Pulse is hollow.",
            knobs: {
                octave: "whole octaves up or down.", semi: "semitones, 7 is a fifth.", fine: "hundredths of a semitone. Two oscillators slightly apart sound wide.",
                pulseWidth: "how long Pulse stays up. 50% is hollow, less is thin.", fmAmount: "how far the FM slot bends the wave.",
                fixed: "Keys follows the note, Fixed always plays C3."
            },
            attempt: "Plug Pulse instead of Saw into the filter. Then let an LFO move Width."
        },
        Supersaw: {
            what: "Seven saws in one block, each a little out of tune with the others. It is the sound of trance.",
            knobs: {detune: "how far the outer six are apart.", mix: "how loud the outer six are against the middle one."},
            attempt: "Turn Mix to 0%: one plain saw is left. Bring it back slowly."
        },
        Noise: {
            what: "All tones at once, for wind, waves and drums.", knobs: {pink: "White hisses, Pink is darker."},
            attempt: "Plug it into a filter with much Reso, then turn Cutoff. You hear the wind."
        },
        Envelope: {
            what: "One curve for each note. It rises when the key goes down, falls to Sustain, stays there while you hold the key, and fades once you let go.",
            knobs: {
                attack: "the time to the top.", decay: "the time from the top down to Sustain.", sustain: "the level while the key is held.",
                release: "the time to silence after the key."
            },
            attempt: "Set Attack to 500 ms and Release to 2 s: a pluck turns into a pad."
        },
        Lfo: {
            what: "A slow wave that moves other knobs, from -1 to 1. Too slow to hear, but you hear what it moves.",
            knobs: {
                wave: "the shape of the movement.", rate: "how fast it runs, in Hz or in note lengths of the song.", phase: "where in the wave it starts.",
                depth: "how far it swings.", keys: "Free lets it run on, the same for all voices. Keys starts it with each note.",
                sync: "Hz counts swings a second, Notes follows the tempo."
            },
            attempt: "Plug it into Cutoff of the filter and turn Rate slowly up."
        },
        SampleHold: {
            what: "Takes a new value at every step and holds it until the next one. Without a cable it picks random numbers from 0 to 1.",
            knobs: {rate: "steps a second, or note lengths.", smooth: "slides from step to step.", sync: "Hz counts steps a second, Notes follows the tempo."},
            attempt: "Plug it into Cutoff of the filter and hold a note: the robot from old films."
        },
        Filter: {
            what: "Low lets the deep tones pass, High the bright ones, Band only those around the bend. Notch cuts those out.",
            knobs: {
                cutoff: "where the bend sits.", resonance: "how much the bend rings. At the top it sings by itself.", amount: "how far the Cutoff slot moves the bend.",
                keyFollow: "high notes open it further.", steep: "24 dB cuts harder than 12 dB."
            },
            attempt: "Hold a note and turn Reso up. Then move Cutoff slowly: you hear single overtones step out."
        },
        Amp: {
            what: "Turns the sound up and down. Level says how far, from 0 for silence to 1. An envelope there gives each note its shape.",
            knobs: {gain: "the volume on top."}, attempt: "Pull the cable out of Level and see what the envelope did."
        },
        Mixer: {
            what: "Adds up to five signals, each with its own level. It takes sound as well as control signals.",
            knobs: {}, attempt: "Mix two oscillators, one of them an octave down."
        },
        Shaper: {
            what: "Bends the wave and so adds overtones. Soft is warm, Hard is harsh, Fold turns the peaks around and sounds like metal.",
            knobs: {shape: "how the wave is bent.", drive: "how hard it is pushed."}, attempt: "Feed a Sine, choose Fold and turn Drive slowly."
        },
        Value: {
            what: "Just a number. Drag it or double-click and type it. One Value can feed many slots.", knobs: {value: "the number."},
            attempt: "Set it to 7, add it to Pitch of Keys and play: everything sounds a fifth higher."
        },
        Add: {what: "Adds A and B. With a Value it shifts a signal: Pitch plus 12 is an octave higher.", knobs: {}, attempt: "Add an LFO to Pitch: that is vibrato. Turn its Depth down until it sounds good."},
        Multiply: {
            what: "Multiplies A and B. With a Value it scales a signal: 0.5 halves it, -1 flips it. Two sounds give a ring modulator.", knobs: {},
            attempt: "Multiply two Sines, one of them 7 semitones higher: a bell."
        },
        Range: {
            what: "Squeezes a signal evenly between two numbers. The lowest value becomes From, the highest becomes To.",
            knobs: {from: "the new lowest value. Above To, the signal is flipped.", to: "the new highest value.", bipolar: "says what comes in: 0 to 1 as from an envelope, ±1 as from an LFO."},
            attempt: "Send an S&H through it with From 48 and To 72, then through Quantize into Pitch."
        },
        Quantize: {
            what: "Rounds a pitch to the next semitone, or to the next note of the song's key.", knobs: {songKey: "Notes takes all twelve semitones, Key only those of the song's key."},
            attempt: "Feed it with random numbers from 48 to 72: a melody that is always in tune."
        },
        Compare: {what: "Opens its gate while A is above B. Without a cable, B is 0.", knobs: {}, attempt: "Plug an LFO into A and the gate into an Envelope: one held key repeats."},
        Glide: {
            what: "Slides from one value to the next instead of jumping.", knobs: {time: "how long the slide takes.", tied: "Always slides, or only while another key is still down (Tied)."},
            attempt: "Put it between Keys and an oscillator, set one voice and play legato."
        },
        Scope: {what: "Shows the signal of a cable, two periods of the note you play.", knobs: {}, attempt: "Plug the filter into it and turn Cutoff."},
        Out: {
            what: "Where the voice leaves the grid. Right without a cable plays the same as Left.", knobs: {volume: "how loud the synth is."},
            attempt: "Plug a second, slightly detuned oscillator into Right."
        }
    }
    export const Slots: Readonly<Record<string, string>> = {
        fm: "bends the wave many times a second", width: "moves the width of Pulse", sync: "starts the wave again whenever this signal rises",
        restart: "starts the LFO again whenever this rises above 0", clock: "takes a step whenever this rises above 0",
        gate: "opens the envelope while it is above 0", cutoffInput: "moves the bend, by Amount", level: "sets the volume", driveInput: "adds to Drive"
    }
    export const Welcome = "Pick a module from the list and connect the dots. Click a module to read about it. Play a note to see what every cable carries."
}
