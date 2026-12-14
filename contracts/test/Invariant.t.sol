// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";
import {OutflowLimiter} from "../src/OutflowLimiter.sol";

contract VaultHandler is Test {
    VulnerableVault public immutable vault;
    address[] public actors;

    constructor(VulnerableVault vault_) {
        vault = vault_;
        actors.push(makeAddr("a"));
        actors.push(makeAddr("b"));
        actors.push(makeAddr("c"));
    }

    function deposit(uint256 seed, uint256 amount) external {
        address actor = actors[seed % actors.length];
        amount = bound(amount, 1, 100 ether);
        vm.deal(actor, amount);
        vm.prank(actor);
        vault.deposit{value: amount}();
    }

    function withdraw(uint256 seed, uint256 amount) external {
        address actor = actors[seed % actors.length];
        uint256 balance = vault.balances(actor);
        if (balance == 0) return;
        amount = bound(amount, 1, balance);
        vm.prank(actor);
        vault.withdraw(amount);
    }

    function sumBalances() external view returns (uint256 sum) {
        for (uint256 i; i < actors.length; i++) {
            sum += vault.balances(actors[i]);
        }
    }
}

contract VaultInvariantTest is Test {
    VulnerableVault vault;
    VaultHandler handler;

    function setUp() public {
        vault = new VulnerableVault(makeAddr("admin"), makeAddr("guardian"), 1_000);
        handler = new VaultHandler(vault);
        targetContract(address(handler));
    }

    /// Holds for honest EOA users. The reentrancy test shows how it breaks.
    function invariant_BalanceCoversDeposits() public view {
        assertGe(address(vault).balance, handler.sumBalances());
    }

    function testFuzz_WithdrawRespectsLimit(uint256 amount) public {
        address alice = makeAddr("alice");
        vm.deal(alice, 100 ether);
        vm.prank(alice);
        vault.deposit{value: 100 ether}();
        amount = bound(amount, 1, 100 ether);

        if (amount > 10 ether) {
            vm.expectRevert(
                abi.encodeWithSelector(OutflowLimiter.OutflowLimitExceeded.selector, amount, 10 ether)
            );
        }
        vm.prank(alice);
        vault.withdraw(amount);
    }
}