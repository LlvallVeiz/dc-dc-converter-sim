//! Command-line interface: `design`, `simulate`, `sweep`, `select`,
//! `compare`. Hand-rolled flag parsing, std only.

use crate::design::{analyze, design, Design, Spec};
use crate::format::eng;
use crate::losses::{estimate, LossParams};
use crate::simulate::{samples_to_csv, simulate, warm_start_state, SimConfig};
use crate::sweep::{linspace, select_components, sweep, sweep_to_csv, SweepParam};
use crate::topology::Topology;
use std::collections::HashMap;
use std::str::FromStr;

pub const USAGE: &str = "\
dc-dc-converter-sim — buck / boost / buck-boost design + switched simulation

USAGE:
  dc-dc-converter-sim <command> [flags]

COMMANDS:
  design     Size L and C from ripple targets; report stresses + efficiency
  simulate   Switched RK4 time-domain run; summary, or CSV with --csv
  sweep      Sweep freq|inductance|iout|vin around the base design (CSV)
  select     Snap L and C to E12/E24 standard values and re-analyse
  compare    Design all reachable topologies for the same spec

COMMON FLAGS (defaults in brackets):
  --topology buck|boost|buck-boost   [buck]
  --vin <V>                          [24]
  --vout <V>  (magnitude)            [5]
  --iout <A>                         [2]
  --freq <Hz>                        [100000]
  --ripple-ratio <frac of ILavg>     [0.3]
  --v-ripple <V peak-to-peak>        [0.05]
  --cap-esr <ohm>                    [0.01]
  --inductance <H>  use this L instead of designing it
  --capacitance <F> use this C instead of designing it
  --sync            synchronous rectifier instead of a diode

SIMULATE FLAGS:
  --cycles <n> [60]   --steps-per-cycle <n> [200]
  --cold-start        start from i=0, v=0 instead of the CCM steady state
  --csv               print the waveform CSV instead of the summary

SWEEP FLAGS:
  --param freq|inductance|iout|vin [iout]
  --from <x> --to <x> --points <n> [21]

SELECT FLAGS:
  --series 12|24 [24]
";

struct Flags {
    map: HashMap<String, String>,
    switches: Vec<String>,
}

impl Flags {
    fn parse(args: &[String]) -> Result<Flags, String> {
        let mut map = HashMap::new();
        let mut switches = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            if let Some(name) = arg.strip_prefix("--") {
                if matches!(name, "sync" | "csv" | "cold-start" | "help") {
                    switches.push(name.to_string());
                } else if let Some((k, v)) = name.split_once('=') {
                    map.insert(k.to_string(), v.to_string());
                } else {
                    let value = args
                        .get(i + 1)
                        .ok_or_else(|| format!("flag --{name} needs a value"))?;
                    map.insert(name.to_string(), value.clone());
                    i += 1;
                }
            } else {
                return Err(format!("unexpected argument '{arg}' (flags start with --)"));
            }
            i += 1;
        }
        Ok(Flags { map, switches })
    }

    fn get_f64(&self, name: &str, default: f64) -> Result<f64, String> {
        match self.map.get(name) {
            Some(v) => v
                .parse::<f64>()
                .map_err(|_| format!("--{name} expects a number, got '{v}'")),
            None => Ok(default),
        }
    }

    fn get_usize(&self, name: &str, default: usize) -> Result<usize, String> {
        match self.map.get(name) {
            Some(v) => v
                .parse::<usize>()
                .map_err(|_| format!("--{name} expects an integer, got '{v}'")),
            None => Ok(default),
        }
    }

    fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }
}

fn spec_from(flags: &Flags) -> Result<Spec, String> {
    let topology = match flags.map.get("topology") {
        Some(s) => Topology::from_str(s)?,
        None => Topology::Buck,
    };
    Ok(Spec {
        topology,
        vin: flags.get_f64("vin", 24.0)?,
        vout: flags.get_f64("vout", 5.0)?,
        iout: flags.get_f64("iout", 2.0)?,
        freq: flags.get_f64("freq", 100_000.0)?,
        ripple_ratio: flags.get_f64("ripple-ratio", 0.3)?,
        v_ripple_target: flags.get_f64("v-ripple", 0.05)?,
        cap_esr: flags.get_f64("cap-esr", 0.01)?,
    })
}

fn loss_params(flags: &Flags) -> LossParams {
    let mut p = LossParams::default();
    p.synchronous = flags.has("sync");
    p
}

