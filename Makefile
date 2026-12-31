.PHONY: release

dev:
	virtualenv -p python3 venv
	. venv/bin/activate && pip install -r poke-engine-py/requirements.txt && pip install -r poke-engine-py/requirements-dev.txt && cd poke-engine-py && maturin develop --features="poke-engine/gen4"

upload_python_bindings:
	cd poke-engine-py && ./build_and_publish

upload_rust_lib:
	cargo publish --features "gen4"

release:
	./release

fmt:
	cargo fmt
	ruff format poke-engine-py

gen1:
	cargo build --release --features gen1 --no-default-features

gen2:
	cargo build --release --features gen2 --no-default-features

gen3:
	cargo build --release --features gen3 --no-default-features

gen4:
	cargo build --release --features gen4 --no-default-features

gen5:
	cargo build --release --features gen5 --no-default-features

gen6:
	cargo build --release --features gen6 --no-default-features

gen7:
	cargo build --release --features gen7 --no-default-features

gen8:
	cargo build --release --features gen8 --no-default-features

gen9:
	cargo build --release --features gen9 --no-default-features

champions:
	cargo build --release --features champions --no-default-features

bss:
	cargo build --release --features bss --no-default-features

tera:
	cargo build --release --features gen9,terastallization --no-default-features

pytest:
	. venv/bin/activate && pytest --rootdir=poke-engine-py/python poke-engine-py/python/tests

pytest_doubles:
	. venv/bin/activate && cd poke-engine-py && maturin develop --no-default-features --features "champions,doubles"
	. venv/bin/activate && POKE_ENGINE_EXPECT_DOUBLES=1 pytest --rootdir=poke-engine-py/python poke-engine-py/python/tests
	. venv/bin/activate && cd poke-engine-py && maturin develop --features="poke-engine/gen4"

doubles_compile_error:
	for gen in gen1 gen2 gen3; do \
		cargo check --no-default-features --features "$$gen,doubles" 2>&1 | grep -q "only supported for gen4+" || exit 1; \
	done

test: pytest pytest_doubles doubles_compile_error
	cargo test --no-default-features --features "champions"
	cargo test --no-default-features --features "bss"
	cargo test --no-default-features --features "terastallization"
	cargo test --no-default-features --features "gen9"
	cargo test --no-default-features --features "gen8"
	cargo test --no-default-features --features "gen7"
	cargo test --no-default-features --features "gen6"
	cargo test --no-default-features --features "gen5"
	cargo test --no-default-features --features "gen4"
	cargo test --no-default-features --features "gen3"
	cargo test --no-default-features --features "gen2"
	cargo test --no-default-features --features "gen1"
	cargo test --no-default-features --features "champions,doubles"
	cargo test --no-default-features --features "bss,doubles"
	cargo test --no-default-features --features "terastallization,doubles"
	cargo test --no-default-features --features "gen9,doubles"
	cargo test --no-default-features --features "gen8,doubles"
	cargo test --no-default-features --features "gen7,doubles"
	cargo test --no-default-features --features "gen6,doubles"
	cargo test --no-default-features --features "gen5,doubles"
	cargo test --no-default-features --features "gen4,doubles"

golden: golden_singles golden_doubles

golden_singles:
	rm -rf target/golden-singles
	tests/golden/run_golden.sh . target/golden target/golden-singles
	tests/golden/compare.sh target/golden-singles

golden_doubles:
	rm -rf target/golden-doubles
	tests/golden/run_golden.sh . target/golden target/golden-doubles doubles
	tests/golden/compare.sh target/golden-doubles

install_ci:
	pip install -r poke-engine-py/requirements.txt
	pip install -r poke-engine-py/requirements-dev.txt
	cd poke-engine-py && maturin develop --features="poke-engine/gen4"

fmt_ci:
	cargo fmt -- --check
	ruff format --check poke-engine-py

test_ci: doubles_compile_error
	pytest --rootdir=poke-engine-py/python poke-engine-py/python/tests
	cd poke-engine-py && maturin develop --no-default-features --features "champions,doubles"
	POKE_ENGINE_EXPECT_DOUBLES=1 pytest --rootdir=poke-engine-py/python poke-engine-py/python/tests
	cargo test --no-default-features --features "champions"
	cargo test --no-default-features --features "bss"
	cargo test --no-default-features --features "terastallization"
	cargo test --no-default-features --features "gen9"
	cargo test --no-default-features --features "gen8"
	cargo test --no-default-features --features "gen7"
	cargo test --no-default-features --features "gen6"
	cargo test --no-default-features --features "gen5"
	cargo test --no-default-features --features "gen4"
	cargo test --no-default-features --features "gen3"
	cargo test --no-default-features --features "gen2"
	cargo test --no-default-features --features "gen1"
	cargo test --no-default-features --features "champions,doubles"
	cargo test --no-default-features --features "bss,doubles"
	cargo test --no-default-features --features "terastallization,doubles"
	cargo test --no-default-features --features "gen9,doubles"
	cargo test --no-default-features --features "gen8,doubles"
	cargo test --no-default-features --features "gen7,doubles"
	cargo test --no-default-features --features "gen6,doubles"
	cargo test --no-default-features --features "gen5,doubles"
	cargo test --no-default-features --features "gen4,doubles"

ci: install_ci fmt_ci test_ci
