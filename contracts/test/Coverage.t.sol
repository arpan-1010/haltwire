// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {OutflowLimiter} from "../src/OutflowLimiter.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";

contract CoverageTest is Test {
    address admin = makeAddr("admin");
    address guardian = makeAddr("guardian");

    function test_AdminPauseWorksWhenNotYetPaused() public {
        VulnerableVault vault = new VulnerableVault(admin, guardian, 1_000);
        assertFalse(vault.paused());
        vm.prank(admin);
        vault.adminPause();
        assertTrue(vault.paused());
    }

    function test_AdminPauseOverridesTheGuardiansTimedPause() public {
        VulnerableVault vault = new VulnerableVault(admin, guardian, 1_000);
        vm.prank(guardian);
        vault.pause();
        vm.warp(block.timestamp + 25 hours);
        assertFalse(vault.paused()); // the guardian's pause has expired

        vm.prank(admin);
        vault.adminPause();
        assertTrue(vault.paused());
        vm.warp(block.timestamp + 365 days);
        assertTrue(vault.paused()); // an admin pause never expires
    }

    function test_RejectsALimitAboveOneHundredPercent() public {
        vm.expectRevert(OutflowLimiter.InvalidLimit.selector);
        new VulnerableVault(admin, guardian, 10_001);
    }

    function test_AcceptsExactlyOneHundredPercent() public {
        VulnerableVault vault = new VulnerableVault(admin, guardian, 10_000);
        assertEq(vault.limitBps(), 10_000);
    }
}