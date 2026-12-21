// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";
import {BoundedReentrancyAttacker} from "../src/attackers/BoundedReentrancyAttacker.sol";

contract BoundedReentrancyTest is Test {
    function test_TakesOnlyTheRequestedRounds() public {
        VulnerableVault vault = new VulnerableVault(makeAddr("admin"), makeAddr("guardian"), 0);
        vm.deal(address(this), 11 ether);
        vault.deposit{value: 10 ether}();

        BoundedReentrancyAttacker attacker = new BoundedReentrancyAttacker(vault);
        attacker.attack{value: 0.02 ether}(4);

        // Paid in 0.02, withdrew 4 times 0.02.
        assertEq(address(attacker).balance, 0.08 ether);
        assertEq(address(vault).balance, 10 ether + 0.02 ether - 0.08 ether);
    }
}