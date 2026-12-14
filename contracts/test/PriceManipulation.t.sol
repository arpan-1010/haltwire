// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {VulnerableLender} from "../src/VulnerableLender.sol";
import {OutflowLimiter} from "../src/OutflowLimiter.sol";
import {MockToken} from "../src/mocks/MockToken.sol";
import {MockAMM} from "../src/mocks/MockAMM.sol";
import {MockFlashLender} from "../src/mocks/MockFlashLender.sol";
import {PriceAttacker} from "../src/attackers/PriceAttacker.sol";

contract PriceManipulationTest is Test {
    address admin = makeAddr("admin");
    address guardian = makeAddr("guardian");

    function _setup(uint256 limit) internal returns (VulnerableLender lender, PriceAttacker attacker) {
        MockToken token = new MockToken();
        MockAMM amm = new MockAMM(token);
        token.mint(address(this), 100 ether);
        token.approve(address(amm), 100 ether);
        amm.seed{value: 100 ether}(100 ether);

        lender = new VulnerableLender(admin, guardian, limit, token, amm);
        vm.deal(address(lender), 100 ether);
        MockFlashLender flash = new MockFlashLender();
        vm.deal(address(flash), 200 ether);
        attacker = new PriceAttacker(flash, lender);
    }

    function test_UnguardedLenderLosesFunds() public {
        (VulnerableLender lender, PriceAttacker attacker) = _setup(0);
        attacker.attack(200 ether, 20 ether, 89 ether);
        assertEq(address(lender).balance, 11 ether);
        assertGt(address(attacker).balance, 60 ether);
    }

    function test_LimiterBlocksLargeBorrow() public {
        (VulnerableLender lender, PriceAttacker attacker) = _setup(1_000);
        vm.expectRevert(
            abi.encodeWithSelector(OutflowLimiter.OutflowLimitExceeded.selector, 89 ether, 10 ether)
        );
        attacker.attack(200 ether, 20 ether, 89 ether);
        assertEq(address(lender).balance, 100 ether);
    }

    /// Honest result: the limit caps the loss but does not fix the oracle.
    function test_LimiterCapsButDoesNotPreventLoss() public {
        (VulnerableLender lender, PriceAttacker attacker) = _setup(1_000);
        attacker.attack(200 ether, 3 ether, 10 ether);
        assertEq(address(lender).balance, 90 ether);
        assertGt(address(attacker).balance, 6 ether);
    }

    function test_PauseStopsAttack() public {
        (VulnerableLender lender, PriceAttacker attacker) = _setup(0);
        vm.prank(guardian);
        lender.pause();
        vm.expectRevert(Pausable.EnforcedPause.selector);
        attacker.attack(200 ether, 20 ether, 89 ether);
    }
}