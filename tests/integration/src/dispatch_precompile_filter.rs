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
#![cfg(test)]

use crate::setup::*;
use astar_primitives::precompiles::DispatchFilterValidate;
use fp_evm::{ExitError, PrecompileFailure};
use frame_support::{
    dispatch::{DispatchClass, DispatchInfo, GetDispatchInfo, Pays},
    traits::Contains,
};
use pallet_evm_precompile_dispatch::DispatchValidateT;
use parity_scale_codec::Compact;
use xcm::{
    v5::{Location, WeightLimit, Xcm},
    VersionedAssets, VersionedLocation, VersionedXcm,
};

/// Whitelisted Calls are defined in the runtime
#[test]
fn filter_accepts_batch_call_with_whitelisted_calls() {
    ExtBuilder::default().build().execute_with(|| {
        let inner_call = RuntimeCall::DappStaking(DappStakingCall::Call::claim_staker_rewards {});
        let call = RuntimeCall::Utility(UtilityCall::batch {
            calls: vec![inner_call],
        });
        assert!(WhitelistedCalls::contains(&call));
    });
}

#[test]
fn filter_rejects_non_whitelisted_batch_calls() {
    ExtBuilder::default().build().execute_with(|| {
        // CASE1 - only non whitelisted calls
        let transfer_call = RuntimeCall::Balances(BalancesCall::transfer_allow_death {
            dest: MultiAddress::Id(CAT),
            value: 100_000_000_000,
        });
        let transfer = Box::new(transfer_call);
        let call = Box::new(RuntimeCall::Utility(UtilityCall::batch {
            calls: vec![*transfer.clone()],
        }));

        // Utility call containing Balances Call
        assert!(!WhitelistedCalls::contains(&call));

        // CASE 2 - now whitelisted mixed with whitelisted calls

        let staking_call = RuntimeCall::DappStaking(DappStakingCall::Call::claim_staker_rewards {});
        let staking = Box::new(staking_call);

        let call = Box::new(RuntimeCall::Utility(UtilityCall::batch {
            calls: vec![*transfer, *staking.clone()],
        }));

        // Utility call containing Balances Call and Dappsstaking Call Fails filter
        assert!(!WhitelistedCalls::contains(&call));
    });
}

#[test]
fn filter_accepts_whitelisted_calls() {
    ExtBuilder::default().build().execute_with(|| {
        // Dappstaking call works
        let stake_call = RuntimeCall::DappStaking(DappStakingCall::Call::claim_staker_rewards {});
        assert!(WhitelistedCalls::contains(&stake_call));

        #[cfg(not(feature = "shiden"))]
        {
            assert!(WhitelistedCalls::contains(&RuntimeCall::Democracy(
                pallet_democracy::Call::remove_vote { index: 0 }
            )));
            assert!(WhitelistedCalls::contains(&RuntimeCall::Democracy(
                pallet_democracy::Call::undelegate {}
            )));
            assert!(WhitelistedCalls::contains(&RuntimeCall::Democracy(
                pallet_democracy::Call::unlock {
                    target: MultiAddress::Id(ALICE)
                }
            )));
        }
    });
}

#[test]
fn filter_rejects_non_whitelisted_calls() {
    ExtBuilder::default().build().execute_with(|| {
        // Random call from non whitelisted pallet doesn't work
        let transfer_call = RuntimeCall::Balances(BalancesCall::transfer_allow_death {
            dest: MultiAddress::Id(CAT),
            value: 100_000_000_000,
        });
        assert!(!WhitelistedCalls::contains(&transfer_call));

        let assets_transfer = RuntimeCall::Assets(pallet_assets::Call::transfer {
            id: Compact(0),
            target: MultiAddress::Address20(H160::repeat_byte(0x01).into()),
            amount: 100,
        });
        assert!(!WhitelistedCalls::contains(&assets_transfer));

        #[cfg(not(feature = "shiden"))]
        assert!(!WhitelistedCalls::contains(&RuntimeCall::Democracy(
            pallet_democracy::Call::delegate {
                to: MultiAddress::Id(BOB),
                conviction: pallet_democracy::Conviction::None,
                balance: 100,
            }
        )));
    })
}

#[test]
fn filter_accepts_whitelisted_batch_all_calls() {
    ExtBuilder::default().build().execute_with(|| {
        let inner_call1 = RuntimeCall::DappStaking(DappStakingCall::Call::claim_staker_rewards {});
        let inner_call2 = RuntimeCall::DappStaking(DappStakingCall::Call::claim_staker_rewards {});
        let call = RuntimeCall::Utility(UtilityCall::batch_all {
            calls: vec![inner_call1, inner_call2],
        });
        assert!(WhitelistedCalls::contains(&call));
    });
}

#[test]
fn test_correct_dispatch_info_works() {
    ExtBuilder::default().build().execute_with(|| {
        // Mock implementation
        struct Filter;
        struct AccountId;
        enum RuntimeCall {
            System,
            DappStaking,
        }
        impl GetDispatchInfo for RuntimeCall {
            fn get_dispatch_info(&self) -> DispatchInfo {
                // Default is Pays::Yes and DispatchCall::Normal
                DispatchInfo::default()
            }
        }
        impl Contains<RuntimeCall> for Filter {
            fn contains(t: &RuntimeCall) -> bool {
                match t {
                    RuntimeCall::DappStaking => true,
                    _ => false,
                }
            }
        }
        // Case 1: Whitelisted Call with correct Dispatch info
        assert_eq!(
            DispatchFilterValidate::<RuntimeCall, Filter>::validate_before_dispatch(
                &AccountId,
                &RuntimeCall::DappStaking
            ),
            Option::None
        );
        // Case 2: Non-Whitelisted Call with correct Dispatch Info
        assert_eq!(
            DispatchFilterValidate::<RuntimeCall, Filter>::validate_before_dispatch(
                &AccountId,
                &RuntimeCall::System
            ),
            Option::Some(PrecompileFailure::Error {
                exit_status: ExitError::Other("call filtered out".into()),
            })
        );
    });
}

#[test]
fn test_incorrect_dispatch_info_fails() {
    ExtBuilder::default().build().execute_with(|| {
        // Mock implementation
        struct Filter;
        struct AccountId;
        enum RuntimeCall {
            DappStaking,
        }
        impl GetDispatchInfo for RuntimeCall {
            fn get_dispatch_info(&self) -> DispatchInfo {
                DispatchInfo {
                    call_weight: Weight::default(),
                    extension_weight: Weight::default(),
                    class: DispatchClass::Normal,
                    // Should have been Pays::Yes for call to pass
                    pays_fee: Pays::No,
                }
            }
        }
        impl Contains<RuntimeCall> for Filter {
            fn contains(t: &RuntimeCall) -> bool {
                match t {
                    RuntimeCall::DappStaking => true,
                }
            }
        }

        // WhiteListed Call fails because of incorrect DispatchInfo
        assert_eq!(
            DispatchFilterValidate::<RuntimeCall, Filter>::validate_before_dispatch(
                &AccountId,
                &RuntimeCall::DappStaking
            ),
            Option::Some(PrecompileFailure::Error {
                exit_status: ExitError::Other("invalid call".into()),
            })
        );
    })
}
