//! Review (2026-12): edge values of math.rs and geom.rs.

use turbo_ferret::math;
use turbo_ferret::*;

#[test]
fn round_just_below_half() {
    // C roundf(0.49999997f) == 0
    let x = 0.49999997f32;
    assert!(x < 0.5);
    assert_eq!(math::round(x), 0.0, "round({x})");
    assert_eq!(math::round(-x), 0.0, "round({})", -x);
}

#[test]
fn round_odd_integers_above_2_pow_23() {
    // Every f32 in [2^23, 2^24) is an integer; rounding must not change it.
    let x = 8_388_609.0f32; // 2^23 + 1
    assert_eq!(math::round(x), x, "round({x})");
    assert_eq!(math::round(-x), -x, "round({})", -x);
    assert_eq!(math::round_i32(x), 8_388_609);
}

#[test]
fn sqrt_of_subnormals() {
    for bits in [1u32, 100, 0x0001_0000, 0x0040_0000] {
        let x = f32::from_bits(bits);
        let got = math::sqrt(x);
        let want = (x as f64).sqrt() as f32;
        assert!((got - want).abs() <= want * 1e-5, "sqrt({x:e}) = {got:e}, want {want:e}");
    }
}

#[test]
fn powi_min_exponent() {
    assert_eq!(math::powi(1.0, i32::MIN), 1.0);
}

#[test]
fn rect_union_far_apart() {
    let a = Rect::new(-2_000_000_000, 0, 10, 10);
    let b = Rect::new(2_000_000_000, 0, 10, 10);
    let _ = a.union(&b);
}
