# Sourced by scripts/build-web-threads.sh: toolchain and flags for a wasm
# build with threads. RUSTFLAGS replaces the [target.wasm32-unknown-unknown]
# rustflags from .cargo/config.toml, so those are repeated here. Current
# nightlies no longer make the memory shared for `+atomics` alone; the link
# arguments do, and export the TLS symbols wasm-bindgen's thread setup needs.
export RUSTUP_TOOLCHAIN=nightly
export CARGO_UNSTABLE_BUILD_STD=std,panic_abort
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/web-threads}"
export RUSTFLAGS='--cfg getrandom_backend="wasm_js" -Cstrip=none -Clink-arg=-zstack-size=4194304 -Ctarget-feature=+atomics,+bulk-memory,+mutable-globals -Clink-arg=--shared-memory -Clink-arg=--import-memory -Clink-arg=--max-memory=4294967296 -Clink-arg=--export=__wasm_init_tls -Clink-arg=--export=__tls_size -Clink-arg=--export=__tls_align -Clink-arg=--export=__tls_base -Clink-arg=--export=__heap_base -Clink-arg=--export=__data_end'
