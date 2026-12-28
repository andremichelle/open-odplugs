// what the editor and the script module share

export const UnitNames = ["Factory", "Adolf", "AV-RE303", "Din Sync", "Kai Tracid"] as const
export const PatternCount = 8
export const StepCount = 16

const SoundKnobs = ["cutoff", "resonance", "envMod", "decay", "accent"] as const
const Scale = [0, 0, 0, 3, 5, 7, 7, 10, 12, 1] as const // minor with a touch of phrygian, mostly the root

/** hands every knob of the sound a random position from 0 to 1, TUNING and VOLUME stay */
export const randomize = (write: (field: string, unitValue: number) => void): void =>
    SoundKnobs.forEach(field => write(field, Math.random()))

export type Lists = "notes" | "octaves" | "gates" | "accents" | "slides"

/** hands every step of a pattern a random value */
export const randomizeSteps = (write: (list: Lists, step: number, value: number) => void): void => {
    const chance = (probability: number): number => Math.random() < probability ? 1 : 0
    for (let step = 0; step < StepCount; step++) {
        write("notes", step, Scale[Math.floor(Math.random() * Scale.length)])
        write("octaves", step, chance(0.2) - chance(0.15))
        write("gates", step, step === 0 ? 1 : chance(0.78))
        write("accents", step, chance(0.25))
        write("slides", step, chance(0.25))
    }
}
