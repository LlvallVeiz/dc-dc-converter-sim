//! Power-stage design: turn a specification (Vin, Vout, Iout, f, ripple
//! targets) into component values and device stresses, or analyse a design
//! with already-chosen L and C.

use crate::topology::{conduction_mode, ConductionMode, Topology};

/// Design specification. `vout` is a magnitude (see topology module docs).
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub topology: Topology,
    pub vin: f64,
    pub vout: f64,
    pub iout: f64,
    pub freq: f64,
    /// Target inductor ripple as a fraction of average inductor current
    /// (0.2–0.4 is the usual compromise in TI SLVA477 / SLVA372).
    pub ripple_ratio: f64,
    /// Target capacitive output ripple, peak-to-peak volts.
    pub v_ripple_target: f64,
    /// Output capacitor ESR in ohms (0 for ideal).
    pub cap_esr: f64,
}

impl Spec {
    pub fn validate(&self) -> Result<(), String> {
        self.topology.validate(self.vin, self.vout)?;
        if !(self.iout > 0.0) {
            return Err(format!("iout must be positive (got {})", self.iout));
        }
        if !(self.freq > 0.0) {
            return Err(format!("freq must be positive (got {})", self.freq));
        }
        if !(self.ripple_ratio > 0.0 && self.ripple_ratio < 2.0) {
            return Err(format!(
                "ripple_ratio must be in (0, 2) (got {})",
                self.ripple_ratio
            ));
        }
        if !(self.v_ripple_target > 0.0) {
            return Err(format!(
                "v_ripple_target must be positive (got {})",
                self.v_ripple_target
            ));
        }
        if self.cap_esr < 0.0 {
            return Err(format!("cap_esr must be >= 0 (got {})", self.cap_esr));
        }
        Ok(())
    }

    pub fn load_resistance(&self) -> f64 {
        self.vout / self.iout
    }

    pub fn output_power(&self) -> f64 {
        self.vout * self.iout
    }
}

/// A fully evaluated operating point / design.
#[derive(Debug, Clone, Copy)]
pub struct Design {
    pub topology: Topology,
    pub vin: f64,
    pub vout: f64,
    pub iout: f64,
    pub freq: f64,
    pub duty: f64,
    pub inductance: f64,
    pub capacitance: f64,
    pub il_avg: f64,
    pub il_ripple: f64,
    pub il_peak: f64,
    pub il_valley: f64,
    pub il_rms: f64,
    /// Capacitive ripple only, peak-to-peak.
    pub v_ripple_cap: f64,
    /// ESR contribution estimate, peak-to-peak.
    pub v_ripple_esr: f64,
    /// Sum of the two (conservative first-order total).
    pub v_ripple_total: f64,
    pub critical_inductance: f64,
    pub critical_iout: f64,
    pub mode: ConductionMode,
    pub switch_voltage: f64,
    pub switch_peak_current: f64,
    pub switch_rms_current: f64,
    pub diode_avg_current: f64,
    pub diode_rms_current: f64,
    pub cap_rms_current: f64,
    pub input_avg_current: f64,
}

fn rms_with_ripple(avg: f64, ripple_pp: f64) -> f64 {
    // Triangular ripple: variance = (dI/2)^2 / 3 = dI^2 / 12.
    (avg * avg + ripple_pp * ripple_pp / 12.0).sqrt()
}

/// Evaluate all stresses/ripples for chosen L and C at the spec point.
pub fn analyze(spec: &Spec, inductance: f64, capacitance: f64) -> Result<Design, String> {
    spec.validate()?;
    if !(inductance > 0.0) {
        return Err(format!("inductance must be positive (got {inductance})"));
    }
    if !(capacitance > 0.0) {
        return Err(format!("capacitance must be positive (got {capacitance})"));
    }
    let t = spec.topology;
    let duty = t.duty(spec.vin, spec.vout)?;
    let il_avg = t.inductor_avg_current(duty, spec.iout);
    let il_ripple = t.inductor_ripple(spec.vin, spec.vout, duty, inductance, spec.freq);
    let il_rms = rms_with_ripple(il_avg, il_ripple);
    let v_ripple_cap =
        t.capacitor_ripple(duty, spec.iout, il_ripple, capacitance, spec.freq);
    let v_ripple_esr = t.esr_ripple(il_avg, il_ripple, spec.cap_esr);
    let r_load = spec.load_resistance();

    // Switch conducts IL during D, diode during (1-D); RMS values scale the
    // inductor-current RMS by sqrt of the conduction fraction.
    let switch_rms = il_rms * duty.sqrt();
    let diode_rms = il_rms * (1.0 - duty).sqrt();
    let cap_rms = match t {
        // Buck capacitor current is the AC part of IL.
        Topology::Buck => il_ripple / 12.0f64.sqrt(),
        // Boost / buck-boost: cap supplies Iout during D and recharges
        // during (1-D); standard first-order result Iout*sqrt(D/(1-D)).
        Topology::Boost | Topology::BuckBoost => {
            spec.iout * (duty / (1.0 - duty)).sqrt()
        }
    };
    let input_avg = match t {
        Topology::Buck => duty * il_avg,
        Topology::Boost | Topology::BuckBoost => il_avg,
    };

    Ok(Design {
        topology: t,
        vin: spec.vin,
        vout: spec.vout,
        iout: spec.iout,
        freq: spec.freq,
        duty,
        inductance,
        capacitance,
        il_avg,
        il_ripple,
        il_peak: il_avg + il_ripple / 2.0,
        il_valley: il_avg - il_ripple / 2.0,
        il_rms,
        v_ripple_cap,
        v_ripple_esr,
        v_ripple_total: v_ripple_cap + v_ripple_esr,
        critical_inductance: t.critical_inductance(duty, r_load, spec.freq),
        critical_iout: t.critical_output_current(duty, il_ripple),
        mode: conduction_mode(il_avg, il_ripple),
        switch_voltage: t.switch_voltage_stress(spec.vin, spec.vout),
        switch_peak_current: il_avg + il_ripple / 2.0,
        switch_rms_current: switch_rms,
        diode_avg_current: t.diode_avg_current(duty, spec.iout),
        diode_rms_current: diode_rms,
        cap_rms_current: cap_rms,
        input_avg_current: input_avg,
    })
}

/// Design L and C from the ripple targets in the spec, then analyse.
pub fn design(spec: &Spec) -> Result<Design, String> {
    spec.validate()?;
    let t = spec.topology;
    let duty = t.duty(spec.vin, spec.vout)?;
    let il_avg = t.inductor_avg_current(duty, spec.iout);
    let ripple = spec.ripple_ratio * il_avg;
    let l = t.inductance_for_ripple(spec.vin, spec.vout, duty, ripple, spec.freq);
    let c = t.capacitance_for_ripple(
        duty,
        spec.iout,
        ripple,
        spec.v_ripple_target,
        spec.freq,
    );
    analyze(spec, l, c)
}
