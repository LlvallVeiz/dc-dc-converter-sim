//! First-order loss and efficiency model.
//!
//! Included: MOSFET conduction (Rds(on)), rectifier conduction (diode
//! Vf + dynamic resistance, or a synchronous MOSFET), inductor winding
//! resistance (DCR), capacitor ESR, and hard-switching overlap loss
//! `0.5 * V_block * I_L * (tr + tf) * f`. Gate-drive and core losses are
//! not modelled; see docs/RESEARCH.md for the assumptions.

use crate::design::Design;

#[derive(Debug, Clone, Copy)]
pub struct LossParams {
    /// MOSFET on-resistance, ohms.
    pub rds_on: f64,
    /// Diode forward voltage, volts (ignored when `synchronous`).
    pub diode_vf: f64,
    /// Diode dynamic resistance, ohms (ignored when `synchronous`).
    pub diode_rd: f64,
    /// Inductor DC resistance, ohms.
    pub inductor_dcr: f64,
    /// Output capacitor ESR, ohms.
    pub cap_esr: f64,
    /// Combined switch rise + fall time, seconds.
    pub switching_time: f64,
    /// Replace the diode with a synchronous MOSFET of `rds_on`.
    pub synchronous: bool,
}

impl Default for LossParams {
    /// Plausible small power-stage values used in the README example:
    /// 20 mOhm MOSFET, 0.45 V Schottky, 30 mOhm inductor DCR,
    /// 10 mOhm capacitor ESR, 50 ns total switching transition.
    fn default() -> Self {
        LossParams {
            rds_on: 0.020,
            diode_vf: 0.45,
            diode_rd: 0.010,
            inductor_dcr: 0.030,
            cap_esr: 0.010,
            switching_time: 50e-9,
            synchronous: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LossBreakdown {
    pub switch_conduction: f64,
    pub rectifier_conduction: f64,
    pub inductor: f64,
    pub capacitor: f64,
    pub switching: f64,
    pub total: f64,
    pub output_power: f64,
    pub input_power: f64,
    /// 0..1
    pub efficiency: f64,
}

pub fn estimate(design: &Design, params: &LossParams) -> LossBreakdown {
    let switch_conduction = design.switch_rms_current.powi(2) * params.rds_on;
    let rectifier_conduction = if params.synchronous {
        design.diode_rms_current.powi(2) * params.rds_on
    } else {
        params.diode_vf * design.diode_avg_current
            + design.diode_rms_current.powi(2) * params.diode_rd
    };
    let inductor = design.il_rms.powi(2) * params.inductor_dcr;
    let capacitor = design.cap_rms_current.powi(2) * params.cap_esr;
    // Hard-switching overlap: voltage blocked is the switch stress,
    // current commutated is (approximately) the average inductor current.
    let switching =
        0.5 * design.switch_voltage * design.il_avg * params.switching_time * design.freq;
    let total = switch_conduction + rectifier_conduction + inductor + capacitor + switching;
    let output_power = design.vout * design.iout;
    LossBreakdown {
        switch_conduction,
        rectifier_conduction,
        inductor,
        capacitor,
        switching,
        total,
        output_power,
        input_power: output_power + total,
        efficiency: output_power / (output_power + total),
    }
}
