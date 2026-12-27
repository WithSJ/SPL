//! SPL23 project limits. A project may raise the default caps, but never past
//! the fixed maxima here, so every program stays bounded.

/// One adjustable cap: its name, default and highest allowed value.
pub struct Cap {
    pub name: &'static str,
    pub default: u64,
    pub max: u64,
}

/// `data`: bytes of --input and of output; `list`: elements a list may grow
/// to; `loop`: `loop.while` fuel; `depth`: nested calls of recursive functions.
pub const CAPS: [Cap; 4] = [
    Cap { name: "data", default: 1_048_576, max: 67_108_864 },
    Cap { name: "list", default: 1_048_576, max: 16_777_216 },
    Cap { name: "loop", default: 1_000_000, max: 1_000_000_000 },
    Cap { name: "depth", default: 10_000, max: 100_000 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub data: u64,
    pub list: u64,
    pub fuel: u64,
    pub depth: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { data: CAPS[0].default, list: CAPS[1].default, fuel: CAPS[2].default, depth: CAPS[3].default }
    }
}

impl Limits {
    /// Applies one `NAME=VALUE` setting. A value may only raise its cap; a
    /// lower one leaves the default.
    pub fn set(&mut self, setting: &str) -> Result<(), String> {
        let (name, value) = setting
            .split_once('=')
            .ok_or_else(|| format!("limit `{setting}` must look like NAME=VALUE"))?;
        let cap = CAPS
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| format!("unknown limit `{name}`; expected data, list, loop or depth"))?;
        let value: u64 = value
            .parse()
            .ok()
            .filter(|v: &u64| value.bytes().all(|b| b.is_ascii_digit()) && *v > 0)
            .ok_or_else(|| format!("limit {name} must be a positive whole number"))?;
        if value > cap.max {
            return Err(format!("limit {name} must be at most {}", cap.max));
        }
        // A cap below the default keeps the default (older projects set
        // `limit list` lower than today's default).
        let value = value.max(cap.default);
        match name {
            "data" => self.data = value,
            "list" => self.list = value,
            "loop" => self.fuel = value,
            _ => self.depth = value,
        }
        Ok(())
    }

    /// The caps of dialects before SPL23, which the generated runtime holds.
    pub fn before_spl23() -> Self {
        Limits { list: 65_536, ..Limits::default() }
    }
    /// Rewrites the generated program's cap constants. The caps of dialects
    /// before SPL23 leave the program byte-for-byte unchanged.
    pub fn apply(&self, rust: String) -> String {
        if *self == Limits::before_spl23() {
            return rust;
        }
        // Dictionaries follow the list limit.
        rust.replacen("const SPL_VEC_LIMIT:usize=65536;", &format!("const SPL_VEC_LIMIT:usize={};", self.list), 1)
            .replacen("const SPL_DICT_LIMIT: usize = 65536;", &format!("const SPL_DICT_LIMIT: usize = {};", self.list), 1)
            .replacen("const SPL_LOOP_LIMIT:i64=1000000;", &format!("const SPL_LOOP_LIMIT:i64={};", self.fuel), 1)
            .replacen("const SPL_DEPTH_LIMIT:u32=10000;", &format!("const SPL_DEPTH_LIMIT:u32={};", self.depth), 1)
            .replacen(
                "const SPL_HOST_MAX_DATA_BYTES: usize = 1_048_576;",
                &format!("const SPL_HOST_MAX_DATA_BYTES: usize = {};", self.data),
                1,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_only_raise_within_maxima() {
        let mut l = Limits::default();
        l.set("data=67108864").unwrap();
        l.set("list=2000000").unwrap();
        l.set("loop=5000000").unwrap();
        assert_eq!(l, Limits { data: 67_108_864, list: 2_000_000, fuel: 5_000_000, depth: 10_000 });
        l.set("list=70000").unwrap();
        assert_eq!(l.list, 1_048_576);
        for bad in ["data=67108865", "list=16777217", "loop=0", "size=5", "data", "data=1e9", "data=+5"] {
            assert!(Limits::default().set(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn earlier_limits_change_nothing() {
        let src = "const SPL_VEC_LIMIT:usize=65536;".to_owned();
        assert_eq!(Limits::before_spl23().apply(src.clone()), src);
        assert_eq!(Limits::default().apply(src), "const SPL_VEC_LIMIT:usize=1048576;");
    }
}
