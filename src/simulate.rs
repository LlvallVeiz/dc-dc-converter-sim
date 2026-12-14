//! Switched time-domain simulation.
//!
//! State: inductor current `i_l` and output capacitor voltage `v_out`
//! (magnitude for the inverting buck-boost). The switch state is piecewise
//! constant, so each on/off segment is integrated separately with classic
//! RK4 — the duty cycle is therefore represented exactly instead of being
//! quantised to a fixed time grid. The diode is ideal: during the off-time
//! the inductor current is clamped at zero, which reproduces DCM naturally.
//!
//! Segment equations (R = load resistance):
//! * buck on:        di/dt = (Vin - v)/L,  dv/dt = (i - v/R)/C
//! * buck off:       di/dt = -v/L,         dv/dt = (i - v/R)/C
//! * boost on:       di/dt = Vin/L,        dv/dt = -v/(R C)
//! * boost off:      di/dt = (Vin - v)/L,  dv/dt = (i - v/R)/C
//! * buck-boost on:  di/dt = Vin/L,        dv/dt = -v/(R C)
//! * buck-boost off: di/dt = -v/L,         dv/dt = (i - v/R)/C

use crate::topology::{conduction_mode, ConductionMode, Topology};

#[derive(Debug, Clone, Copy)]
pub struct SimConfig {
    pub topology: Topology,
    pub vin: f64,
    pub duty: f64,
    pub inductance: f64,
    pub capacitance: f64,
    pub load_resistance: f64,
    pub freq: f64,
    pub cycles: usize,
    /// Approximate RK4 steps per switching period (split between the
    /// on- and off-segments in proportion to the duty cycle).
    pub steps_per_cycle: usize,
    pub i_init: f64,
    pub v_init: f64,
}

impl SimConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.vin > 0.0) {
            return Err(format!("vin must be positive (got {})", self.vin));
        }
        if !(self.duty > 0.0 && self.duty < 1.0) {
            return Err(format!("duty must be in (0, 1) (got {})", self.duty));
        }
        for (name, v) in [
            ("inductance", self.inductance),
            ("capacitance", self.capacitance),
            ("load_resistance", self.load_resistance),
            ("freq", self.freq),
        ] {
            if !(v > 0.0) {
                return Err(format!("{name} must be positive (got {v})"));
            }
        }
        if self.cycles == 0 {
            return Err("cycles must be >= 1".to_string());
        }
        if self.steps_per_cycle < 4 {
            return Err("steps_per_cycle must be >= 4".to_string());
        }
        Ok(())
    }
}

/// Initial state at (approximately) the CCM steady state, so a short run
/// shows clean periodic waveforms instead of the startup transient.
/// Returns (i_init, v_init) at the start of the switch on-time, i.e. the
/// inductor-current valley.
pub fn warm_start_state(
    topology: Topology,
    vin: f64,
    duty: f64,
    inductance: f64,
    freq: f64,
    load_resistance: f64,
) -> (f64, f64) {
    let vout = topology.gain(duty) * vin;
    let iout = vout / load_resistance;
    let il_avg = topology.inductor_avg_current(duty, iout);
    let ripple = topology.inductor_ripple(vin, vout, duty, inductance, freq);
    let i_valley = (il_avg - ripple / 2.0).max(0.0);
    (i_valley, vout)
}

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub t: f64,
    pub i_l: f64,
    pub v_out: f64,
    pub switch_on: bool,
}

#[derive(Debug, Clone)]
pub struct SimResult {
    pub samples: Vec<Sample>,
    /// Statistics over the final switching cycle.
    pub mean_v_out: f64,
    pub ripple_v_out: f64,
    pub mean_i_l: f64,
    pub ripple_i_l: f64,
    pub min_i_l: f64,
    pub max_i_l: f64,
    pub mode: ConductionMode,
}

fn derivatives(cfg: &SimConfig, switch_on: bool, i: f64, v: f64) -> (f64, f64) {
    let (l, c, r, vin) = (
        cfg.inductance,
        cfg.capacitance,
        cfg.load_resistance,
        cfg.vin,
    );
    let (di, dv) = match (cfg.topology, switch_on) {
        (Topology::Buck, true) => ((vin - v) / l, (i - v / r) / c),
        (Topology::Buck, false) => (-v / l, (i - v / r) / c),
        (Topology::Boost, true) => (vin / l, -v / (r * c)),
        (Topology::Boost, false) => ((vin - v) / l, (i - v / r) / c),
        (Topology::BuckBoost, true) => (vin / l, -v / (r * c)),
        (Topology::BuckBoost, false) => (-v / l, (i - v / r) / c),
    };
    // Ideal diode: during the off-time the inductor current cannot go
    // negative. In DCM it sits at zero until the next on-time.
    if !switch_on && i <= 0.0 && di < 0.0 {
        (0.0, dv)
    } else {
        (di, dv)
    }
}

