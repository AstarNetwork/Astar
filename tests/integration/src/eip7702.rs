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

use ethereum::{
    eip2930::{MalleableTransactionSignature, TransactionSignature},
    AuthorizationListItem, EIP1559TransactionMessage, EIP7702TransactionMessage, TransactionAction,
};
use pallet_ethereum::Transaction;
use pallet_evm::{AddressMapping, FeeCalculator};
use sp_core::{ecdsa, H256, U256};
use sp_runtime::transaction_validity::{
    InvalidTransaction, TransactionSource, TransactionValidityError,
};

const DELEGATE: H160 = H160::repeat_byte(0x77);

fn pair() -> ecdsa::Pair {
    ecdsa::Pair::from_seed(&[7u8; 32])
}

fn sign(hash: H256) -> (bool, H256, H256) {
    let signature = pair().sign_prehashed(&hash.0).0;
    (
        signature[64] == 1,
        H256::from_slice(&signature[..32]),
        H256::from_slice(&signature[32..64]),
    )
}

fn transaction_signature(hash: H256) -> TransactionSignature {
    let (odd_y_parity, r, s) = sign(hash);
    TransactionSignature::new(odd_y_parity, r, s).expect("valid signature")
}

fn max_fee_per_gas() -> U256 {
    <Runtime as pallet_evm::Config>::FeeCalculator::min_gas_price().0 * 2
}

fn eip1559_transaction() -> Transaction {
    let message = EIP1559TransactionMessage {
        chain_id: <Runtime as pallet_evm::Config>::ChainId::get(),
        nonce: U256::zero(),
        max_priority_fee_per_gas: U256::zero(),
        max_fee_per_gas: max_fee_per_gas(),
        gas_limit: 100_000.into(),
        action: TransactionAction::Call(H160::repeat_byte(0x22)),
        value: U256::one(),
        input: vec![],
        access_list: vec![],
    };
    let signature = transaction_signature(message.hash());

    Transaction::EIP1559(ethereum::EIP1559Transaction {
        chain_id: message.chain_id,
        nonce: message.nonce,
        max_priority_fee_per_gas: message.max_priority_fee_per_gas,
        max_fee_per_gas: message.max_fee_per_gas,
        gas_limit: message.gas_limit,
        action: message.action,
        value: message.value,
        input: message.input,
        access_list: message.access_list,
        signature,
    })
}

/// Self-sponsored transaction, so the authorization uses the nonce after the sender's increment.
fn eip7702_transaction(delegate: H160) -> Transaction {
    let chain_id = <Runtime as pallet_evm::Config>::ChainId::get();
    let mut authorization = AuthorizationListItem {
        chain_id,
        address: delegate,
        nonce: U256::one(),
        signature: MalleableTransactionSignature {
            odd_y_parity: false,
            r: H256::zero(),
            s: H256::zero(),
        },
    };
    let (odd_y_parity, r, s) = sign(authorization.authorization_message_hash());
    authorization.signature = MalleableTransactionSignature { odd_y_parity, r, s };

    let message = EIP7702TransactionMessage {
        chain_id,
        nonce: U256::zero(),
        max_priority_fee_per_gas: U256::zero(),
        max_fee_per_gas: max_fee_per_gas(),
        gas_limit: 100_000.into(),
        destination: TransactionAction::Call(H160::repeat_byte(0x22)),
        value: U256::zero(),
        data: vec![],
        access_list: vec![],
        authorization_list: vec![authorization],
    };
    let signature = transaction_signature(message.hash());

    Transaction::EIP7702(ethereum::EIP7702Transaction {
        chain_id: message.chain_id,
        nonce: message.nonce,
        max_priority_fee_per_gas: message.max_priority_fee_per_gas,
        max_fee_per_gas: message.max_fee_per_gas,
        gas_limit: message.gas_limit,
        destination: message.destination,
        value: message.value,
        data: message.data,
        access_list: message.access_list,
        authorization_list: message.authorization_list,
        signature,
    })
}

fn extrinsic(transaction: Transaction) -> UncheckedExtrinsic {
    UncheckedExtrinsic::new_bare(pallet_ethereum::Call::<Runtime>::transact { transaction }.into())
}

fn sender() -> H160 {
    pallet_ethereum::Call::<Runtime>::transact {
        transaction: eip1559_transaction(),
    }
    .check_self_contained()
    .expect("ethereum transaction")
    .expect("valid signature")
}

fn fund_sender() {
    let account = <Runtime as pallet_evm::Config>::AddressMapping::into_account_id(sender());
    assert_ok!(Balances::force_set_balance(
        RuntimeOrigin::root(),
        account.into(),
        1_000 * UNIT
    ));
}

#[test]
fn eip7702_transactions_are_rejected() {
    let rejected = TransactionValidityError::Invalid(InvalidTransaction::Call);

    // Delegating to `address(0)` removes a delegation, and is rejected too.
    for delegate in [DELEGATE, H160::zero()] {
        new_test_ext().execute_with(|| {
            fund_sender();
            let xt = extrinsic(eip7702_transaction(delegate));

            // Block import
            assert_eq!(Executive::apply_extrinsic(xt.clone()), Err(rejected));
            assert!(!pallet_evm::AccountCodes::<Runtime>::contains_key(sender()));
            assert_eq!(EVM::account_basic(&sender()).0.nonce, U256::zero());

            // Transaction pool
            assert_eq!(
                Executive::validate_transaction(
                    TransactionSource::External,
                    xt,
                    Default::default()
                ),
                Err(rejected)
            );
        });
    }
}

#[test]
fn other_ethereum_transactions_are_accepted() {
    new_test_ext().execute_with(|| {
        fund_sender();
        let xt = extrinsic(eip1559_transaction());

        assert_ok!(Executive::apply_extrinsic(xt).expect("valid transaction"));
        assert_eq!(EVM::account_basic(&sender()).0.nonce, U256::one());
    });

    new_test_ext().execute_with(|| {
        fund_sender();
        let xt = extrinsic(eip1559_transaction());

        assert_ok!(Executive::validate_transaction(
            TransactionSource::External,
            xt,
            Default::default()
        ));
    });
}
