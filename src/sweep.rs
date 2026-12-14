//! Design sweeps and standard-value component selection.

use crate::design::{analyze, design, Design, Spec};
use crate::losses::{estimate, LossParams};
use crate::topology::ConductionMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepParam {
    Frequency,
    Inductance,
    LoadCurrent,
    InputVoltage,
}

impl SweepParam {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "freq" | "frequency" => Ok(SweepParam::Frequency),
            "inductance" | "l" => Ok(SweepParam::Inductance),
            "iout" | "load" | "load-current" => Ok(SweepParam::LoadCurrent),
            "vin" | "input-voltage" => Ok(SweepParam::InputVoltage),
            other => Err(format!(
                "unknown sweep parameter '{other}' (expected freq, inductance, iout, or vin)"
            )),
        }
    }

    pub fn column_name(&self) -> &'static str {
        match self {
            SweepParam::Frequency => "freq_hz",
            SweepParam::Inductance => "inductance_h",
            SweepParam::LoadCurrent => "iout_a",
            SweepParam::InputVoltage => "vin_v",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SweepRow {
    pub value: f64,
    pub duty: f64,
    pub il_ripple: f64,
    pub v_ripple_total: f64,
    pub efficiency: f64,
    pub mode: ConductionMode,
}

/// Sweep one parameter around a base design. L and C stay at the base
/// design values except when inductance itself is swept; when the load or
/// input voltage changes, duty/ripples/efficiency are recomputed at the
/// same L and C (that is the point of the sweep: what the fixed hardware
/// does as conditions move). Points that are not reachable (e.g. vin
/// crossing vout for a buck) are skipped.
pub fn sweep(
    spec: &Spec,
    param: SweepParam,
    values: &[f64],
    loss_params: &LossParams,
) -> Result<Vec<SweepRow>, String> {
    let base = design(spec)?;
    let mut rows = Vec::new();
    for &value in values {
        let mut s = *spec;
        let (mut l, c) = (base.inductance, base.capacitance);
        match param {
            SweepParam::Frequency => s.freq = value,
            SweepParam::Inductance => l = value,
            SweepParam::LoadCurrent => s.iout = value,
            SweepParam::InputVoltage => s.vin = value,
        }
        if s.validate().is_err() || !(l > 0.0) {
            continue;
        }
        let d = analyze(&s, l, c)?;
        rows.push(SweepRow {
            value,
            duty: d.duty,
            il_ripple: d.il_ripple,
            v_ripple_total: d.v_ripple_total,
            efficiency: estimate(&d, loss_params).efficiency,
            mode: d.mode,
        });
    }
    if rows.is_empty() {
        return Err("sweep produced no valid points".to_string());
    }
    Ok(rows)
}

pub fn sweep_to_csv(param: SweepParam, rows: &[SweepRow]) -> String {
    let mut out = format!(
        "{},duty,il_ripple_a,v_ripple_v,efficiency,mode\n",
        param.column_name()
    );
    for r in rows {
        out.push_str(&format!(
            "{:.9},{:.6},{:.6},{:.6},{:.6},{}\n",
            r.value, r.duty, r.il_ripple, r.v_ripple_total, r.efficiency, r.mode
        ));
    }
    out
}

/// Geometric-ish spacing helper for sweep value lists.
pub fn linspace(start: f64, stop: f64, n: usize) -> Vec<f64> {
    if n <= 1 {
        return vec![start];
    }
    (0..n)
        .map(|i| start + (stop - start) * i as f64 / (n - 1) as f64)
        .collect()
}

const E12: [f64; 12] = [1.0, 1.2, 1.5, 1.8, 2.2, 2.7, 3.3, 3.9, 4.7, 5.6, 6.8, 8.2];
const E24: [f64; 24] = [
    1.0, 1.1, 1.2, 1.3, 1.5, 1.6, 1.8, 2.0, 2.2, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9, 4.3, 4.7, 5.1,
    5.6, 6.2, 6.8, 7.5, 8.2, 9.1,
];

/// Smallest E12/E24 standard value >= `value` (rounding up keeps ripple
/// at or below target). `series` must be 12 or 24.
pub fn standard_value_at_least(value: f64, series: u32) -> Result<f64, String> {
    if !(value > 0.0) {
        return Err(format!("value must be positive (got {value})"));
    }
    let mantissas: &[f64] = match series {
        12 => &E12,
        24 => &E24,
        other => return Err(format!("unsupported E series E{other} (use 12 or 24)")),
    };
    let decade = value.log10().floor();
    let scale = 10f64.powf(decade);
    let mantissa = value / scale;
    for &m in mantissas {
        if m >= mantissa * (1.0 - 1e-12) {
            return Ok(m * scale);
        }
    }
    Ok(10.0 * scale)
}

#[derive(Debug, Clone, Copy)]
pub struct SelectedDesign {
    /// Design with the exact (calculated) L and C.
    pub exact: Design,
    /// Design re-analysed with standard-value L and C.
    pub selected: Design,
}

/// Design, then snap L and C up to standard values and re-analyse so the
/// reported ripples are what the purchasable parts actually give.
pub fn select_components(spec: &Spec, series: u32) -> Result<SelectedDesign, String> {
    let exact = design(spec)?;
    let l = standard_value_at_least(exact.inductance, series)?;
    let c = standard_value_at_least(exact.capacitance, series)?;
    let selected = analyze(spec, l, c)?;
    Ok(SelectedDesign { exact, selected })
}
