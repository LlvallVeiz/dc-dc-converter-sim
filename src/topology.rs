//! Steady-state (CCM, ideal-component) equations for the three basic
//! non-isolated DC-DC topologies.
//!
//! Conventions used throughout the crate:
//! * `vout` is always the *magnitude* of the output voltage. The classic
//!   buck-boost inverts, so its real output is `-vout`; every equation here
//!   works with the magnitude, which is the convention in Erickson &
//!   Maksimovic and in TI's power-stage application notes.
//! * `duty` D is the switch on-time fraction, `freq` is the switching
//!   frequency in hertz, currents are in amperes, L in henries, C in farads.

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    Buck,
    Boost,
    BuckBoost,
}

impl Topology {
    pub fn name(&self) -> &'static str {
        match self {
            Topology::Buck => "buck",
            Topology::Boost => "boost",
            Topology::BuckBoost => "buck-boost",
        }
    }

    /// True when the topology inverts the output polarity.
    pub fn inverts(&self) -> bool {
        matches!(self, Topology::BuckBoost)
    }

    /// Check that a (vin, vout) pair is reachable by this topology in CCM.
    pub fn validate(&self, vin: f64, vout: f64) -> Result<(), String> {
        if !(vin > 0.0) || !(vout > 0.0) {
            return Err(format!(
                "vin and vout must be positive (got vin={vin}, vout={vout})"
            ));
        }
        match self {
            Topology::Buck if vout >= vin => Err(format!(
                "buck converter needs vout < vin (got vin={vin} V, vout={vout} V)"
            )),
            Topology::Boost if vout <= vin => Err(format!(
                "boost converter needs vout > vin (got vin={vin} V, vout={vout} V)"
            )),
            _ => Ok(()),
        }
    }

    /// CCM duty cycle for the target conversion ratio.
    ///
    /// * buck:       D = Vout / Vin
    /// * boost:      D = 1 - Vin / Vout
    /// * buck-boost: D = Vout / (Vin + Vout)   (magnitude)
    pub fn duty(&self, vin: f64, vout: f64) -> Result<f64, String> {
        self.validate(vin, vout)?;
        Ok(match self {
            Topology::Buck => vout / vin,
            Topology::Boost => 1.0 - vin / vout,
            Topology::BuckBoost => vout / (vin + vout),
        })
    }

    /// Ideal CCM voltage gain M = |Vout| / Vin as a function of duty.
    pub fn gain(&self, duty: f64) -> f64 {
        match self {
            Topology::Buck => duty,
            Topology::Boost => 1.0 / (1.0 - duty),
            Topology::BuckBoost => duty / (1.0 - duty),
        }
    }

    /// Average inductor current at output current `iout`.
    ///
    /// Buck: the inductor feeds the load directly, IL = Iout.
    /// Boost / buck-boost: the inductor only delivers charge to the output
    /// during the off-time, so IL = Iout / (1 - D).
    pub fn inductor_avg_current(&self, duty: f64, iout: f64) -> f64 {
        match self {
            Topology::Buck => iout,
            Topology::Boost | Topology::BuckBoost => iout / (1.0 - duty),
        }
    }

    /// Peak-to-peak inductor current ripple for a given inductance.
    ///
    /// * buck:       dIL = (Vin - Vout) * D / (L * f)
    /// * boost:      dIL = Vin * D / (L * f)
    /// * buck-boost: dIL = Vin * D / (L * f)
    pub fn inductor_ripple(&self, vin: f64, vout: f64, duty: f64, l: f64, freq: f64) -> f64 {
        match self {
            Topology::Buck => (vin - vout) * duty / (l * freq),
            Topology::Boost | Topology::BuckBoost => vin * duty / (l * freq),
        }
    }

    /// Inductance needed for a target peak-to-peak ripple current.
    pub fn inductance_for_ripple(
        &self,
        vin: f64,
        vout: f64,
        duty: f64,
        ripple: f64,
        freq: f64,
    ) -> f64 {
        match self {
            Topology::Buck => (vin - vout) * duty / (ripple * freq),
            Topology::Boost | Topology::BuckBoost => vin * duty / (ripple * freq),
        }
    }

    /// Capacitive (charge-balance) output voltage ripple, peak-to-peak.
    ///
    /// * buck: the capacitor absorbs the triangular ripple current,
    ///   dV = dIL / (8 * f * C).
    /// * boost / buck-boost: the capacitor alone supplies the load during
    ///   the on-time, dV = Iout * D / (f * C).
    pub fn capacitor_ripple(
        &self,
        duty: f64,
        iout: f64,
        inductor_ripple: f64,
        c: f64,
        freq: f64,
    ) -> f64 {
        match self {
            Topology::Buck => inductor_ripple / (8.0 * freq * c),
            Topology::Boost | Topology::BuckBoost => iout * duty / (freq * c),
        }
    }

    /// Capacitance needed for a target capacitive ripple voltage.
    pub fn capacitance_for_ripple(
        &self,
        duty: f64,
        iout: f64,
        inductor_ripple: f64,
        v_ripple: f64,
        freq: f64,
    ) -> f64 {
        match self {
            Topology::Buck => inductor_ripple / (8.0 * freq * v_ripple),
            Topology::Boost | Topology::BuckBoost => iout * duty / (freq * v_ripple),
        }
    }

    /// Additional ripple from capacitor ESR (first-order estimate).
    ///
    /// Buck: the ESR sees the triangular ripple, dV_esr ~= dIL * ESR.
    /// Boost / buck-boost: the capacitor current steps by roughly the peak
    /// inductor current when the diode starts conducting,
    /// dV_esr ~= (IL + dIL/2) * ESR.
    pub fn esr_ripple(&self, il_avg: f64, inductor_ripple: f64, esr: f64) -> f64 {
        match self {
            Topology::Buck => inductor_ripple * esr,
            Topology::Boost | Topology::BuckBoost => (il_avg + inductor_ripple / 2.0) * esr,
        }
    }

    /// Critical inductance: the CCM/DCM boundary at load resistance `r_load`.
    /// Below this inductance (or below the matching load current) the
    /// inductor current reaches zero every cycle (DCM).
    ///
    /// * buck:       Lcrit = (1 - D) * R / (2 f)
    /// * boost:      Lcrit = D (1 - D)^2 * R / (2 f)
    /// * buck-boost: Lcrit = (1 - D)^2 * R / (2 f)
    pub fn critical_inductance(&self, duty: f64, r_load: f64, freq: f64) -> f64 {
        let base = r_load / (2.0 * freq);
        match self {
            Topology::Buck => (1.0 - duty) * base,
            Topology::Boost => duty * (1.0 - duty).powi(2) * base,
            Topology::BuckBoost => (1.0 - duty).powi(2) * base,
        }
    }

    /// Output current at the CCM/DCM boundary for a given ripple current.
    /// CCM requires iout >= this value.
    pub fn critical_output_current(&self, duty: f64, inductor_ripple: f64) -> f64 {
        match self {
            Topology::Buck => inductor_ripple / 2.0,
            Topology::Boost | Topology::BuckBoost => (1.0 - duty) * inductor_ripple / 2.0,
        }
    }

    /// Voltage the switch (and diode) must block.
    pub fn switch_voltage_stress(&self, vin: f64, vout: f64) -> f64 {
        match self {
            Topology::Buck => vin,
            Topology::Boost => vout,
            Topology::BuckBoost => vin + vout,
        }
    }

    /// Average diode (rectifier) current.
    pub fn diode_avg_current(&self, duty: f64, iout: f64) -> f64 {
        match self {
            Topology::Buck => (1.0 - duty) * iout,
            Topology::Boost | Topology::BuckBoost => iout,
        }
    }

    /// Dimensionless conduction parameter K = 2L / (R * Ts) used in the
    /// DCM gain equations, and its critical value Kcrit(D).
    pub fn k_crit(&self, duty: f64) -> f64 {
        match self {
            Topology::Buck => 1.0 - duty,
            Topology::Boost => duty * (1.0 - duty).powi(2),
            Topology::BuckBoost => (1.0 - duty).powi(2),
        }
    }

    /// DCM voltage gain magnitude M = |Vout|/Vin for duty `duty` and
    /// conduction parameter `k = 2L/(R Ts)`. Valid for k < k_crit(duty);
    /// at k = k_crit it reduces exactly to the CCM gain.
    ///
    /// * buck:       M = 2 / (1 + sqrt(1 + 4K/D^2))
    /// * boost:      M = (1 + sqrt(1 + 4D^2/K)) / 2
    /// * buck-boost: M = D / sqrt(K)
    pub fn dcm_gain(&self, duty: f64, k: f64) -> f64 {
        match self {
            Topology::Buck => 2.0 / (1.0 + (1.0 + 4.0 * k / (duty * duty)).sqrt()),
            Topology::Boost => (1.0 + (1.0 + 4.0 * duty * duty / k).sqrt()) / 2.0,
            Topology::BuckBoost => duty / k.sqrt(),
        }
    }
}

impl fmt::Display for Topology {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Topology {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "buck" => Ok(Topology::Buck),
            "boost" => Ok(Topology::Boost),
            "buck-boost" | "buckboost" | "buck_boost" | "bb" => Ok(Topology::BuckBoost),
            other => Err(format!(
                "unknown topology '{other}' (expected buck, boost, or buck-boost)"
            )),
        }
    }
}

/// Conduction mode at an operating point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConductionMode {
    Ccm,
    Dcm,
    /// Within a small tolerance of the boundary.
    Boundary,
}

impl fmt::Display for ConductionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConductionMode::Ccm => "CCM",
            ConductionMode::Dcm => "DCM",
            ConductionMode::Boundary => "CCM/DCM boundary",
        })
    }
}

/// Classify the conduction mode from average and ripple inductor current.
pub fn conduction_mode(il_avg: f64, inductor_ripple: f64) -> ConductionMode {
    let valley = il_avg - inductor_ripple / 2.0;
    let tol = 1e-9 + 1e-6 * il_avg.abs();
    if valley > tol {
        ConductionMode::Ccm
    } else if valley < -tol {
        ConductionMode::Dcm
    } else {
        ConductionMode::Boundary
    }
}
