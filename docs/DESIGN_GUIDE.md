# Design guide — using the simulator

A practical walkthrough of the workflow the CLI supports. All numbers
below are from real runs of this program (see `examples/output/`).

## 1. Start from the specification

You need: topology, Vin, Vout (magnitude), maximum Iout, switching
frequency, an inductor ripple target, and an output ripple target.

- **Ripple ratio** (`--ripple-ratio`, ΔIL as a fraction of average
  inductor current): 0.2–0.4 is the usual compromise. Smaller ripple
  means a bigger inductor and lower peak/RMS currents; larger ripple
  shrinks the inductor but raises peak current, capacitor ripple, and
  core loss (not modelled here).
- **Output ripple** (`--v-ripple`): the capacitive part only. Add the
  ESR estimate the program reports — with a 10 mΩ ESR capacitor the
  24→5 V buck example totals 56 mV pp (50 mV capacitive + 6 mV ESR).

```bash
dc-dc-converter-sim design --topology buck --vin 24 --vout 5 --iout 2 --freq 100000
# duty 0.2083, L 65.97 uH, C 15.00 uF, efficiency 90.89% (diode rectifier)
```

## 2. Check the conduction mode

The design report prints the mode, critical inductance, and critical
output current. For the buck example: Lcrit = 9.90 µH and critical
Iout = 0.300 A — below 0.3 A load this hardware enters DCM, where the
fixed-duty output voltage rises and a real controller would reduce the
duty cycle. If your load spends time at light load, either accept DCM
(most controllers handle it) or increase L.

## 3. Check device stresses

- Switch/diode blocking voltage: Vin (buck), Vout (boost),
  Vin+Vout (buck-boost). Derate for ringing — a 24 V buck switch
  normally wants a ≥40 V device.
- Peak switch/inductor current (2.30 A in the example) sets the
  inductor saturation rating and MOSFET peak rating; RMS currents set
  the conduction-loss heating.
- Capacitor RMS current (0.173 A buck example; 1.183 A in the
  5→12 V boost example) is often the binding constraint for
  electrolytics — check it against the capacitor datasheet.

## 4. Snap to purchasable parts

```bash
dc-dc-converter-sim select --series 24
# exact L 65.97 uH -> E24 68 uH, C 15 uF; re-analysed ripple 0.582 A pp
```

Selection rounds **up**, so ripple stays at or below target, and the
report re-analyses the standard values so the printed ripples are what
the real parts give.

## 5. Look at the waveform

```bash
dc-dc-converter-sim simulate --cycles 60
dc-dc-converter-sim simulate --cycles 60 --csv > waveform.csv
```

The summary compares the final simulated cycle against the analytic
values; `--cold-start` shows the open-loop startup transient instead of
starting at the steady state. CSV output feeds any plotting tool —
`tools/make_preview.py` + `make preview` is the worked example.

## 6. Sweep the corners

```bash
dc-dc-converter-sim sweep --param iout --from 0.1 --to 3.0 --points 30
dc-dc-converter-sim sweep --param vin  --from 18  --to 32  --points 15
dc-dc-converter-sim sweep --param freq --from 50000 --to 300000 --points 26
```

Sweeps keep the designed L and C fixed and recompute duty, ripple,
mode, and efficiency — i.e. what the *fixed hardware* does as
conditions move. Add `--sync` to compare a synchronous rectifier
against the diode (24→5 V buck at 2 A: 90.89% diode vs about 96.9%
synchronous in this loss model — the diode drop dominates at 5 V out).

## 7. Know the limits

Open-loop, ideal switch/diode in the state equations, first-order
losses only (no gate-drive, core, Coss, or quiescent terms — see
`docs/RESEARCH.md`). Use it to size the power stage and sanity-check a
design before SPICE and bench work, not as a substitute for either.
