// SPL22 dictionary runtime: a fixed, trusted template placed in generated
// programs whose module was checked with dictionaries.
//
// Entries keep first-insertion order; replacing a value keeps its position. The
// index is only ever looked up by key, never iterated, so its random hash seed
// cannot affect results. Keys compare by exact UTF-8 bytes. The entry vector and
// the index share one immutable allocation per key.
//
// Fields and operations are private to the generated program: this is not a
// general Rust collection or FFI type. As with every public f_ function, Rust
// code passing f64 must pass only finite values, including dictionary elements.

#[allow(dead_code)]
const SPL_DICT_LIMIT: usize = 65536;

#[derive(Clone)]
pub struct SplDict<T> {
    cap: usize,
    entries: Vec<(std::sync::Arc<str>, T)>,
    index: std::collections::HashMap<std::sync::Arc<str>, usize>,
}

impl<T: Clone> SplDict<T> {
    // None for a capacity outside 0..=SPL_DICT_LIMIT (65536 unless an SPL23
    // project raises its list limit). Nothing is reserved up front.
    #[allow(dead_code)]
    fn new(cap: i64) -> Option<Self> {
        Self::new_within(cap, SPL_DICT_LIMIT)
    }

    fn new_within(cap: i64, limit: usize) -> Option<Self> {
        let cap = usize::try_from(cap).ok().filter(|n| *n <= limit)?;
        Some(Self { cap, entries: Vec::new(), index: std::collections::HashMap::new() })
    }

    fn get(&self, key: &str) -> Option<T> {
        self.index.get(key).map(|&i| self.entries[i].1.clone())
    }

    fn has(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }

    // Would `set` of `key` succeed? (SPL23 dictionary fields of records.)
    #[allow(dead_code)]
    fn room(&self, key: &str) -> bool {
        self.entries.len() < self.cap || self.index.contains_key(key)
    }

    // At most 16,777,216 entries, so the conversion is exact.
    fn len(&self) -> i64 {
        self.entries.len() as i64
    }

    fn keys(&self) -> Vec<String> {
        self.entries.iter().map(|(key, _)| (**key).to_owned()).collect()
    }

    fn values(&self) -> Vec<T> {
        self.entries.iter().map(|(_, value)| value.clone()).collect()
    }

    // Replaces an existing value even when full. Returns false, leaving the
    // dictionary unchanged, only for a new key at capacity.
    fn set(&mut self, key: &str, value: T) -> bool {
        if let Some(&i) = self.index.get(key) {
            self.entries[i].1 = value;
            return true;
        }
        if self.entries.len() >= self.cap {
            return false;
        }
        let key: std::sync::Arc<str> = std::sync::Arc::from(key);
        self.index.insert(std::sync::Arc::clone(&key), self.entries.len());
        self.entries.push((key, value));
        true
    }
}

// Ordered [(key, value), ...]; the capacity and index are never printed.
impl<T: std::fmt::Debug> std::fmt::Debug for SplDict<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(&self.entries).finish()
    }
}