fn rk4_step(cfg: &SimConfig, switch_on: bool, i: f64, v: f64, dt: f64) -> (f64, f64) {
    let (k1i, k1v) = derivatives(cfg, switch_on, i, v);
    let (k2i, k2v) = derivatives(cfg, switch_on, i + 0.5 * dt * k1i, v + 0.5 * dt * k1v);
    let (k3i, k3v) = derivatives(cfg, switch_on, i + 0.5 * dt * k2i, v + 0.5 * dt * k2v);
    let (k4i, k4v) = derivatives(cfg, switch_on, i + dt * k3i, v + dt * k3v);
    let i_next = i + dt / 6.0 * (k1i + 2.0 * k2i + 2.0 * k3i + k4i);
    let v_next = v + dt / 6.0 * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
    // Clamp the DCM zero-current interval.
    let i_next = if !switch_on && i_next < 0.0 {
        0.0
    } else {
        i_next
    };
    (i_next, v_next)
}

pub fn simulate(cfg: &SimConfig) -> Result<SimResult, String> {
    cfg.validate()?;
    let period = 1.0 / cfg.freq;
    let n_on = ((cfg.steps_per_cycle as f64 * cfg.duty).round() as usize).max(2);
    let n_off = ((cfg.steps_per_cycle as f64 * (1.0 - cfg.duty)).round() as usize).max(2);
    let dt_on = cfg.duty * period / n_on as f64;
    let dt_off = (1.0 - cfg.duty) * period / n_off as f64;

    let mut samples = Vec::with_capacity(cfg.cycles * (n_on + n_off) + 1);
    let (mut i, mut v, mut t) = (cfg.i_init, cfg.v_init, 0.0);
    samples.push(Sample {
        t,
        i_l: i,
        v_out: v,
        switch_on: true,
    });
    for _ in 0..cfg.cycles {
        for _ in 0..n_on {
            (i, v) = rk4_step(cfg, true, i, v, dt_on);
            t += dt_on;
            samples.push(Sample {
                t,
                i_l: i,
                v_out: v,
                switch_on: true,
            });
        }
        for _ in 0..n_off {
            (i, v) = rk4_step(cfg, false, i, v, dt_off);
            t += dt_off;
            samples.push(Sample {
                t,
                i_l: i,
                v_out: v,
                switch_on: false,
            });
        }
    }

    // Statistics over the final cycle (time-weighted by sample spacing is
    // unnecessary: on/off steps differ slightly, so weight by dt).
    let t_start = (cfg.cycles - 1) as f64 * period;
    let last: Vec<&Sample> = samples.iter().filter(|s| s.t >= t_start - 1e-15).collect();
    let (mut w_sum, mut v_sum, mut i_sum) = (0.0, 0.0, 0.0);
    let (mut v_min, mut v_max, mut i_min, mut i_max) =
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for w in last.windows(2) {
        let dt = w[1].t - w[0].t;
        w_sum += dt;
        v_sum += 0.5 * (w[0].v_out + w[1].v_out) * dt;
        i_sum += 0.5 * (w[0].i_l + w[1].i_l) * dt;
    }
    for s in &last {
        v_min = v_min.min(s.v_out);
        v_max = v_max.max(s.v_out);
        i_min = i_min.min(s.i_l);
        i_max = i_max.max(s.i_l);
    }
    let mean_i = i_sum / w_sum;
    Ok(SimResult {
        samples,
        mean_v_out: v_sum / w_sum,
        ripple_v_out: v_max - v_min,
        mean_i_l: mean_i,
        ripple_i_l: i_max - i_min,
        min_i_l: i_min,
        max_i_l: i_max,
        mode: conduction_mode(mean_i, i_max - i_min),
    })
}

/// Render samples as CSV (`t_s,i_l_a,v_out_v,switch_on`).
pub fn samples_to_csv(samples: &[Sample]) -> String {
    let mut out = String::from("t_s,i_l_a,v_out_v,switch_on\n");
    for s in samples {
        out.push_str(&format!(
            "{:.9},{:.6},{:.6},{}\n",
            s.t,
            s.i_l,
            s.v_out,
            if s.switch_on { 1 } else { 0 }
        ));
    }
    out
}
