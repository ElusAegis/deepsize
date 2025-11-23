use crate::known_deep_size;
use crate::DeepSizeOf;

use alloc::{boxed::Box, string::String, vec};
use core::mem::size_of;
use std::convert::TryInto;

#[test]
fn primitive_types() {
    assert_eq!(0u8.deep_size_of(), 1);
    assert_eq!(0u16.deep_size_of(), 2);
    assert_eq!(0u32.deep_size_of(), 4);
    assert_eq!(0u64.deep_size_of(), 8);
    assert_eq!(0usize.deep_size_of(), size_of::<usize>());

    assert_eq!(0i8.deep_size_of(), 1);
    assert_eq!(0i16.deep_size_of(), 2);
    assert_eq!(0i32.deep_size_of(), 4);
    assert_eq!(0i64.deep_size_of(), 8);
    assert_eq!(0isize.deep_size_of(), size_of::<isize>());

    assert_eq!(0f32.deep_size_of(), 4);
    assert_eq!(0f64.deep_size_of(), 8);

    assert_eq!('f'.deep_size_of(), 4);
    assert_eq!("Hello World!".deep_size_of(), 12);
    assert_eq!((&"Hello World!").deep_size_of(), 16);
    assert_eq!(true.deep_size_of(), 1);
}

#[test]
fn boxes() {
    let boxed = Box::new(0u32);
    assert_eq!(boxed.deep_size_of(), 4 + size_of::<usize>());
}

#[test]
fn arcs() {
    use std::sync::Arc;
    let test: Arc<[u32]> = vec![1, 2, 3].into();
    let multiple = (Arc::clone(&test), Arc::clone(&test), test);

    assert_eq!(
        multiple.deep_size_of(),
        3 * size_of::<Arc<[u32]>>() + 3 * size_of::<u32>()
    );
}

#[test]
fn slices() {
    let array: Box<[u32]> = vec![0; 64].into_boxed_slice();
    assert_eq!(array[5..10].deep_size_of(), 4 * 5);
    assert_eq!(array[..32].deep_size_of(), 4 * 32);
    assert_eq!(
        DeepSizeOf::deep_size_of(&array),
        size_of::<usize>() * 2 + size_of::<[u32; 64]>()
    );

    let array: Box<[u32; 1000]> = vec![0; 1000].into_boxed_slice().try_into().unwrap();

    assert_eq!(
        DeepSizeOf::deep_size_of(&array),
        size_of::<usize>() + size_of::<[u32; 1000]>()
    );
}

// TODO: find edge cases
#[test]
fn alignment() {
    #[repr(align(256))]
    struct Test(u8);
    known_deep_size!(0; Test);

    struct Test2(Test, u8);
    known_deep_size!(0; Test2);

    let array: [Test; 3] = [Test(5), Test(16), Test(2)];
    assert_eq!(size_of::<[Test; 3]>(), array.deep_size_of());

    let vec = vec![Test(5), Test(16), Test(2)];
    assert_eq!(vec.deep_size_of(), 256 * 3 + 24);

    let vec = vec![Test2(Test(5), 0), Test2(Test(16), 0), Test2(Test(2), 0)];
    assert_eq!(vec.deep_size_of(), 512 * 3 + 24);
}

#[test]
fn strings() {
    let string_a = String::from("01234567");
    let string_b = String::from("0123456789012345");

    assert_eq!(string_a.deep_size_of(), size_of::<String>() + 8);
    assert_eq!(string_b.deep_size_of(), size_of::<String>() + 16);
}

#[test]
fn tuples() {
    // Alignment - ######## #.##....
    let non_allocating = (45u64, (), (8u8, 16u16));
    let text = "Hello World";
    let allocating = (Box::new(42u32), String::from(text));

    assert_eq!(
        non_allocating.deep_size_of(),
        size_of::<(u64, (), (u8, u16))>()
    );
    assert_eq!(
        allocating.deep_size_of(),
        size_of::<(Box<()>, String)>() + text.len() + size_of::<u32>()
    );
}

mod context_tests {
    use crate::Context;

    #[test]
    fn context_arc_test() {
        let mut context = Context::new();

        let arc = alloc::sync::Arc::new(15);
        assert_eq!(context.contains_arc(&arc), false);
        context.add_arc(&arc);
        assert_eq!(context.contains_arc(&arc), true);
    }

