const SoundSliders = ["lfoRate", "pulseWidth", "pulseLevel", "sawLevel", "subLevel", "vcfFreq", "vcfRes", "vcfEnv", "vcfKybd",
    "decay", "sustain", "release"] as const

/** hands the sliders of the sound a random position from 0 to 1, the pitch, the volume and the bender stay */
export const randomize = (write: (field: string, unitValue: number) => void): void =>
    SoundSliders.forEach(field => write(field, Math.random()))
