//! The TB-303s the original's UNIT offers: Factory, as Roland trimmed it, and four units it was fitted to. The values
//! come from its core/voice.h, units.h and trims.h (model 4).

#[derive(Clone, Copy)]
pub struct Calibration {
    pub vcf_ring_hz: f64, // TM3: the ring at the centre of CUT OFF
    pub q21_beta: f64,
    pub q21_tail_ma: f64,
    pub vco_scale: f64, // TM5, octaves per volt
    pub tune_cents: f64, // TM4
    pub tuning_range_cents: f64, // TUNING, half its way
    pub meg_peak_v: f64, // the top of the filter envelope
    pub decay_pot_ohms: f64, // VR6
    pub meg_cap_uf: f64, // C62
    pub cutoff_taper_mid: f64, // VR3, the share of the track at the centre
    pub cutoff_taper_shape: f64,
    pub cutoff_knee: f64,
    pub env_mod_taper_mid: f64, // VR5
    pub env_mod_taper_shape: f64,
    pub env_mod_knee: f64,
    pub decay_taper_mid: f64, // VR6
    pub decay_taper_shape: f64,
    pub r47_ohms: f64,
    pub pin1_shift_v: f64, // how fast the VCA opens
    pub vca_swing: f64,
    pub vca_sat_v: f64, // where the VCA saturates
    pub r119_ohms: f64,
    pub r120_ohms: f64,
    pub c13_uf: f64, // the accent sweep
    pub vr4b_ohms: f64, // the second gang of RESONANCE
    pub c11_uf: f64, // the duty of the square
    pub r45_ohms: f64,
    pub c10_uf: f64,
    pub cutoff_dial_low: f64, // where the tracks of the knobs start and end
    pub cutoff_dial_high: f64,
    pub res_dial_low: f64,
    pub res_dial_high: f64,
    pub cutoff_dial_start: f64,
    pub cutoff_stop_track: f64,
    pub env_mod_dial_low: f64,
    pub env_mod_dial_high: f64,
    pub decay_dial_low: f64,
    pub decay_dial_high: f64,
    pub accent_dial_low: f64,
    pub accent_dial_high: f64,
    pub res_loss_i: f64,
    pub r72_ohms: f64,
    pub r63_ohms: f64,
    pub res_track_max: f64,
    pub vca_noise_nv: f64, // the hiss, nV per root Hz
    pub vca_pnp_node_pf: f64, // the click at the start of a note
    pub vca_npn_node_pf: f64,
    pub vca_node_leak_gohm: f64
}

pub const FACTORY: Calibration = Calibration {
    vcf_ring_hz: 500.0,
    q21_beta: 385.0,
    q21_tail_ma: 0.52,
    vco_scale: 1.0,
    tune_cents: 0.0,
    tuning_range_cents: 700.0,
    meg_peak_v: 9.583,
    decay_pot_ohms: 860000.0,
    meg_cap_uf: 1.0,
    cutoff_taper_mid: 0.1667756975346114,
    cutoff_taper_shape: 1.0,
    cutoff_knee: 0.5,
    env_mod_taper_mid: 0.15,
    env_mod_taper_shape: 1.0,
    env_mod_knee: 0.5,
    decay_taper_mid: 0.178,
    decay_taper_shape: 1.0,
    r47_ohms: 10000.0,
    pin1_shift_v: -0.08,
    vca_swing: 0.2,
    vca_sat_v: 1.09,
    r119_ohms: 47000.0,
    r120_ohms: 22000.0,
    c13_uf: 1.2,
    vr4b_ohms: 50000.0,
    c11_uf: 1.0,
    r45_ohms: 22000.0,
    c10_uf: 0.01,
    cutoff_dial_low: 0.18,
    cutoff_dial_high: 1.0,
    res_dial_low: 0.18,
    res_dial_high: 0.9,
    cutoff_dial_start: 0.25,
    cutoff_stop_track: 0.0,
    env_mod_dial_low: 0.16,
    env_mod_dial_high: 0.9,
    decay_dial_low: 0.0,
    decay_dial_high: 1.0,
    accent_dial_low: 0.05,
    accent_dial_high: 0.95,
    res_loss_i: 0.0011,
    r72_ohms: 86000.0,
    r63_ohms: 220000.0,
    res_track_max: 0.97,
    vca_noise_nv: 16.0,
    vca_pnp_node_pf: 20.0,
    vca_npn_node_pf: 7.0,
    vca_node_leak_gohm: 1.0
};

