# dc-dc-converter-sim

A DC-DC converter design and simulation tool in std-only Rust: size the
power stage of a **buck, boost, or buck-boost** converter from a
specification (input/output voltage, load current, switching frequency,
ripple targets), verify it with a **switched time-domain RK4
simulation**, estimate **efficiency** with a conduction + switching
loss model, snap components to **E12/E24 standard values**, and sweep
load, input voltage, frequency, or inductance to see what the fixed
hardware does at the corners. It answers the questions that come up
before SPICE and bench work: What duty cycle? How much ripple? Is it
still in CCM at light load? What voltage and current must the switch
survive? Is a synchronous rectifier worth it?

Built by [Muhammad Rivaldy Pratama](https://github.com/LlvallVeiz) (LlvallVeiz).

![Switched buck waveform and efficiency-vs-load sweep from real program output](assets/preview.png)

*Preview generated from the program's own CSV output (`make preview`):
top — RK4 switched waveform of the 24 V → 5 V / 2 A buck design below
(inductor current 1.70–2.30 A, output ripple 50 mV pp); bottom —
efficiency vs load for diode vs synchronous rectifier, with the
0.30 A CCM/DCM boundary marked.*

## Skills demonstrated

- **Power electronics**: buck/boost/buck-boost steady-state design
  equations, CCM/DCM boundary and critical inductance, DCM voltage
  gain, device voltage/current stress analysis
- **Numerical simulation**: piecewise switched-circuit modelling,
  RK4 integration with exact duty-cycle representation, diode
  zero-current clamping that reproduces DCM
- **Loss & efficiency modelling**: MOSFET/diode conduction, inductor
  DCR, capacitor ESR, hard-switching overlap loss, synchronous vs
  diode rectification trade-off
- **Rust engineering**: multi-module std-only crate (no external
  dependencies), hand-rolled CLI, engineering-notation formatting,
  CSV output for plotting
- **Verification**: 35 tests against hand-computed reference designs
  and analytic-vs-simulation cross-checks

## Verified reference designs

All values below are actual program output, cross-checked against
hand calculations from the textbook equations (see
[docs/RESEARCH.md](docs/RESEARCH.md)):

| Design | Duty | L | C | IL avg / ripple | Efficiency |
| --- | --- | --- | --- | --- | --- |
| Buck 24 V → 5 V, 2 A, 100 kHz | 0.2083 | 65.97 µH | 15.00 µF | 2.000 A / 0.600 A pp | 90.89% diode, 96.88% sync |
| Boost 5 V → 12 V, 1 A, 100 kHz | 0.5833 | 40.51 µH | 48.61 µF | 2.400 A / 0.720 A pp | 93.74% diode, 96.96% sync |
| Buck-boost 12 V → −12 V, 1 A, 100 kHz | 0.5000 | 100.00 µH | 41.67 µF | 2.000 A / 0.600 A pp | 94.03% diode |

Switched-simulation cross-check (buck design, final cycle): mean
output 5.0000 V with 50.08 mV pp ripple, mean inductor current
2.0000 A with 0.6008 A pp ripple — against analytic targets of 5 V /
50 mV and 2 A / 0.600 A. At light load the simulation enters DCM on
its own (inductor current clamps at zero, output voltage rises at
fixed duty), matching the analytic critical current of 0.300 A.

## Quick start

```bash
cargo build --release

# Size a 24 V -> 5 V / 2 A buck at 100 kHz (defaults shown)
./target/release/dc-dc-converter-sim design

# 5 V -> 12 V / 1 A boost
./target/release/dc-dc-converter-sim design --topology boost --vin 5 --vout 12 --iout 1 --v-ripple 0.12

# Switched simulation summary, or full waveform CSV for plotting
./target/release/dc-dc-converter-sim simulate --cycles 60
./target/release/dc-dc-converter-sim simulate --cycles 60 --csv > waveform.csv

# Snap L and C to E24 standard values and re-analyse
./target/release/dc-dc-converter-sim select --series 24

# Sweep load current (CSV): duty, ripple, efficiency, conduction mode
./target/release/dc-dc-converter-sim sweep --param iout --from 0.1 --to 3.0 --points 30
./target/release/dc-dc-converter-sim sweep --param iout --from 0.1 --to 3.0 --points 30 --sync

# Compare every topology that can do the conversion
./target/release/dc-dc-converter-sim compare --vin 12 --vout 5 --iout 1
```

Example output (`design`, default buck):

```text
buck converter: 24.00 V -> 5.00 V at 2.00 A, 100.00 kHz
duty cycle D          : 0.2083
inductance L          : 65.97 uH
capacitance C         : 15.00 uF
inductor current      : avg 2.000 A, ripple 0.600 A pp, peak 2.300 A, valley 1.700 A, rms 2.007 A
output ripple         : 56.00 mV pp total (50.00 mV capacitive + 6.00 mV ESR est.)
conduction mode       : CCM (Lcrit 9.90 uH, critical iout 0.300 A)
switch stress         : 24.00 V blocking, peak 2.300 A, rms 0.916 A
rectifier             : avg 1.583 A, rms 1.786 A
capacitor rms current : 0.173 A
input avg current     : 0.417 A
losses                : switch cond 0.017 W, rectifier 0.744 W, inductor 0.121 W, capacitor 0.0003 W, switching 0.120 W, total 1.002 W
efficiency            : 90.89%  (Pout 10.00 W, Pin 11.00 W)
```

The diode rectifier dominates the loss budget (0.744 W of 1.002 W) —
exactly why low-voltage-output bucks go synchronous, which the
`--sync` flag quantifies (96.88%).

## What it models

- **Steady-state design** (`src/topology.rs`, `src/design.rs`): duty
  cycle, average/ripple/peak/valley/RMS inductor current, capacitive
  + ESR output ripple, critical inductance and critical load current
  (CCM/DCM boundary), switch/diode voltage stress, rectifier and
  capacitor RMS currents, DCM voltage gain.
- **Switched simulation** (`src/simulate.rs`): RK4 integration of
  inductor current and capacitor voltage, on/off segments integrated
  separately so duty is exact, ideal-diode clamping for natural DCM,
  warm start at the CCM steady state or cold start from zero.
- **Losses** (`src/losses.rs`): MOSFET conduction, diode or
  synchronous rectifier conduction, inductor DCR, capacitor ESR,
  hard-switching overlap `½·V·I·(tr+tf)·f`.
- **Sweeps & selection** (`src/sweep.rs`): frequency / inductance /
  load / input-voltage sweeps at fixed hardware, E12/E24
  standard-value selection with re-analysis.

## Examples

```bash
cargo run --release --example buck_24v_to_5v
cargo run --release --example boost_5v_to_12v
cargo run --release --example compare_topologies
```

Captured outputs are in `examples/output/`. A step-by-step design
workflow is in [docs/DESIGN_GUIDE.md](docs/DESIGN_GUIDE.md); equations,
assumptions, and references (Erickson & Maksimovic; TI SLVA477 /
SLVA372) are in [docs/RESEARCH.md](docs/RESEARCH.md).

## Tests

```bash
cargo test   # 35 tests, all passing
make preview # regenerate assets/preview.png from real CSV output
```

Tests check hand-computed duty/L/C/Lcrit/stress/loss values for all
three topologies, analytic-vs-simulated waveform agreement, DCM
behaviour in both the equations and the simulation, sweep and
standard-value logic, and the CLI surface.

## Limitations

Open-loop fixed-duty model with ideal switch/diode in the state
equations; first-order losses only (no gate-drive, core, Coss,
reverse-recovery, or quiescent terms), so efficiency is an
upper-bound estimate and does not collapse at light load the way a
real converter's does. No feedback controller, compensation, thermal,
or layout-parasitic modelling. It sizes and sanity-checks a power
stage before SPICE and bench work — it does not replace either.

## License

MIT — see [LICENSE](LICENSE).