    #[test]
    fn context_rc_test() {
        let mut context = Context::new();

        let rc = alloc::rc::Rc::new(15);
        assert_eq!(context.contains_rc(&rc), false);
        context.add_rc(&rc);
        assert_eq!(context.contains_rc(&rc), true);
    }
}

#[cfg(feature = "derive")]
mod test_derive {
    use super::*;

    #[test]
    fn test_1() {
        #[derive(DeepSizeOf)]
        struct Example<'a>(&'a u32, &'a u32);

        let number = &42;
        let example = Example(number, number);

        let size = example.deep_size_of();
        // Data past references is not counted
        assert_eq!(size, 2 * size_of::<usize>());
    }

    #[test]
    fn test_enum() {
        #[derive(DeepSizeOf)]
        enum ExampleEnum {
            One,
            Two(),
            Three(u32, Box<u8>),
            Four { name: Box<u32> },
            Five {},
        }

        let variant_one = ExampleEnum::One;
        let variant_two = ExampleEnum::Two();
        let variant_three = ExampleEnum::Three(0, Box::new(255));
        let variant_four = ExampleEnum::Four {
            name: Box::new(65536),
        };
        let variant_five = ExampleEnum::Five {};

        assert_eq!(variant_one.deep_size_of(), size_of::<ExampleEnum>());
        assert_eq!(variant_two.deep_size_of(), size_of::<ExampleEnum>());
        assert_eq!(
            variant_three.deep_size_of(),
            size_of::<ExampleEnum>() + size_of::<u8>()
        );
        assert_eq!(
            variant_four.deep_size_of(),
            size_of::<ExampleEnum>() + size_of::<u32>()
        );
        assert_eq!(variant_five.deep_size_of(), size_of::<ExampleEnum>());
    }
}

#[cfg(all(test, feature = "std"))]
mod allocation_accuracy_tests {
    //! Allocation accuracy tests using a global allocator to measure actual heap usage.
    //! Tests use #[serial] to ensure they run sequentially even in parallel test mode.

    /// Cost related to a token transfer, for example amount of gas in evm chains.
    pub type TransferCost = u64;

    /// Tax related to a token transfer. Should be given in Basis Points (1/100th of a percent)
    pub type TransferTax = u64;

    #[derive(Hash, Eq, PartialEq)]
    pub struct Bytes(pub bytes::Bytes);

    impl DeepSizeOf for Bytes {
        fn deep_size_of_children(&self, _ctx: &mut Context) -> usize {
            // Note: This may overcount memory if the underlying bytes are shared (e.g. via Arc).
            // We cannot detect shared ownership here because Context’s internal tracking is private
            self.0.len()
        }
    }

    #[derive(DeepSizeOf, Hash, Eq, PartialEq)]
    pub enum Chain {
        Ethereum,
    }

    #[derive(DeepSizeOf)]
    pub struct Token {
        pub address: Bytes,
        pub symbol: String,
        pub decimals: u32,
        pub tax: TransferTax,
        pub gas: Vec<Option<TransferCost>>,
        pub chain: Chain,
        /// Quality is between 0-100, where:
        ///  - 100: Normal token
        ///  - 75: Rebase token
        ///  - 50: Fee token
        ///  - 10: Token analysis failed at creation
        ///  - 9-5: Token analysis failed on cronjob (after creation).
        ///  - 0: Failed to extract decimals onchain
        pub quality: u32,
    }

    use super::*;
    use deepsize::Context;
    use rstest::rstest;
    use stats_alloc::{Region, StatsAlloc, INSTRUMENTED_SYSTEM};
    use std::alloc::System;
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

    #[global_allocator]
    static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

    // Allow up to 13% difference to account for:
    // - Minor allocator overhead and metadata
    // - Hashbrown's internal padding and alignment
    // - Small variations in control byte implementation
    const TOLERANCE_PERCENT: f64 = 2.0;

    /// Measure actual heap allocations vs deep_size_of
    /// Returns (actual_heap_bytes, deep_size_of_heap_only)
    fn measure_allocation<T, F>(f: F) -> (usize, usize)
    where
        T: DeepSizeOf,
        F: FnOnce() -> T,
    {
        let reg = Region::new(GLOBAL);
        let value = f();
        let stats = reg.change();

        let deep_size_total = value.deep_size_of();
        let stack_size = size_of::<T>();
        let deep_size_heap = deep_size_total - stack_size;

        // Use net allocations (allocated - deallocated) to account for growth/reallocation
        let actual_heap = stats.bytes_allocated - stats.bytes_deallocated;

        (actual_heap, deep_size_heap)
    }