pub const ADOLF: Calibration = Calibration {
    vcf_ring_hz: 357.14285714285717,
    q21_beta: 363.0,
    q21_tail_ma: 0.53,
    vco_scale: 1.00105278316073,
    tune_cents: -3.100000000000158,
    meg_peak_v: 10.17,
    decay_pot_ohms: 847300.0,
    cutoff_taper_mid: 0.2027028358001004,
    pin1_shift_v: -0.135,
    vca_sat_v: 0.7,
    r119_ohms: 51848.0,
    r120_ohms: 24269.0,
    c13_uf: 1.452,
    env_mod_dial_low: 0.05,
    accent_dial_low: 0.0,
    accent_dial_high: 0.9425,
    ..FACTORY
};

pub const AV_RE303: Calibration = Calibration {
    vcf_ring_hz: 394.9447077409163,
    tune_cents: 3.1000000000003647,
    decay_pot_ohms: 811300.0,
    cutoff_taper_mid: 0.12574506996005916,
    env_mod_taper_mid: 0.2356,
    pin1_shift_v: -0.13,
    vca_sat_v: 0.7633,
    r119_ohms: 53113.0,
    r120_ohms: 24861.0,
    vr4b_ohms: 39690.0,
    c11_uf: 0.9,
    c10_uf: 0.007,
    cutoff_dial_low: 0.1268,
    cutoff_dial_high: 0.9339,
    res_dial_low: 0.09,
    res_dial_high: 0.84,
    cutoff_dial_start: 0.2,
    env_mod_dial_low: 0.235,
    env_mod_dial_high: 0.8647,
    accent_dial_low: 0.0,
    accent_dial_high: 0.86,
    r72_ohms: 96630.0,
    res_track_max: 0.9944,
    ..FACTORY
};

pub const DIN_SYNC: Calibration = Calibration {
    vcf_ring_hz: 340.13605442176873,
    q21_tail_ma: 0.5475,
    meg_peak_v: 9.946,
    decay_pot_ohms: 866400.0,
    cutoff_taper_mid: 0.2266455492214597,
    pin1_shift_v: -0.13,
    vca_sat_v: 0.9083,
    r119_ohms: 54408.0,
    r120_ohms: 25468.0,
    c13_uf: 1.197,
    vr4b_ohms: 44580.0,
    c11_uf: 0.87,
    cutoff_dial_low: 0.21,
    cutoff_dial_high: 0.935,
    res_dial_low: 0.195,
    res_dial_high: 0.855,
    cutoff_stop_track: 0.03,
    env_mod_dial_low: 0.145,
    env_mod_dial_high: 0.8925,
    accent_dial_low: 0.11,
    accent_dial_high: 0.89,
    r72_ohms: 91160.0,
    ..FACTORY
};

pub const KAI_TRACID: Calibration = Calibration {
    vcf_ring_hz: 425.531914893617,
    q21_beta: 342.0,
    q21_tail_ma: 0.5275,
    meg_peak_v: 9.209,
    meg_cap_uf: 1.04,
    cutoff_taper_shape: 0.5,
    cutoff_knee: 0.778,
    env_mod_taper_mid: 0.225,
    env_mod_knee: 0.61625,
    r47_ohms: 6800.0,
    pin1_shift_v: -0.11,
    vca_sat_v: 1.57,
    r119_ohms: 42604.0,
    r120_ohms: 19942.0,
    c13_uf: 1.196,
    vr4b_ohms: 42810.0,
    cutoff_dial_low: 0.0,
    cutoff_dial_high: 0.927,
    res_dial_low: 0.08,
    res_dial_high: 0.9075,
    cutoff_dial_start: 0.1,
    cutoff_stop_track: 0.078,
    env_mod_dial_low: 0.1475,
    env_mod_dial_high: 0.9275,
    accent_dial_low: 0.11,
    accent_dial_high: 0.9463,
    r72_ohms: 91240.0,
    r63_ohms: 212000.0,
    res_track_max: 0.98,
    ..FACTORY
};

/// in the order of the switch
pub const UNITS: [Calibration; 5] = [FACTORY, ADOLF, AV_RE303, DIN_SYNC, KAI_TRACID];
