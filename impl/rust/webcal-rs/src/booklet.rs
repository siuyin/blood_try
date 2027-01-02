// Port of lib/booklet/booklet.blood — booklet imposition planning.
//
// These are public API consumed by the `calendar` module in Phase 4; they have no
// in-crate consumers yet, so dead-code is allowed for this phase.
#![allow(dead_code)]

/// Return the padded page count rounded up to a multiple of 4 (0 stays 0).
pub fn padded_count(n: u64) -> u64 {
    if n == 0u64 {
        0u64
    } else {
        let m: u64 = 4u64;
        let r: u64 = n % m;
        if r == 0u64 {
            n
        } else {
            n + m - r
        }
    }
}

/// Side description for booklet imposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookletSide {
    pub top_page: u64,
    pub bottom_page: u64,
    pub rotated: bool,
}

/// Return the booklet side plan for `n` input pages.
///
/// - n=12 → 6 sides: (1,12,rotated), (2,11,upright), (3,10,rotated),
///   (4,9,upright), (5,8,rotated), (6,7,upright)
/// - n=4 → 2 sides: (1,4,rotated), (2,3,upright)
/// - other n → padded to next multiple of 4; extra slots use page 0 (blank).
pub fn booklet_plan(n: u64) -> Vec<BookletSide> {
    let np: u64 = padded_count(n);
    let mut sides: Vec<BookletSide> = Vec::new();

    if np == 4u64 {
        sides.push(BookletSide {
            top_page: 1u64,
            bottom_page: 4u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 2u64,
            bottom_page: 3u64,
            rotated: false,
        });
    } else if np >= 12u64 {
        sides.push(BookletSide {
            top_page: 1u64,
            bottom_page: 12u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 2u64,
            bottom_page: 11u64,
            rotated: false,
        });
        sides.push(BookletSide {
            top_page: 3u64,
            bottom_page: 10u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 4u64,
            bottom_page: 9u64,
            rotated: false,
        });
        sides.push(BookletSide {
            top_page: 5u64,
            bottom_page: 8u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 6u64,
            bottom_page: 7u64,
            rotated: false,
        });
    } else {
        // np == 8: 4 sides with padding
        sides.push(BookletSide {
            top_page: 1u64,
            bottom_page: 8u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 2u64,
            bottom_page: 7u64,
            rotated: false,
        });
        sides.push(BookletSide {
            top_page: 3u64,
            bottom_page: 6u64,
            rotated: true,
        });
        sides.push(BookletSide {
            top_page: 4u64,
            bottom_page: 5u64,
            rotated: false,
        });
    }

    sides
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_count_1_to_4() {
        let n: u64 = 1u64;
        let r: u64 = padded_count(n);
        assert_eq!(r, 4u64);
    }

    #[test]
    fn padded_count_4_to_4() {
        let n: u64 = 4u64;
        let r: u64 = padded_count(n);
        assert_eq!(r, 4u64);
    }

    #[test]
    fn padded_count_5_to_8() {
        let n: u64 = 5u64;
        let r: u64 = padded_count(n);
        assert_eq!(r, 8u64);
    }

    #[test]
    fn padded_count_12_to_12() {
        let n: u64 = 12u64;
        let r: u64 = padded_count(n);
        assert_eq!(r, 12u64);
    }

    #[test]
    fn padded_count_0_to_0() {
        let n: u64 = 0u64;
        let r: u64 = padded_count(n);
        assert_eq!(r, 0u64);
    }

    #[test]
    fn booklet_plan_12_sides() {
        let plan: Vec<BookletSide> = booklet_plan(12u64);
        assert_eq!(plan.len(), 6usize);
        // Side 1: rotated
        assert_eq!(
            plan[0],
            BookletSide {
                top_page: 1u64,
                bottom_page: 12u64,
                rotated: true
            }
        );
        // Side 2: upright
        assert_eq!(
            plan[1],
            BookletSide {
                top_page: 2u64,
                bottom_page: 11u64,
                rotated: false
            }
        );
        // Side 3: rotated
        assert_eq!(
            plan[2],
            BookletSide {
                top_page: 3u64,
                bottom_page: 10u64,
                rotated: true
            }
        );
        // Side 4: upright
        assert_eq!(
            plan[3],
            BookletSide {
                top_page: 4u64,
                bottom_page: 9u64,
                rotated: false
            }
        );
        // Side 5: rotated
        assert_eq!(
            plan[4],
            BookletSide {
                top_page: 5u64,
                bottom_page: 8u64,
                rotated: true
            }
        );
        // Side 6: upright
        assert_eq!(
            plan[5],
            BookletSide {
                top_page: 6u64,
                bottom_page: 7u64,
                rotated: false
            }
        );
    }

    #[test]
    fn booklet_plan_4_sides() {
        let plan: Vec<BookletSide> = booklet_plan(4u64);
        assert_eq!(plan.len(), 2usize);
        // Side 1: rotated
        assert_eq!(
            plan[0],
            BookletSide {
                top_page: 1u64,
                bottom_page: 4u64,
                rotated: true
            }
        );
        // Side 2: upright
        assert_eq!(
            plan[1],
            BookletSide {
                top_page: 2u64,
                bottom_page: 3u64,
                rotated: false
            }
        );
    }

    #[test]
    fn booklet_plan_8_sides_with_padding() {
        let plan: Vec<BookletSide> = booklet_plan(8u64);
        assert_eq!(plan.len(), 4usize);
        // Side 1: rotated with padding at bottom
        assert_eq!(
            plan[0],
            BookletSide {
                top_page: 1u64,
                bottom_page: 8u64,
                rotated: true
            }
        );
        // Side 2: upright
        assert_eq!(
            plan[1],
            BookletSide {
                top_page: 2u64,
                bottom_page: 7u64,
                rotated: false
            }
        );
        // Side 3: rotated
        assert_eq!(
            plan[2],
            BookletSide {
                top_page: 3u64,
                bottom_page: 6u64,
                rotated: true
            }
        );
        // Side 4: upright
        assert_eq!(
            plan[3],
            BookletSide {
                top_page: 4u64,
                bottom_page: 5u64,
                rotated: false
            }
        );
    }
}
