// This file is part of Astar.

// Copyright (C) Stake Technologies Pte.Ltd.
// SPDX-License-Identifier: GPL-3.0-or-later

// Astar is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.

// Astar is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.

// You should have received a copy of the GNU General Public License
// along with Astar. If not, see <http://www.gnu.org/licenses/>.

use crate::setup::*;

use fp_evm::{ExitReason, ExitRevert};
use pallet_evm::{IsPrecompileResult, PrecompileSet, Runner};
use sp_core::U256;

#[test]
fn disabled_precompiles_revert() {
    new_test_ext().execute_with(|| {
        let disabled = [0x400, 0x402, 0x403, 0x5002, 0x5003, 0x5005, 0x5007]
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
