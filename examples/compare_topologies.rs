//! Compare all three topologies for a 12 V -> 5 V / 1 A conversion and
//! print a compact table. Buck-boost is included to show the stress
//! penalty of using it where a plain buck suffices.
//! Run: cargo run --release --example compare_topologies

use dc_dc_converter_sim::design::{design, Spec};
use dc_dc_converter_sim::format::eng;
use dc_dc_converter_sim::losses::{estimate, LossParams};
use dc_dc_converter_sim::topology::Topology;

fn main() {
    println!("12 V -> 5 V / 1 A at 100 kHz, ripple ratio 0.3, v-ripple target 50 mV");
    println!(
        "{:<12} {:>7} {:>11} {:>11} {:>10} {:>10} {:>9}",
        "topology", "duty", "L", "C", "IL avg", "V stress", "eff."
    );
    for topology in [Topology::Buck, Topology::Boost, Topology::BuckBoost] {
        let spec = Spec {
            topology,
            vin: 12.0,
            vout: 5.0,
            iout: 1.0,
            freq: 100_000.0,
            ripple_ratio: 0.3,
            v_ripple_target: 0.05,
            cap_esr: 0.01,
        };
        match design(&spec) {
            Ok(d) => {
                let eff = estimate(&d, &LossParams::default()).efficiency;
                println!(
                    "{:<12} {:>7.4} {:>11} {:>11} {:>8.3} A {:>8.1} V {:>8.2}%",
                    topology.name(),
                    d.duty,
                    eng(d.inductance, "H"),
                    eng(d.capacitance, "F"),
                    d.il_avg,
                    d.switch_voltage,
                    eff * 100.0
                );
            }
            Err(e) => println!("{:<12} not applicable: {e}", topology.name()),
        }
    }
}