/// Design from targets, honouring explicit --inductance/--capacitance.
fn resolve_design(flags: &Flags, spec: &Spec) -> Result<Design, String> {
    let base = design(spec)?;
    let l = flags.get_f64("inductance", base.inductance)?;
    let c = flags.get_f64("capacitance", base.capacitance)?;
    if flags.map.contains_key("inductance") || flags.map.contains_key("capacitance") {
        analyze(spec, l, c)
    } else {
        Ok(base)
    }
}

pub fn format_design(d: &Design, params: &LossParams) -> String {
    let loss = estimate(d, params);
    let sign_note = if d.topology.inverts() {
        " (inverting: real output is negative)"
    } else {
        ""
    };
    format!(
        "{topology} converter: {vin:.2} V -> {vout:.2} V{sign_note} at {iout:.2} A, {freq}\n\
         duty cycle D          : {duty:.4}\n\
         inductance L          : {l}\n\
         capacitance C         : {c}\n\
         inductor current      : avg {il_avg:.3} A, ripple {il_ripple:.3} A pp, peak {il_peak:.3} A, valley {il_valley:.3} A, rms {il_rms:.3} A\n\
         output ripple         : {v_ripple} pp total ({v_cap} capacitive + {v_esr} ESR est.)\n\
         conduction mode       : {mode} (Lcrit {lcrit}, critical iout {icrit:.3} A)\n\
         switch stress         : {vstress:.2} V blocking, peak {ipeak:.3} A, rms {irms:.3} A\n\
         rectifier             : avg {diode_avg:.3} A, rms {diode_rms:.3} A\n\
         capacitor rms current : {cap_rms:.3} A\n\
         input avg current     : {iin:.3} A\n\
         losses                : switch cond {p_sw:.3} W, rectifier {p_rect:.3} W, inductor {p_l:.3} W, capacitor {p_c:.4} W, switching {p_swx:.3} W, total {p_tot:.3} W\n\
         efficiency            : {eff:.2}%  (Pout {pout:.2} W, Pin {pin:.2} W)\n",
        topology = d.topology,
        vin = d.vin,
        vout = d.vout,
        iout = d.iout,
        freq = eng(d.freq, "Hz"),
        duty = d.duty,
        l = eng(d.inductance, "H"),
        c = eng(d.capacitance, "F"),
        il_avg = d.il_avg,
        il_ripple = d.il_ripple,
        il_peak = d.il_peak,
        il_valley = d.il_valley,
        il_rms = d.il_rms,
        v_ripple = eng(d.v_ripple_total, "V"),
        v_cap = eng(d.v_ripple_cap, "V"),
        v_esr = eng(d.v_ripple_esr, "V"),
        mode = d.mode,
        lcrit = eng(d.critical_inductance, "H"),
        icrit = d.critical_iout,
        vstress = d.switch_voltage,
        ipeak = d.switch_peak_current,
        irms = d.switch_rms_current,
        diode_avg = d.diode_avg_current,
        diode_rms = d.diode_rms_current,
        cap_rms = d.cap_rms_current,
        iin = d.input_avg_current,
        p_sw = loss.switch_conduction,
        p_rect = loss.rectifier_conduction,
        p_l = loss.inductor,
        p_c = loss.capacitor,
        p_swx = loss.switching,
        p_tot = loss.total,
        eff = loss.efficiency * 100.0,
        pout = loss.output_power,
        pin = loss.input_power,
    )
}

