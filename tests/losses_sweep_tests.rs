//! Loss-model, sweep, standard-value, and CLI checks.

use dc_dc_converter_sim::cli;
use dc_dc_converter_sim::design::{design, Spec};
use dc_dc_converter_sim::losses::{estimate, LossParams};
use dc_dc_converter_sim::sweep::{
    linspace, select_components, standard_value_at_least, sweep, SweepParam,
};
use dc_dc_converter_sim::topology::Topology;

fn buck_spec() -> Spec {
    Spec {
        topology: Topology::Buck,
        vin: 24.0,
        vout: 5.0,
        iout: 2.0,
        freq: 100_000.0,
        ripple_ratio: 0.3,
        v_ripple_target: 0.05,
        cap_esr: 0.01,
    }
}

#[test]
fn buck_loss_breakdown_hand_computed() {
    // Default params: Rds 20 mOhm, Vf 0.45 V, Rd 10 mOhm, DCR 30 mOhm,
    // ESR 10 mOhm, tr+tf 50 ns. Design: D=0.20833, IL=2 A, dIL=0.6 A.
    // ILrms^2 = 4 + 0.36/12 = 4.03
    // switch cond  = D*4.03*0.02            = 0.01679 W
    // diode        = 0.45*1.58333 + (1-D)*4.03*0.01 = 0.71250+0.03190 = 0.74440 W
    // inductor     = 4.03*0.03              = 0.12090 W
    // capacitor    = (0.6/sqrt12)^2*0.01    = 0.00030 W
    // switching    = 0.5*24*2*50ns*100k     = 0.12000 W
    // total ~= 1.0024 W, Pout = 10 W, eff = 10/11.0024 = 90.89%
    let d = design(&buck_spec()).unwrap();
    let loss = estimate(&d, &LossParams::default());
    assert!((loss.switch_conduction - 0.01679).abs() < 1e-4, "{}", loss.switch_conduction);
    assert!((loss.rectifier_conduction - 0.74440).abs() < 1e-4, "{}", loss.rectifier_conduction);
    assert!((loss.inductor - 0.12090).abs() < 1e-4, "{}", loss.inductor);
    assert!((loss.capacitor - 0.00030).abs() < 1e-5, "{}", loss.capacitor);
    assert!((loss.switching - 0.12).abs() < 1e-9, "{}", loss.switching);
    assert!((loss.total - 1.0024).abs() < 1e-3, "{}", loss.total);
    assert!((loss.efficiency - 0.9089).abs() < 1e-3, "{}", loss.efficiency);
    assert!((loss.input_power - (loss.output_power + loss.total)).abs() < 1e-12);
}

#[test]
fn synchronous_rectifier_beats_diode_at_low_vout() {
    let d = design(&buck_spec()).unwrap();
    let diode = estimate(&d, &LossParams::default());
    let sync = estimate(
        &d,
        &LossParams {
            synchronous: true,
            ..LossParams::default()
        },
    );
    // Sync rectifier: (1-D)*4.03*0.02 = 0.0638 W vs diode 0.7444 W.
    assert!((sync.rectifier_conduction - 0.0638).abs() < 1e-3);
    assert!(sync.efficiency > diode.efficiency);
    assert!(sync.efficiency > 0.96, "sync eff {}", sync.efficiency);
}

#[test]
fn switching_loss_scales_with_frequency() {
    let mut spec = buck_spec();
    let d1 = design(&spec).unwrap();
    spec.freq *= 2.0;
    let d2 = design(&spec).unwrap();
    let l1 = estimate(&d1, &LossParams::default());
    let l2 = estimate(&d2, &LossParams::default());
    assert!((l2.switching - 2.0 * l1.switching).abs() < 1e-12);
}

#[test]
fn load_sweep_shows_dcm_at_light_load_and_peak_efficiency() {
    let rows = sweep(
        &buck_spec(),
        SweepParam::LoadCurrent,
        &linspace(0.1, 3.0, 30),
        &LossParams::default(),
    )
    .unwrap();
    assert_eq!(rows.len(), 30);
    // Critical iout is 0.3 A: first point (0.1 A) is DCM, last is CCM.
    assert_eq!(rows.first().unwrap().mode.to_string(), "DCM");
    assert_eq!(rows.last().unwrap().mode.to_string(), "CCM");
    // The loss model has no fixed (quiescent/gate-drive/core) terms, so
    // efficiency stays in a narrow band instead of collapsing at light
    // load the way a real converter's does — a documented limitation.
    let eff_max = rows.iter().map(|r| r.efficiency).fold(0.0, f64::max);
    let eff_min = rows.iter().map(|r| r.efficiency).fold(1.0, f64::min);
    assert!(eff_min > 0.85 && eff_max < 0.95, "band {eff_min}..{eff_max}");
}

