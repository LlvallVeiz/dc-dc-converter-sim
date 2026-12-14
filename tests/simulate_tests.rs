//! Switched-simulation checks against the analytic steady state.

use dc_dc_converter_sim::design::{design, Spec};
use dc_dc_converter_sim::simulate::{simulate, warm_start_state, SimConfig};
use dc_dc_converter_sim::topology::{ConductionMode, Topology};

fn run(spec: &Spec, cycles: usize) -> dc_dc_converter_sim::simulate::SimResult {
    let d = design(spec).unwrap();
    let r = spec.load_resistance();
    let (i_init, v_init) =
        warm_start_state(spec.topology, spec.vin, d.duty, d.inductance, spec.freq, r);
    simulate(&SimConfig {
        topology: spec.topology,
        vin: spec.vin,
        duty: d.duty,
        inductance: d.inductance,
        capacitance: d.capacitance,
        load_resistance: r,
        freq: spec.freq,
        cycles,
        steps_per_cycle: 400,
        i_init,
        v_init,
    })
    .unwrap()
}

fn spec(topology: Topology, vin: f64, vout: f64, iout: f64) -> Spec {
    Spec {
        topology,
        vin,
        vout,
        iout,
        freq: 100_000.0,
        ripple_ratio: 0.3,
        v_ripple_target: 0.05,
        cap_esr: 0.0,
    }
}

#[test]
fn buck_sim_matches_analytic() {
    let s = spec(Topology::Buck, 24.0, 5.0, 2.0);
    let res = run(&s, 40);
    assert!((res.mean_v_out - 5.0).abs() < 0.02, "mean v {}", res.mean_v_out);
    assert!((res.mean_i_l - 2.0).abs() < 0.02, "mean i {}", res.mean_i_l);
    assert!((res.ripple_i_l - 0.6).abs() < 0.02, "ripple i {}", res.ripple_i_l);
    // Capacitive ripple target was 50 mV.
    assert!(
        (res.ripple_v_out - 0.05).abs() < 0.01,
        "ripple v {}",
        res.ripple_v_out
    );
    assert_eq!(res.mode, ConductionMode::Ccm);
    assert!(res.min_i_l > 1.6 && res.max_i_l < 2.4);
}

#[test]
fn boost_sim_matches_analytic() {
    let s = spec(Topology::Boost, 5.0, 12.0, 1.0);
    let res = run(&s, 60);
    assert!((res.mean_v_out - 12.0).abs() < 0.05, "mean v {}", res.mean_v_out);
    assert!((res.mean_i_l - 2.4).abs() < 0.03, "mean i {}", res.mean_i_l);
    assert!((res.ripple_i_l - 0.72).abs() < 0.03, "ripple i {}", res.ripple_i_l);
    assert_eq!(res.mode, ConductionMode::Ccm);
}

#[test]
fn buck_boost_sim_matches_analytic_magnitude() {
    let s = spec(Topology::BuckBoost, 12.0, 12.0, 1.0);
    let res = run(&s, 60);
    assert!((res.mean_v_out - 12.0).abs() < 0.05, "mean v {}", res.mean_v_out);
    assert!((res.mean_i_l - 2.0).abs() < 0.03, "mean i {}", res.mean_i_l);
    assert_eq!(res.mode, ConductionMode::Ccm);
}

#[test]
fn light_load_enters_dcm_and_current_clamps_at_zero() {
    // Same buck hardware (L = 65.97 uH, C = 15 uF) but R = 100 ohm
    // (50 mA at 5 V, well below the 0.3 A critical current): the diode
    // clamps iL at zero and, at fixed duty, the output voltage rises
    // above the CCM value (classic DCM gain increase).
    let s = spec(Topology::Buck, 24.0, 5.0, 2.0);
    let d = design(&s).unwrap();
    let res = simulate(&SimConfig {
        topology: Topology::Buck,
        vin: 24.0,
        duty: d.duty,
        inductance: d.inductance,
        capacitance: d.capacitance,
        load_resistance: 100.0,
        freq: 100_000.0,
        cycles: 400,
        steps_per_cycle: 400,
        i_init: 0.0,
        v_init: 5.0,
    })
    .unwrap();
    assert_eq!(res.mode, ConductionMode::Dcm);
    assert!(res.min_i_l >= 0.0, "iL went negative: {}", res.min_i_l);
    assert!(res.min_i_l < 1e-9, "iL should touch zero in DCM");
    assert!(
        res.mean_v_out > 5.0,
        "DCM output should rise above 5 V at fixed duty, got {}",
        res.mean_v_out
    );
}

#[test]
fn cold_start_buck_settles_near_target() {
    // Open-loop cold start: LC ringing decays through the load; after
    // enough cycles the mean output is close to D*Vin = 5 V.
    let s = spec(Topology::Buck, 24.0, 5.0, 2.0);
    let d = design(&s).unwrap();
    let res = simulate(&SimConfig {
        topology: Topology::Buck,
        vin: 24.0,
        duty: d.duty,
        inductance: d.inductance,
        capacitance: d.capacitance,
        load_resistance: 2.5,
        freq: 100_000.0,
        cycles: 3000,
        steps_per_cycle: 100,
        i_init: 0.0,
        v_init: 0.0,
    })
    .unwrap();
    assert!(
        (res.mean_v_out - 5.0).abs() < 0.1,
        "settled mean v {}",
        res.mean_v_out
    );
}

#[test]
fn sample_count_and_time_span() {
    let s = spec(Topology::Buck, 24.0, 5.0, 2.0);
    let res = run(&s, 10);
    let last = res.samples.last().unwrap();
    // 10 cycles at 100 kHz = 100 us.
    assert!((last.t - 100e-6).abs() < 1e-12, "t_end {}", last.t);
    assert!(res.samples.len() > 10 * 100);
}

#[test]
fn invalid_sim_config_rejected() {
    let cfg = SimConfig {
        topology: Topology::Buck,
        vin: 24.0,
        duty: 1.5,
        inductance: 66e-6,
        capacitance: 15e-6,
        load_resistance: 2.5,
        freq: 100_000.0,
        cycles: 10,
        steps_per_cycle: 100,
        i_init: 0.0,
        v_init: 0.0,
    };
    assert!(simulate(&cfg).is_err());
}
