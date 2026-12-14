//! Hand-computed steady-state checks. Every expected value below was
//! worked out from the textbook equations (see docs/RESEARCH.md), not
//! copied from the program output.

use dc_dc_converter_sim::design::{analyze, design, Spec};
use dc_dc_converter_sim::topology::{conduction_mode, ConductionMode, Topology};

fn approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected} +/- {tol}, got {actual}"
    );
}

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
fn buck_duty_24_to_5() {
    // D = 5/24 = 0.208333...
    approx(Topology::Buck.duty(24.0, 5.0).unwrap(), 0.208_333_3, 1e-6);
}

#[test]
fn boost_duty_5_to_12() {
    // D = 1 - 5/12 = 0.583333...
    approx(Topology::Boost.duty(5.0, 12.0).unwrap(), 0.583_333_3, 1e-6);
}

#[test]
fn buck_boost_duty_12_to_12() {
    // D = 12/(12+12) = 0.5
    approx(Topology::BuckBoost.duty(12.0, 12.0).unwrap(), 0.5, 1e-12);
    // 12 -> 15 magnitude: D = 15/27 = 0.5556
    approx(Topology::BuckBoost.duty(12.0, 15.0).unwrap(), 15.0 / 27.0, 1e-12);
}

#[test]
fn gain_inverts_duty() {
    for (t, vin, vout) in [
        (Topology::Buck, 24.0, 5.0),
        (Topology::Boost, 5.0, 12.0),
        (Topology::BuckBoost, 9.0, 12.0),
    ] {
        let d = t.duty(vin, vout).unwrap();
        approx(t.gain(d) * vin, vout, 1e-9);
    }
}

#[test]
fn invalid_conversion_ratios_are_rejected() {
    assert!(Topology::Buck.duty(5.0, 12.0).is_err());
    assert!(Topology::Boost.duty(12.0, 5.0).is_err());
    assert!(Topology::Buck.duty(-24.0, 5.0).is_err());
    assert!(Topology::BuckBoost.duty(12.0, 0.0).is_err());
}

#[test]
fn buck_design_24_to_5_2a_100khz() {
    // ILavg = 2 A, ripple target 30% -> dIL = 0.6 A
    // L = (24-5)*0.20833/(0.6*100k) = 65.97 uH
    // C = 0.6/(8*100k*0.05) = 15 uF
    // Lcrit = (1-D)*R/(2f) = 0.79167*2.5/200k = 9.896 uH
    let d = design(&buck_spec()).unwrap();
    approx(d.duty, 5.0 / 24.0, 1e-12);
    approx(d.il_avg, 2.0, 1e-12);
    approx(d.il_ripple, 0.6, 1e-9);
    approx(d.inductance, 65.972e-6, 0.01e-6);
    approx(d.capacitance, 15e-6, 0.01e-6);
    approx(d.critical_inductance, 9.896e-6, 0.01e-6);
    approx(d.il_peak, 2.3, 1e-9);
    approx(d.il_valley, 1.7, 1e-9);
    assert_eq!(d.mode, ConductionMode::Ccm);
    approx(d.switch_voltage, 24.0, 1e-12);
    approx(d.diode_avg_current, (1.0 - 5.0 / 24.0) * 2.0, 1e-9);
    approx(d.critical_iout, 0.3, 1e-9);
    // ESR ripple estimate: dIL * ESR = 0.6 * 0.01 = 6 mV
    approx(d.v_ripple_esr, 0.006, 1e-9);
    approx(d.v_ripple_cap, 0.05, 1e-9);
}

#[test]
fn boost_design_5_to_12_1a_100khz() {
    // D = 0.58333, ILavg = 1/(1-D) = 2.4 A, dIL = 0.72 A
    // L = Vin*D/(dIL*f) = 5*0.58333/(0.72*100k) = 40.51 uH
    // C for 0.12 V ripple = Iout*D/(f*dV) = 0.58333/(100k*0.12) = 48.61 uF
    // Lcrit = D(1-D)^2 R/(2f) = 0.58333*0.17361*12/200k = 6.076 uH
    let spec = Spec {
        topology: Topology::Boost,
        vin: 5.0,
        vout: 12.0,
        iout: 1.0,
        freq: 100_000.0,
        ripple_ratio: 0.3,
        v_ripple_target: 0.12,
        cap_esr: 0.01,
    };
    let d = design(&spec).unwrap();
    approx(d.il_avg, 2.4, 1e-9);
    approx(d.il_ripple, 0.72, 1e-9);
    approx(d.inductance, 40.509e-6, 0.01e-6);
    approx(d.capacitance, 48.611e-6, 0.01e-6);
    approx(d.critical_inductance, 6.076e-6, 0.01e-6);
    approx(d.switch_voltage, 12.0, 1e-12);
    approx(d.diode_avg_current, 1.0, 1e-12);
    approx(d.input_avg_current, 2.4, 1e-9);
    // Critical iout = (1-D)*dIL/2 = 0.41667*0.36 = 0.15 A
    approx(d.critical_iout, 0.15, 1e-9);
}

