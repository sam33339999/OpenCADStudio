//! Worker pool for the threaded web build (wasm32 with `atomics`).
//!
//! rayon cannot spawn threads on wasm by itself: each one is a Web Worker
//! that instantiates this module against the same shared memory, which
//! `wasm-bindgen-rayon` sets up. Sharing that memory with a worker needs a
//! cross-origin isolated page (COOP `same-origin` + COEP `require-corp`).
//! Without it the pool is skipped and rayon runs every call on the caller.

use wasm_bindgen::JsCast;

/// Workers beyond this add memory (a stack each) for little extra speed on
/// the drawing sizes a browser tab handles.
const MAX_WORKERS: usize = 8;

/// Start rayon's global pool. Resolves once the workers are running, or at
/// once when the page cannot share memory with workers.
pub async fn start_pool() {
    let global = js_sys::global();
    let isolated = js_sys::Reflect::get(&global, &"crossOriginIsolated".into())
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    if !isolated {
        web_sys::console::warn_1(
            &"Open CAD Studio: page is not cross-origin isolated; running single-threaded".into(),
        );
        return;
    }
    let cores = global
        .dyn_ref::<web_sys::Window>()
        .map_or(1, |window| window.navigator().hardware_concurrency() as usize);
    let workers = cores.clamp(1, MAX_WORKERS);
    let started = wasm_bindgen_rayon::init_thread_pool(workers);
    match wasm_bindgen_futures::JsFuture::from(started).await {
        Ok(_) => web_sys::console::log_1(
            &format!("Open CAD Studio: {workers} worker threads").into(),
        ),
        Err(error) => {
            web_sys::console::warn_2(&"Open CAD Studio: worker threads failed to start".into(), &error);
        }
    }
}
