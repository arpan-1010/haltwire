// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";
import {OutflowLimiter} from "../src/OutflowLimiter.sol";

contract AbnormalWithdrawalTest is Test {
    address admin = makeAddr("admin");
    address guardian = makeAddr("guardian");
    address operator = makeAddr("operator");
    address payable thief = payable(makeAddr("thief"));

    function _setup(uint256 limit) internal returns (VulnerableVault vault) {
        vault = new VulnerableVault(admin, guardian, limit);
        vm.startPrank(admin);
        vault.grantRole(vault.OPERATOR_ROLE(), operator);
        vm.stopPrank();
        vm.deal(address(this), 100 ether);
        vault.deposit{value: 100 ether}();
    }

    function _take(VulnerableVault vault, uint256 amount) internal {
        vm.prank(operator);
        vault.operatorWithdraw(thief, amount);
    }

    function test_UnguardedStolenKeyDrains() public {
        VulnerableVault vault = _setup(0);
        _take(vault, 90 ether);
        assertEq(thief.balance, 90 ether);
    }

    function test_LimiterBlocksLargeWithdrawal() public {
        VulnerableVault vault = _setup(1_000);
        vm.expectRevert(
            abi.encodeWithSelector(OutflowLimiter.OutflowLimitExceeded.selector, 90 ether, 10 ether)
        );
        _take(vault, 90 ether);
    }

    function test_PauseStopsFollowUp() public {
        VulnerableVault vault = _setup(1_000);
        _take(vault, 10 ether);
        vm.prank(guardian);
        vault.pause();
        vm.expectRevert(Pausable.EnforcedPause.selector);
        _take(vault, 1 ether);
    }

    function test_WindowResetsSoSlowDrainIsPossible() public {
        VulnerableVault vault = _setup(1_000);
        _take(vault, 10 ether);
        vm.warp(block.timestamp + 1 hours);
        _take(vault, 9 ether);
        assertEq(thief.balance, 19 ether);
    }
}