    /// Check accuracy and return result info
    fn check_tolerance(actual: usize, reported: usize, context: &str) -> (bool, String) {
        let diff = (actual as isize - reported as isize).abs();
        let error_percent = if actual > 0 {
            (diff as f64 / actual as f64) * 100.0
        } else {
            0.0
        };

        let within_tolerance = error_percent <= TOLERANCE_PERCENT;
        let status = if within_tolerance { "✓" } else { "✗" };
        let msg = format!(
            "{} {}: error {:.2}% | actual {} | reported {} | diff {}",
            status, context, error_percent, actual, reported, diff
        );

        (within_tolerance, msg)
    }

    // ==================== ALLOCATION ACCURACY TESTS ====================
    // Tests use various collection sizes and element sizes to ensure formulas
    // work across the full range of use cases.

    // ==================== ALLOCATION ACCURACY TESTS ====================
    // Tests for each collection type with different element types and sizes

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_vec_i32(#[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize) {
        let (actual, reported) = measure_allocation(|| {
            let mut vec = Vec::new();
            for i in 0..size {
                vec.push(i as i32);
            }
            vec
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("Vec<i32>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_vec_u8(#[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize) {
        let (actual, reported) = measure_allocation(|| {
            let mut vec = Vec::new();
            for i in 0..size {
                vec.push(i as u8);
            }
            vec
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("Vec<u8>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_hashmap_i32(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut map = HashMap::new();
            for i in 0..size {
                map.insert(i as i32, i as i32 * 2);
            }
            map
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("HashMap<i32, i32>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_hashmap_u8(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut map = HashMap::new();
            for i in 0..size {
                map.insert(i as u8, i as u8);
            }
            map
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("HashMap<u8, u8>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_hashset_i32(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut set = HashSet::new();
            for i in 0..size {
                set.insert(i as i32);
            }
            set
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("HashSet<i32>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_hashset_u8(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut set = HashSet::new();
            for i in 0..size {
                set.insert(i as u8);
            }
            set
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("HashSet<u8>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_btreemap_i32(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut map = BTreeMap::new();
            for i in 0..size {
                map.insert(i as i32, i as i32 * 2);
            }
            map
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("BTreeMap<i32, i32>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_btreemap_u8(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut map = BTreeMap::new();
            for i in 0..size {
                map.insert(i as u8, i as u8);
            }
            map
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("BTreeMap<u8, u8>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_btreeset_i32(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut set = BTreeSet::new();
            for i in 0..size {
                set.insert(i as i32);
            }
            set
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("BTreeSet<i32>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_btreeset_u8(
        #[values(10, 100, 1000, 10000, 7, 23, 47, 157, 503, 2137, 7919)] size: usize,
    ) {
        let (actual, reported) = measure_allocation(|| {
            let mut set = BTreeSet::new();
            for i in 0..size {
                set.insert(i as u8);
            }
            set
        });
        let (ok, msg) = check_tolerance(actual, reported, &format!("BTreeSet<u8>[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_hashmap_tokens(#[values(1000, 10000)] size: usize) {
        let (actual, reported) = measure_allocation(|| {
            let mut map = HashMap::new();
            for i in 0..size {
                let token = Token {
                    address: Bytes(bytes::Bytes::from(vec![i as u8; 1000])),
                    symbol: format!("TOKEN{}", i),
                    decimals: 18,
                    tax: 0,
                    gas: vec![],
                    chain: Chain::Ethereum,
                    quality: 100,
                };
                map.insert(Bytes(bytes::Bytes::from(vec![i as u8; 1000])), token);
            }
            map
        });
        let (ok, msg) = check_tolerance(
            actual,
            reported,
            &format!("HashMap<Bytes, Token>[{}]", size),
        );
        println!("{}", msg);
        assert!(ok);
    }

    #[rstest]
    #[ignore = "Run with: cargo test allocation_accuracy_tests --lib -- --ignored --test-threads=1"]
    fn test_bytes(#[values(1000, 10000, 100000)] size: usize) {
        let (actual, reported) = measure_allocation(|| Bytes(bytes::Bytes::from(vec![0u8; size])));
        let (ok, msg) = check_tolerance(actual, reported, &format!("Bytes[{}]", size));
        println!("{}", msg);
        assert!(ok);
    }
}
