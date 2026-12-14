// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {IAccessControl} from "@openzeppelin/contracts/access/IAccessControl.sol";
import {Guarded} from "../src/Guarded.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";

contract GuardianTest is Test {
    address admin = makeAddr("admin");
    address guardian = makeAddr("guardian");
    address stranger = makeAddr("stranger");
    VulnerableVault vault;

    function setUp() public {
        vault = new VulnerableVault(admin, guardian, 1_000);
    }

    function _expectUnauthorized(address who, bytes32 role) internal {
        vm.expectRevert(
            abi.encodeWithSelector(IAccessControl.AccessControlUnauthorizedAccount.selector, who, role)
        );
    }

    function _guardianPause() internal {
        vm.prank(guardian);
        vault.pause();
    }

    function test_GuardianCanPause() public {
        _guardianPause();
        assertTrue(vault.paused());
    }

    function test_StrangerCannotPause() public {
        _expectUnauthorized(stranger, vault.GUARDIAN_ROLE());
        vm.prank(stranger);
        vault.pause();
    }

    function test_GuardianCannotUnpauseOrMoveFunds() public {
        bytes32 adminRole = vault.DEFAULT_ADMIN_ROLE();
        bytes32 operatorRole = vault.OPERATOR_ROLE();

        _expectUnauthorized(guardian, adminRole);
        vm.prank(guardian);
        vault.unpause();

        _expectUnauthorized(guardian, operatorRole);
        vm.prank(guardian);
        vault.operatorWithdraw(payable(guardian), 0);
    }

    function test_GuardianPauseExpires() public {
        _guardianPause();
        vm.warp(block.timestamp + 24 hours);
        assertFalse(vault.paused());
    }

    function test_GuardianStaysDisarmedUntilAdminRearms() public {
        _guardianPause();
        vm.warp(block.timestamp + 24 hours);

        vm.expectRevert(Guarded.GuardianDisarmed.selector);
        _guardianPause();

        vm.prank(admin);
        vault.unpause();
        _guardianPause();
        assertTrue(vault.paused());
    }

    function test_AdminPauseDoesNotExpire() public {
        _guardianPause();
        vm.prank(admin);
        vault.adminPause();
        vm.warp(block.timestamp + 30 days);
        assertTrue(vault.paused());
    }
}