#[test]
fn buck_boost_design_12_to_12_1a() {
    // D = 0.5, ILavg = 2 A, dIL = 0.6 A, L = 12*0.5/(0.6*100k) = 100 uH
    // C = 1*0.5/(100k*0.12) = 41.67 uF, switch stress = 24 V
    // Lcrit = (1-D)^2 R/(2f) = 0.25*12/200k = 15 uH
    let spec = Spec {
        topology: Topology::BuckBoost,
        vin: 12.0,
        vout: 12.0,
        iout: 1.0,
        freq: 100_000.0,
        ripple_ratio: 0.3,
        v_ripple_target: 0.12,
        cap_esr: 0.01,
    };
    let d = design(&spec).unwrap();
    approx(d.inductance, 100e-6, 0.01e-6);
    approx(d.capacitance, 41.667e-6, 0.01e-6);
    approx(d.critical_inductance, 15e-6, 0.01e-6);
    approx(d.switch_voltage, 24.0, 1e-12);
}

#[test]
fn ripple_scales_inversely_with_l_and_f() {
    let spec = buck_spec();
    let base = design(&spec).unwrap();
    let double_l = analyze(&spec, base.inductance * 2.0, base.capacitance).unwrap();
    approx(double_l.il_ripple, base.il_ripple / 2.0, 1e-9);
    let mut faster = spec;
    faster.freq *= 2.0;
    let double_f = analyze(&faster, base.inductance, base.capacitance).unwrap();
    approx(double_f.il_ripple, base.il_ripple / 2.0, 1e-9);
}

#[test]
fn dcm_below_critical_inductance() {
    // Buck with L = 5 uH < Lcrit 9.9 uH: dIL = 19*0.20833/(5e-6*100k)
    // = 3.9583/0.5 = 7.917 A > 2*ILavg -> DCM.
    let d = analyze(&buck_spec(), 5e-6, 15e-6).unwrap();
    approx(d.il_ripple, 7.9167, 1e-3);
    assert_eq!(d.mode, ConductionMode::Dcm);
    assert!(d.inductance < d.critical_inductance);
}

#[test]
fn conduction_mode_boundary() {
    assert_eq!(conduction_mode(2.0, 0.6), ConductionMode::Ccm);
    assert_eq!(conduction_mode(0.3, 0.6), ConductionMode::Boundary);
    assert_eq!(conduction_mode(0.1, 0.6), ConductionMode::Dcm);
}

#[test]
fn dcm_gain_reduces_to_ccm_at_boundary() {
    for t in [Topology::Buck, Topology::Boost, Topology::BuckBoost] {
        for duty in [0.2, 0.5, 0.8] {
            let kcrit = t.k_crit(duty);
            approx(t.dcm_gain(duty, kcrit), t.gain(duty), 1e-9);
        }
    }
}

#[test]
fn dcm_gain_known_values() {
    // Buck-boost DCM: M = D/sqrt(K); D=0.5, K=0.01 -> M=5.
    approx(Topology::BuckBoost.dcm_gain(0.5, 0.01), 5.0, 1e-9);
    // Boost DCM gain exceeds CCM gain at light load (K small).
    assert!(Topology::Boost.dcm_gain(0.5, 0.01) > Topology::Boost.gain(0.5));
    // Buck DCM gain also rises above D at light load.
    assert!(Topology::Buck.dcm_gain(0.5, 0.01) > 0.5);
}

#[test]
fn power_balance_ideal() {
    // Ideal converter: Vin * Iin_avg = Vout * Iout.
    for spec in [
        buck_spec(),
        Spec {
            topology: Topology::Boost,
            vin: 5.0,
            vout: 12.0,
            iout: 1.0,
            freq: 100_000.0,
            ripple_ratio: 0.3,
            v_ripple_target: 0.12,
            cap_esr: 0.0,
        },
    ] {
        let d = design(&spec).unwrap();
        approx(spec.vin * d.input_avg_current, spec.vout * spec.iout, 1e-9);
    }
}

#[test]
fn spec_validation() {
    let mut spec = buck_spec();
    spec.iout = 0.0;
    assert!(design(&spec).is_err());
    spec = buck_spec();
    spec.ripple_ratio = 2.5;
    assert!(design(&spec).is_err());
    spec = buck_spec();
    spec.freq = -1.0;
    assert!(design(&spec).is_err());
    assert!(analyze(&buck_spec(), 0.0, 15e-6).is_err());
    assert!(analyze(&buck_spec(), 66e-6, -1e-6).is_err());
}
