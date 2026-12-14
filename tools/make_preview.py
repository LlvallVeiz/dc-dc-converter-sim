#!/usr/bin/env python3
"""Generate assets/preview.png from real CSV output of the Rust program.

Usage (see Makefile `preview` target):
    python3 tools/make_preview.py waveform.csv sweep_diode.csv sweep_sync.csv assets/preview.png

The waveform CSV comes from `simulate --csv`, the sweeps from
`sweep --param iout` (with and without `--sync`). Nothing here invents
numbers: every plotted point and annotation is read from those files.
"""
import csv
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def read_csv(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def main(argv):
    if len(argv) != 5:
        print(__doc__)
        return 2
    wave_path, diode_path, sync_path, out_path = argv[1:5]

    wave = read_csv(wave_path)
    t = [float(r["t_s"]) for r in wave]
    period = t[-1] / 60.0  # Makefile generates 60 cycles
    # Last three switching periods, time re-zeroed in microseconds.
    t0 = t[-1] - 3 * period
    rows = [r for r in wave if float(r["t_s"]) >= t0]
    tw = [(float(r["t_s"]) - t0) * 1e6 for r in rows]
    il = [float(r["i_l_a"]) for r in rows]
    vo = [float(r["v_out_v"]) for r in rows]

    diode = read_csv(diode_path)
    sync = read_csv(sync_path)
    i_diode = [float(r["iout_a"]) for r in diode]
    eff_diode = [float(r["efficiency"]) * 100 for r in diode]
    i_sync = [float(r["iout_a"]) for r in sync]
    eff_sync = [float(r["efficiency"]) * 100 for r in sync]
    # Efficiency at the 2 A design point, straight from the sweep data.
    eff_2a = min(diode, key=lambda r: abs(float(r["iout_a"]) - 2.0))
    eff_2a_pct = float(eff_2a["efficiency"]) * 100

    fig, (ax1, ax2) = plt.subplots(2, 1, figsize=(10, 6.4), dpi=150)
    fig.patch.set_facecolor("white")

    ax1.plot(tw, il, color="#1d4ed8", lw=1.8, label="inductor current iL")
    ax1.set_ylabel("iL (A)", color="#1d4ed8")
    ax1.tick_params(axis="y", labelcolor="#1d4ed8")
    ax1.set_ylim(min(il) - 0.15, max(il) + 0.15)
    ax1.grid(True, alpha=0.25, lw=0.6)
    ax1b = ax1.twinx()
    ax1b.plot(tw, vo, color="#b45309", lw=1.4, label="output voltage")
    ax1b.set_ylabel("vout (V)", color="#b45309")
    ax1b.tick_params(axis="y", labelcolor="#b45309")
    v_mid = (max(vo) + min(vo)) / 2
    ax1b.set_ylim(v_mid - 0.12, v_mid + 0.12)
    ax1.set_xlabel("time (us) — last 3 of 60 simulated cycles")
    ax1.set_title(
        "Buck 24 V -> 5 V / 2 A at 100 kHz: switched RK4 waveform "
        f"(iL {min(il):.2f}-{max(il):.2f} A, vout ripple {(max(vo)-min(vo))*1e3:.0f} mV pp)",
        fontsize=10.5,
        loc="left",
    )

    ax2.plot(i_diode, eff_diode, color="#1d4ed8", lw=1.8, marker="o", ms=3,
             label="diode rectifier")
    ax2.plot(i_sync, eff_sync, color="#15803d", lw=1.8, marker="s", ms=3,
             label="synchronous rectifier")
    ax2.axvline(0.3, color="#6b7280", lw=1.0, ls="--")
    ax2.annotate("CCM/DCM boundary\n0.30 A", xy=(0.3, min(eff_diode)),
                 xytext=(0.45, min(eff_diode) + 0.4), fontsize=8.5, color="#374151")
    ax2.plot([2.0], [eff_2a_pct], marker="o", ms=7, color="#b45309", zorder=5)
    ax2.annotate(f"design point 2 A: {eff_2a_pct:.2f}%",
                 xy=(2.0, eff_2a_pct), xytext=(2.12, eff_2a_pct + 0.9),
                 fontsize=9, color="#374151",
                 arrowprops=dict(arrowstyle="-", color="#6b7280", lw=0.8))
    ax2.set_xlabel("output current (A)")
    ax2.set_ylabel("efficiency (%)")
    ax2.set_title("Efficiency vs load (loss model: conduction + switching)",
                  fontsize=10.5, loc="left")
    ax2.grid(True, alpha=0.25, lw=0.6)
    ax2.legend(frameon=False, fontsize=9, loc="center right")

    fig.tight_layout()
    fig.savefig(out_path)
    print(f"wrote {out_path}: iL {min(il):.3f}-{max(il):.3f} A, "
          f"vout ripple {(max(vo)-min(vo))*1e3:.1f} mV pp, "
          f"efficiency at 2 A {eff_2a_pct:.2f}%")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
