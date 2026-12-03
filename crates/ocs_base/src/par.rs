// Parallel-iterator prelude that degrades to sequential iteration on the web.
//
// Native builds re-export `rayon::prelude`. A plain wasm32 build has no
// threads, so the same call sites (`.par_iter()`, `.into_par_iter()`,
// `.flat_map_iter()`) resolve to plain sequential `std` iterators instead —
// identical results, just single threaded. A wasm32 build with the `atomics`
// target feature (scripts/build-web-threads.sh) has a worker pool and uses
// rayon like native. Bring it in with `use crate::par::prelude::*;`.

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
pub mod prelude {
    pub use rayon::prelude::*;
}

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub mod prelude {
    use std::collections::{HashMap, HashSet};

    /// `.par_iter()` over a shared reference → sequential `std` iterator.
    pub trait ParRefShim<'a> {
        type Iter;
        fn par_iter(&'a self) -> Self::Iter;
    }

    impl<'a, T: 'a> ParRefShim<'a> for [T] {
        type Iter = core::slice::Iter<'a, T>;
        fn par_iter(&'a self) -> Self::Iter {
            self.iter()
        }
    }

    impl<'a, T: 'a> ParRefShim<'a> for Vec<T> {
        type Iter = core::slice::Iter<'a, T>;
        fn par_iter(&'a self) -> Self::Iter {
            self.iter()
        }
    }

    impl<'a, K: 'a, V: 'a, S> ParRefShim<'a> for HashMap<K, V, S> {
        type Iter = std::collections::hash_map::Iter<'a, K, V>;
        fn par_iter(&'a self) -> Self::Iter {
            self.iter()
        }
    }

    impl<'a, T: 'a, S> ParRefShim<'a> for HashSet<T, S> {
        type Iter = std::collections::hash_set::Iter<'a, T>;
        fn par_iter(&'a self) -> Self::Iter {
            self.iter()
        }
    }

    /// `.par_chunks(n)` → sequential `chunks(n)`.
    pub trait ParChunksShim<T> {
        fn par_chunks(&self, size: usize) -> core::slice::Chunks<'_, T>;
    }

    impl<T> ParChunksShim<T> for [T] {
        fn par_chunks(&self, size: usize) -> core::slice::Chunks<'_, T> {
            self.chunks(size)
        }
    }

    /// `.into_par_iter()` → sequential `into_iter()`.
    pub trait IntoParShim {
        type IntoIter;
        fn into_par_iter(self) -> Self::IntoIter;
    }

    impl<I: IntoIterator> IntoParShim for I {
        type IntoIter = I::IntoIter;
        fn into_par_iter(self) -> Self::IntoIter {
            self.into_iter()
        }
    }

    /// rayon's `flat_map_iter` has no `std` equivalent name; map it to
    /// `flat_map`.
    pub trait IterParExt: Iterator + Sized {
        fn flat_map_iter<U, F>(self, f: F) -> std::iter::FlatMap<Self, U, F>
        where
            F: FnMut(Self::Item) -> U,
            U: IntoIterator,
        {
            self.flat_map(f)
        }
    }

    impl<I: Iterator> IterParExt for I {}
}

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
pub use rayon::join;

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub fn join<A, B>(a: impl FnOnce() -> A, b: impl FnOnce() -> B) -> (A, B) {
    (a(), b())
}
