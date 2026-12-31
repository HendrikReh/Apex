# Build and verify within this checkout, including linked worktrees.
export CARGO_TARGET_DIR := justfile_directory() / "target"

default:
    @just --list

check:
    cargo check --locked

lint:
    cargo clippy --locked --tests

test:
    env -u APEX_OLD_SAVE cargo test --locked
    python3 tools/test_shoot.py
    python3 tools/test_benchmark.py
    python3 -B tools/test_assets.py
    python3 -B tools/test_gates.py

compatibility:
    env -u APEX_OLD_SAVE cargo test --locked -- compatibility saves_from_before_the_visitors a_career_survives_a_round_trip a_damaged_save a_seed_always_gives_the_same_drift

audit:
    cargo audit --no-fetch --target-os macos --target-arch aarch64

# Random careers and flights, twenty times as many as in `test`. APEX_SOAK_SEED=n cargo test soak repeats one.
soak:
    env -u APEX_OLD_SAVE -u APEX_SOAK_SEED APEX_SOAK=20 cargo test --locked soak -- --nocapture

release:
    cargo build --locked --release

replay:
    env -u APEX_OLD_SAVE APEX_EXPORT_REPLAY=1 cargo test --locked replay_fight_berth_and_trade -- --nocapture

scenarios: replay release
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 100 ui-learn
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 110 ui-pad
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 110 ui-keys
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 88 ui-tour
    APEX_BIN=./target/release/apex APEX_VERIFY=1 tools/shoot.sh 60 ui-wreck

benchmark: release
    python3 tools/benchmark.py

assets:
    python3 -B tools/check_assets.py

rebuild-models:
    python3 -B tools/check_assets.py --rebuild

verify: check lint test assets

verify-full: verify audit soak scenarios

check-local: check
clippy-local: lint
lint-local: lint
test-local: test
compatibility-local: compatibility
audit-local: audit
assets-local: assets
rebuild-models-local: rebuild-models
replay-local: replay
soak-local: soak
scenarios-local: scenarios
benchmark-local: benchmark
verify-local: verify
verify-full-local: verify-full