fn cmd_simulate(flags: &Flags) -> Result<String, String> {
    let spec = spec_from(flags)?;
    let d = resolve_design(flags, &spec)?;
    let cycles = flags.get_usize("cycles", 60)?;
    let steps = flags.get_usize("steps-per-cycle", 200)?;
    let r_load = spec.load_resistance();
    let (i_init, v_init) = if flags.has("cold-start") {
        (0.0, 0.0)
    } else {
        warm_start_state(
            spec.topology,
            spec.vin,
            d.duty,
            d.inductance,
            spec.freq,
            r_load,
        )
    };
    let cfg = SimConfig {
        topology: spec.topology,
        vin: spec.vin,
        duty: d.duty,
        inductance: d.inductance,
        capacitance: d.capacitance,
        load_resistance: r_load,
        freq: spec.freq,
        cycles,
        steps_per_cycle: steps,
        i_init,
        v_init,
    };
    let result = simulate(&cfg)?;
    if flags.has("csv") {
        return Ok(samples_to_csv(&result.samples));
    }
    Ok(format!(
        "{topology} switched simulation: {vin:.2} V in, D={duty:.4}, L={l}, C={c}, R={r:.3} ohm, {freq}, {cycles} cycles\n\
         final cycle: mean vout {mean_v:.4} V (ripple {ripple_v} pp), mean iL {mean_i:.4} A (ripple {ripple_i:.4} A pp, min {min_i:.4} A, max {max_i:.4} A), mode {mode}\n\
         analytic   : vout {vout:.4} V, iL avg {il_avg:.4} A, ripple {il_ripple:.4} A pp\n",
        topology = spec.topology,
        vin = spec.vin,
        duty = d.duty,
        l = eng(d.inductance, "H"),
        c = eng(d.capacitance, "F"),
        r = r_load,
        freq = eng(spec.freq, "Hz"),
        mean_v = result.mean_v_out,
        ripple_v = eng(result.ripple_v_out, "V"),
        mean_i = result.mean_i_l,
        ripple_i = result.ripple_i_l,
        min_i = result.min_i_l,
        max_i = result.max_i_l,
        mode = result.mode,
        vout = spec.vout,
        il_avg = d.il_avg,
        il_ripple = d.il_ripple,
    ))
}

fn cmd_sweep(flags: &Flags) -> Result<String, String> {
    let spec = spec_from(flags)?;
    let param = SweepParam::parse(flags.map.get("param").map(|s| s.as_str()).unwrap_or("iout"))?;
    let (def_from, def_to) = match param {
        SweepParam::LoadCurrent => (0.1, 3.0),
        SweepParam::Frequency => (50_000.0, 300_000.0),
        SweepParam::Inductance => (10e-6, 200e-6),
        SweepParam::InputVoltage => (spec.vin * 0.6, spec.vin * 1.4),
    };
    let from = flags.get_f64("from", def_from)?;
    let to = flags.get_f64("to", def_to)?;
    let points = flags.get_usize("points", 21)?;
    if points < 2 {
        return Err("--points must be >= 2".to_string());
    }
    let values = linspace(from, to, points);
    let rows = sweep(&spec, param, &values, &loss_params(flags))?;
    Ok(sweep_to_csv(param, &rows))
}

fn cmd_select(flags: &Flags) -> Result<String, String> {
    let spec = spec_from(flags)?;
    let series = flags.get_usize("series", 24)? as u32;
    let sel = select_components(&spec, series)?;
    Ok(format!(
        "exact design: L = {}, C = {}\n\
         E{series} selection: L = {}, C = {}\n\
         re-analysed with standard values:\n{}",
        eng(sel.exact.inductance, "H"),
        eng(sel.exact.capacitance, "F"),
        eng(sel.selected.inductance, "H"),
        eng(sel.selected.capacitance, "F"),
        format_design(&sel.selected, &loss_params(flags)),
    ))
}

fn cmd_compare(flags: &Flags) -> Result<String, String> {
    let base = spec_from(flags)?;
    let mut out = String::new();
    for topology in [Topology::Buck, Topology::Boost, Topology::BuckBoost] {
        let mut spec = base;
        spec.topology = topology;
        match design(&spec) {
            Ok(d) => {
                out.push_str(&format_design(&d, &loss_params(flags)));
                out.push('\n');
            }
            Err(e) => out.push_str(&format!("{topology}: not applicable ({e})\n\n")),
        }
    }
    Ok(out)
}

/// Run the CLI with arguments after the program name; returns stdout text.
pub fn run(args: &[String]) -> Result<String, String> {
    let (command, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => return Ok(USAGE.to_string()),
    };
    if matches!(command, "help" | "--help" | "-h") {
        return Ok(USAGE.to_string());
    }
    let flags = Flags::parse(rest)?;
    if flags.has("help") {
        return Ok(USAGE.to_string());
    }
    match command {
        "design" => {
            let spec = spec_from(&flags)?;
            let d = resolve_design(&flags, &spec)?;
            Ok(format_design(&d, &loss_params(&flags)))
        }
        "simulate" => cmd_simulate(&flags),
        "sweep" => cmd_sweep(&flags),
        "select" => cmd_select(&flags),
        "compare" => cmd_compare(&flags),
        other => Err(format!("unknown command '{other}'\n\n{USAGE}")),
    }
}
