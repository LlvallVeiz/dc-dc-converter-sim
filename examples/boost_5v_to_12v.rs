//! Worked example: 5 V -> 12 V / 1 A boost at 100 kHz (USB to 12 V rail),
//! diode vs synchronous rectifier efficiency.
//! Run: cargo run --release --example boost_5v_to_12v

use dc_dc_converter_sim::cli::format_design;
use dc_dc_converter_sim::design::{design, Spec};
use dc_dc_converter_sim::losses::{estimate, LossParams};
use dc_dc_converter_sim::topology::Topology;

fn main() {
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
    let d = design(&spec).expect("valid boost spec");
    print!("{}", format_design(&d, &LossParams::default()));
    let sync = estimate(
        &d,
        &LossParams {
            synchronous: true,
            ..LossParams::default()
        },
    );
    println!(
        "with synchronous rectifier: efficiency {:.2}% (rectifier loss {:.3} W)",
        sync.efficiency * 100.0,
        sync.rectifier_conduction
    );
}
