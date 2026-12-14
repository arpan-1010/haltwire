// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";
import {ReentrancyAttacker} from "../src/attackers/ReentrancyAttacker.sol";

contract ReentrancyTest is Test {
    address admin = makeAddr("admin");
    address guardian = makeAddr("guardian");
    address alice = makeAddr("alice");

    function _setup(uint256 limit) internal returns (VulnerableVault vault, ReentrancyAttacker attacker) {
        vault = new VulnerableVault(admin, guardian, limit);
        vm.deal(alice, 10 ether);
        vm.prank(alice);
        vault.deposit{value: 10 ether}();
        attacker = new ReentrancyAttacker(vault);
    }

    function test_UnguardedVaultIsDrained() public {
        (VulnerableVault vault, ReentrancyAttacker attacker) = _setup(0);
        attacker.attack{value: 1 ether}();
        assertEq(address(vault).balance, 0);
        assertEq(address(attacker).balance, 11 ether);
    }

    function test_LimiterStopsDrain() public {
        (VulnerableVault vault, ReentrancyAttacker attacker) = _setup(1_000);
        // The inner limit error makes the outer ETH transfer fail.
        vm.expectRevert(VulnerableVault.TransferFailed.selector);
        attacker.attack{value: 1 ether}();
        assertEq(address(vault).balance, 10 ether);
    }

    function test_PauseStopsAttack() public {
        (VulnerableVault vault, ReentrancyAttacker attacker) = _setup(0);
        vm.prank(guardian);
        vault.pause();
        vm.expectRevert(Pausable.EnforcedPause.selector);
        attacker.attack{value: 1 ether}();
    }
}