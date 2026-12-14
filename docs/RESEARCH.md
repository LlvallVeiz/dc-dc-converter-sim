# Research notes — equations, assumptions, references

This project implements the standard first-order power-stage design
equations for the three basic non-isolated DC-DC converters (buck, boost,
inverting buck-boost) plus a switched time-domain simulation used to
cross-check them. This file records where each equation comes from and
what the model deliberately leaves out.

## Conventions

- `Vout` is the **magnitude** of the output voltage. The buck-boost
  inverts, so its physical output is `-Vout`; all equations use the
  magnitude, matching Erickson & Maksimovic [1] and the TI application
  notes [3][4].
- `D` = switch duty cycle, `f` = switching frequency, `R = Vout/Iout`.
- Steady-state equations assume continuous conduction mode (CCM) and
  ideal switch/diode unless a loss term says otherwise.

## Steady-state equations implemented

| Quantity | Buck | Boost | Buck-boost |
| --- | --- | --- | --- |
| Duty cycle D | Vout/Vin | 1 − Vin/Vout | Vout/(Vin+Vout) |
| Avg. inductor current | Iout | Iout/(1−D) | Iout/(1−D) |
| Inductor ripple ΔIL | (Vin−Vout)D/(Lf) | Vin·D/(Lf) | Vin·D/(Lf) |
| Capacitive ripple ΔV | ΔIL/(8fC) | Iout·D/(fC) | Iout·D/(fC) |
| Critical inductance | (1−D)R/(2f) | D(1−D)²R/(2f) | (1−D)²R/(2f) |
| Switch/diode blocking voltage | Vin | Vout | Vin+Vout |
| Avg. diode current | (1−D)Iout | Iout | Iout |

These are the volt-second / charge-balance results derived in [1]
(Ch. 2, converter steady state; Ch. 5, discontinuous conduction) and
[2], and the same design procedure TI documents for integrated-switch
converters in [3] (buck) and [4] (boost), including the rule of thumb
that inductor ripple of 20–40% of the average inductor current is a
practical compromise, and the capacitor-ESR ripple term. The ESR ripple
here is a first-order estimate: `ΔIL·ESR` for buck (ESR sees the
triangular ripple) and roughly `(IL + ΔIL/2)·ESR` for boost/buck-boost
(capacitor current steps by about the peak inductor current when the
diode starts conducting).

## CCM/DCM boundary and DCM gain

CCM requires the inductor-current valley to stay above zero,
`IL − ΔIL/2 > 0`, which gives the critical inductance / critical load
current above [1, Ch. 5]. With the dimensionless conduction parameter
`K = 2L/(R·Ts)` and its critical value `Kcrit(D)` — `1−D` (buck),
`D(1−D)²` (boost), `(1−D)²` (buck-boost) — the DCM voltage gains are:

- buck: `M = 2/(1 + sqrt(1 + 4K/D²))`
- boost: `M = (1 + sqrt(1 + 4D²/K))/2`
- buck-boost: `M = D/sqrt(K)` (magnitude)

Each reduces exactly to the CCM gain at `K = Kcrit`; the test suite
checks that identity numerically, and the switched simulation
reproduces the physical effect (at fixed duty, light-load DCM output
voltage rises above the CCM value).

## Switched simulation

State variables are inductor current and capacitor voltage. The switch
state is piecewise constant, so each on/off segment is integrated
separately with classic RK4 — the duty cycle is represented exactly
rather than quantised to a fixed time grid. The diode is ideal: during
the off-time the inductor current is clamped at zero, so DCM emerges
from the simulation instead of being imposed. Segment equations are
listed in `src/simulate.rs`. This is a circuit-level switched model,
not an averaged/small-signal model: it shows ripple waveforms and
conduction mode, but it is open-loop (fixed duty, no feedback
controller) and includes no parasitic resistance in the state equations.

## Loss / efficiency model

First-order terms only:

- MOSFET conduction: `Isw,rms² · Rds(on)`
- Rectifier conduction: diode `Vf·Id,avg + Id,rms²·Rd`, or a
  synchronous MOSFET `Id,rms² · Rds(on)`
- Inductor winding: `IL,rms² · DCR`
- Capacitor ESR: `Ic,rms² · ESR`
- Hard-switching overlap: `½ · Vblock · IL · (tr+tf) · f`

RMS currents include the triangular ripple variance (`ΔIL²/12`) and
scale by the square root of the conduction fraction. Capacitor RMS
current uses `ΔIL/√12` (buck) and `Iout·sqrt(D/(1−D))`
(boost/buck-boost). This is the same level of model as the loss
estimates in [3][4] and [5].

**Not modelled** (so efficiency is an upper-bound estimate, especially
at light load): gate-drive loss, inductor core loss, diode reverse
recovery, MOSFET output-capacitance (Coss) loss, controller quiescent
current, PCB/trace resistance, and temperature dependence of Rds(on)
and DCR. Because there are no fixed loss terms, modelled efficiency
does not collapse at light load the way a real converter's does; the
test suite asserts this band explicitly so the limitation is visible,
not hidden.

## Verification approach

- Hand-computed reference designs (buck 24→5 V/2 A, boost 5→12 V/1 A,
  buck-boost 12→12 V/1 A at 100 kHz) with duty, L, C, Lcrit, stresses,
  and the full loss breakdown worked out from the equations above —
  `tests/design_tests.rs`, `tests/losses_sweep_tests.rs`.
- Analytic-vs-simulation agreement: mean output voltage, mean inductor
  current, and both ripples from the RK4 switched run match the
  steady-state equations for all three topologies —
  `tests/simulate_tests.rs`.
- Identities: ideal power balance `Vin·Iin = Vout·Iout`, DCM gain =
  CCM gain at `K = Kcrit`, ripple scaling as `1/(Lf)`.

## References

1. R. W. Erickson and D. Maksimovic, *Fundamentals of Power
   Electronics*, 3rd ed. Springer, 2020.
   https://link.springer.com/book/10.1007/978-3-030-43881-4
2. N. Mohan, T. M. Undeland, and W. P. Robbins, *Power Electronics:
   Converters, Applications, and Design*, 3rd ed. Wiley, 2003.
   https://www.wiley.com/en-us/Power+Electronics%3A+Converters%2C+Applications%2C+and+Design%2C+3rd+Edition-p-9780471226932
3. Texas Instruments, "Basic Calculation of a Buck Converter's Power
   Stage," Application Report SLVA477B, Dec. 2011, rev. Aug. 2015.
   https://www.ti.com/document-viewer/lit/html/SLVA477
4. Texas Instruments, "Basic Calculation of a Boost Converter's Power
   Stage," Application Report SLVA372B, Nov. 2009, rev. Jul. 2010.
   https://www.ti.com/lit/an/slva372b/slva372b.pdf
5. A. I. Pressman, K. Billings, and T. Morey, *Switching Power Supply
   Design*, 3rd ed. McGraw-Hill, 2009.
   https://www.mhprofessional.com/switching-power-supply-design-3rd-edition-9780071482721-usa