#[test]
fn frequency_sweep_reduces_ripple() {
    let rows = sweep(
        &buck_spec(),
        SweepParam::Frequency,
        &[50_000.0, 100_000.0, 200_000.0],
        &LossParams::default(),
    )
    .unwrap();
    assert!(rows[0].il_ripple > rows[1].il_ripple);
    assert!(rows[1].il_ripple > rows[2].il_ripple);
    // Ripple halves when frequency doubles (same L).
    assert!((rows[0].il_ripple - 2.0 * rows[1].il_ripple).abs() < 1e-9);
}

#[test]
fn vin_sweep_duty_falls_as_vin_rises_for_buck() {
    let rows = sweep(
        &buck_spec(),
        SweepParam::InputVoltage,
        &[12.0, 24.0, 36.0],
        &LossParams::default(),
    )
    .unwrap();
    assert!((rows[0].duty - 5.0 / 12.0).abs() < 1e-9);
    assert!((rows[2].duty - 5.0 / 36.0).abs() < 1e-9);
    assert!(rows[0].duty > rows[1].duty && rows[1].duty > rows[2].duty);
}

#[test]
fn standard_values_round_up() {
    // 65.97 uH -> E24 68 uH, E12 68 uH; 15 uF is already E24.
    assert!((standard_value_at_least(65.97e-6, 24).unwrap() - 68e-6).abs() < 1e-12);
    assert!((standard_value_at_least(65.97e-6, 12).unwrap() - 68e-6).abs() < 1e-12);
    assert!((standard_value_at_least(15e-6, 24).unwrap() - 15e-6).abs() < 1e-15);
    assert!((standard_value_at_least(40.51e-6, 24).unwrap() - 43e-6).abs() < 1e-12);
    assert!((standard_value_at_least(9.9e-6, 24).unwrap() - 10e-6).abs() < 1e-15);
    assert!(standard_value_at_least(1e-6, 96).is_err());
    assert!(standard_value_at_least(0.0, 24).is_err());
}

#[test]
fn select_components_keeps_ripple_at_or_below_target() {
    let sel = select_components(&buck_spec(), 24).unwrap();
    assert!((sel.selected.inductance - 68e-6).abs() < 1e-12);
    assert!((sel.selected.capacitance - 15e-6).abs() < 1e-15);
    // Bigger L than exact -> ripple below the 0.6 A target:
    // dIL = 19*0.20833/(68e-6*100k) = 3.9583/6.8 = 0.5821 A.
    assert!((sel.selected.il_ripple - 0.5821).abs() < 1e-3);
    assert!(sel.selected.il_ripple <= sel.exact.il_ripple);
}

#[test]
fn cli_design_buck_default() {
    let out = cli::run(&["design".to_string()]).unwrap();
    assert!(out.contains("buck converter: 24.00 V -> 5.00 V"), "{out}");
    assert!(out.contains("duty cycle D          : 0.2083"), "{out}");
    assert!(out.contains("65.97 uH"), "{out}");
    assert!(out.contains("efficiency"), "{out}");
}

#[test]
fn cli_boost_and_compare_and_errors() {
    let args: Vec<String> = ["design", "--topology", "boost", "--vin", "5", "--vout", "12", "--iout", "1", "--v-ripple", "0.12"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let out = cli::run(&args).unwrap();
    assert!(out.contains("0.5833"), "{out}");
    assert!(out.contains("40.51 uH"), "{out}");

    let out = cli::run(&["compare".to_string()]).unwrap();
    assert!(out.contains("buck converter"), "{out}");
    assert!(out.contains("boost: not applicable"), "{out}");
    assert!(out.contains("buck-boost converter"), "{out}");

    assert!(cli::run(&["frobnicate".to_string()]).is_err());
    assert!(cli::run(&["design".into(), "--topology".into(), "flyback".into()]).is_err());
    assert!(cli::run(&["design".into(), "--vin".into(), "abc".into()]).is_err());
}

#[test]
fn cli_simulate_csv_and_sweep_csv() {
    let args: Vec<String> = ["simulate", "--cycles", "3", "--csv"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let out = cli::run(&args).unwrap();
    assert!(out.starts_with("t_s,i_l_a,v_out_v,switch_on\n"), "{out:.80}");
    assert!(out.lines().count() > 100);

    let args: Vec<String> = ["sweep", "--param", "iout", "--from", "0.5", "--to", "2.5", "--points", "5"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let out = cli::run(&args).unwrap();
    assert!(out.starts_with("iout_a,duty,il_ripple_a"), "{out:.80}");
    assert_eq!(out.lines().count(), 6); // header + 5 rows
}
