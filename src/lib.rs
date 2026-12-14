//! dc-dc-converter-sim: buck, boost, and buck-boost DC-DC converter
//! design equations, switched time-domain simulation, a first-order
//! loss/efficiency model, and design sweeps with standard-value component
//! selection. Std-only Rust, no external crates.
//!
//! Quick start:
//! ```no_run
//! use dc_dc_converter_sim::design::{design, Spec};
//! use dc_dc_converter_sim::topology::Topology;
//!
//! let spec = Spec {
//!     topology: Topology::Buck,
//!     vin: 24.0,
//!     vout: 5.0,
//!     iout: 2.0,
//!     freq: 100_000.0,
//!     ripple_ratio: 0.3,
//!     v_ripple_target: 0.05,
//!     cap_esr: 0.01,
//! };
//! let d = design(&spec).unwrap();
//! assert!((d.duty - 5.0 / 24.0).abs() < 1e-12);
//! ```

pub mod cli;
pub mod design;
pub mod format;
pub mod losses;
pub mod simulate;
pub mod sweep;
pub mod topology;
