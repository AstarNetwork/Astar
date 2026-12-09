// This file is part of Astar.

use crate::setup::*;

use fp_evm::{ExitReason, ExitRevert};
use pallet_evm::{IsPrecompileResult, PrecompileSet, Runner};
use sp_core::U256;

#[test]
fn disabled_precompiles_revert() {
    new_test_ext().execute_with(|| {
        let disabled = [0x400, 0x402, 0x403, 0x5002, 0x5003, 0x5007]
            .into_iter()
            .chain(cfg!(feature = "astar").then_some(0x5006));
        for address in disabled.map(H160::from_low_u64_be) {
            assert!(matches!(
                PrecompilesValue::get().is_precompile(address, u64::MAX),
                IsPrecompileResult::Answer {
                    is_precompile: true,
                    ..
                }
            ));
            let info = <Runtime as pallet_evm::Config>::Runner::call(
                H160::repeat_byte(0x11),
                address,
                vec![],
                U256::zero(),
                1_000_000,
                None,
                None,
                None,
                vec![],
                vec![],
                false,
                false,
                None,
                None,
                None,
                <Runtime as pallet_evm::Config>::config(),
            )
            .unwrap();
            assert_eq!(info.exit_reason, ExitReason::Revert(ExitRevert::Reverted));
        }
    });
}
