//! Worked example: 24 V -> 5 V / 2 A buck at 100 kHz, including the
//! switched-simulation cross-check and E24 component selection.
//! Run: cargo run --release --example buck_24v_to_5v

use dc_dc_converter_sim::cli::format_design;
use dc_dc_converter_sim::design::{design, Spec};
use dc_dc_converter_sim::losses::LossParams;
use dc_dc_converter_sim::simulate::{simulate, warm_start_state, SimConfig};
use dc_dc_converter_sim::sweep::select_components;
use dc_dc_converter_sim::topology::Topology;

fn main() {
    let spec = Spec {
        topology: Topology::Buck,
        vin: 24.0,
        vout: 5.0,
        iout: 2.0,
        freq: 100_000.0,
        ripple_ratio: 0.3,
        v_ripple_target: 0.05,
        cap_esr: 0.01,
    };
    let d = design(&spec).expect("valid buck spec");
    print!("{}", format_design(&d, &LossParams::default()));

    let sel = select_components(&spec, 24).expect("E24 selection");
    println!(
        "E24 selection: L {:.0} uH, C {:.0} uF -> ripple {:.3} A pp",
        sel.selected.inductance * 1e6,
        sel.selected.capacitance * 1e6,
        sel.selected.il_ripple
    );

    let r = spec.load_resistance();
    let (i_init, v_init) =
        warm_start_state(spec.topology, spec.vin, d.duty, d.inductance, spec.freq, r);
    let res = simulate(&SimConfig {
        topology: spec.topology,
        vin: spec.vin,
        duty: d.duty,
        inductance: d.inductance,
        capacitance: d.capacitance,
        load_resistance: r,
        freq: spec.freq,
        cycles: 60,
        steps_per_cycle: 400,
        i_init,
        v_init,
    })
    .expect("simulation");
    println!(
        "switched sim (final cycle): mean vout {:.4} V, ripple {:.1} mV pp, \
         mean iL {:.4} A, ripple {:.4} A pp, mode {}",
        res.mean_v_out,
        res.ripple_v_out * 1e3,
        res.mean_i_l,
        res.ripple_i_l,
        res.mode
    );
}
