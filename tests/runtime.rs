//! Tests the runtime that every generated program contains, against 128-bit
//! arithmetic where possible.

#![allow(dead_code)] // `start` and `print` run in the native tests.

include!("../src/runtime.rs");

const AT: At = (3, 4);
const EDGES: [i64; 11] =
    [i64::MIN, i64::MIN + 1, -7, -2, -1, 0, 1, 2, 7, i64::MAX - 1, i64::MAX];

fn trap<T>(kind: &'static str) -> Run<T> {
    Err(Trap(kind, AT))
}

fn narrow(wide: i128) -> Run<i64> {
    i64::try_from(wide).or(trap("overflow"))
}

#[test]
fn arithmetic_is_exact_or_traps() {
    for a in EDGES {
        for b in EDGES {
            let (x, y) = (i128::from(a), i128::from(b));
            assert_eq!(add(a, b, AT), narrow(x + y), "{a} + {b}");
            assert_eq!(sub(a, b, AT), narrow(x - y), "{a} - {b}");
            assert_eq!(mul(a, b, AT), narrow(x * y), "{a} * {b}");
            if b == 0 {
                assert_eq!(div(a, b, AT), trap("div-by-zero"));
                assert_eq!(rem(a, b, AT), trap("div-by-zero"));
            } else if a == i64::MIN && b == -1 {
                assert_eq!(div(a, b, AT), trap("overflow"));
                assert_eq!(rem(a, b, AT), trap("overflow"));
            } else {
                assert_eq!(div(a, b, AT), narrow(x / y), "{a} / {b}");
                assert_eq!(rem(a, b, AT), narrow(x % y), "{a} % {b}");
            }
        }
    }
}

#[test]
fn array_access_is_bounded() {
    let mut array = vec![10, 11, 12];
    for index in [i64::MIN, -1, 3, 4, 1 << 32, i64::MAX] {
        assert_eq!(load(&array, index, AT), trap("index"), "{index}");
        assert_eq!(store(index, 0, &mut array, AT), trap("index"), "{index}");
    }
    for index in 0..3 {
        assert_eq!(load(&array, index, AT), Ok(10 + index));
        assert_eq!(store(index, index, &mut array, AT), Ok(()));
    }
    assert_eq!(array, [0, 1, 2]);
}

#[test]
fn call_depth_and_exit_status_are_bounded() {
    assert_eq!(enter(1, AT), Ok(2));
    assert_eq!(enter(MAX_CALLS - 1, AT), Ok(MAX_CALLS));
    assert_eq!(enter(MAX_CALLS, AT), trap("call-depth"));
    assert_eq!(exit_status(0, AT), Ok(0));
    assert_eq!(exit_status(100, AT), Ok(100));
    for value in [i64::MIN, -1, 101, 256, i64::MAX] {
        assert_eq!(exit_status(value, AT), trap("exit-code"), "{value}");
    }
}
