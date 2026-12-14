CARGO ?= cargo
BIN := target/release/dc-dc-converter-sim

.PHONY: build test examples preview clean

build:
	$(CARGO) build --release

test:
	$(CARGO) test

examples: build
	$(CARGO) run --release --example buck_24v_to_5v
	$(CARGO) run --release --example boost_5v_to_12v
	$(CARGO) run --release --example compare_topologies

# Regenerate assets/preview.png from real CSV output of the Rust binary.
preview: build
	mkdir -p /tmp/dc-dc-converter-sim-preview assets
	$(BIN) simulate --cycles 60 --steps-per-cycle 400 --csv > /tmp/dc-dc-converter-sim-preview/waveform.csv
	$(BIN) sweep --param iout --from 0.1 --to 3.0 --points 30 > /tmp/dc-dc-converter-sim-preview/sweep_diode.csv
	$(BIN) sweep --param iout --from 0.1 --to 3.0 --points 30 --sync > /tmp/dc-dc-converter-sim-preview/sweep_sync.csv
	python3 tools/make_preview.py /tmp/dc-dc-converter-sim-preview/waveform.csv /tmp/dc-dc-converter-sim-preview/sweep_diode.csv /tmp/dc-dc-converter-sim-preview/sweep_sync.csv assets/preview.png

clean:
	$(CARGO) clean
