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

use pallet_evm::AddressMapping;
use sp_core::U256;
use sp_runtime::DispatchError;

/// First 20 bytes are zero, so it truncates to `address(0)`.
fn zero_prefixed_account() -> AccountId32 {
    let mut account = [0u8; 32];
    account[31] = 0x80;
    account.into()
}

fn fund_evm_address(address: H160) {
    let account = <Runtime as pallet_evm::Config>::AddressMapping::into_account_id(address);
    assert_ok!(Balances::force_set_balance(
        RuntimeOrigin::root(),
        account.into(),
        10 * UNIT
    ));
}

#[test]
fn signed_accounts_cannot_use_evm_call() {
    new_test_ext().execute_with(|| {
        for who in [ALICE, zero_prefixed_account()] {
            let source = H160::from_slice(&AsRef::<[u8; 32]>::as_ref(&who)[..20]);
            let result = EVM::call(
                RuntimeOrigin::signed(who),
                source,
                H160::repeat_byte(0x22),
                vec![],
                U256::zero(),
                21_000,
                U256::from(u64::MAX),
                None,
                None,
                vec![],
                vec![],
            );
            assert_eq!(result.unwrap_err().error, DispatchError::BadOrigin);
        }
    });
}

#[test]
fn evm_withdraw_rejects_zero_address() {
    new_test_ext().execute_with(|| {
        fund_evm_address(H160::zero());

        assert_noop!(
            EVM::withdraw(
                RuntimeOrigin::signed(zero_prefixed_account()),
                H160::zero(),
                UNIT
            ),
            DispatchError::BadOrigin
        );
    });
}

#[test]
fn evm_withdraw_works_for_own_address() {
    new_test_ext().execute_with(|| {
        let address = H160::from_slice(&AsRef::<[u8; 32]>::as_ref(&ALICE)[..20]);
        fund_evm_address(address);
        let before = Balances::free_balance(&ALICE);

        assert_ok!(EVM::withdraw(RuntimeOrigin::signed(ALICE), address, UNIT));
        assert_eq!(Balances::free_balance(&ALICE), before + UNIT);
    });
}
