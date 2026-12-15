// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {VulnerableLender} from "../src/VulnerableLender.sol";
import {MockToken} from "../src/mocks/MockToken.sol";
import {MockAMM} from "../src/mocks/MockAMM.sol";
import {BenignTrader} from "../src/mocks/BenignTrader.sol";

contract BenignTraderTest is Test {
    VulnerableLender lender;
    MockAMM amm;
    MockToken token;
    BenignTrader trader;

    function setUp() public {
        token = new MockToken();
        amm = new MockAMM(token);
        token.mint(address(this), 100 ether);
        token.approve(address(amm), 100 ether);
        amm.seed{value: 100 ether}(100 ether);

        lender = new VulnerableLender(makeAddr("admin"), makeAddr("guardian"), 0, token, amm);
        vm.deal(address(lender), 100 ether);

        trader = new BenignTrader(lender);
        vm.deal(address(trader), 100 ether);
        token.mint(address(trader), 1_000 ether);
        trader.approveAll();
        trader.deposit(400 ether);
    }

    function test_SwapAndBorrowMovesPriceAndBorrows() public {
        uint256 priceBefore = amm.spotPrice();
        trader.swapAndBorrow(true, 2 ether, 0.1 ether, 0);
        assertGt(amm.spotPrice(), priceBefore);
        assertEq(lender.debtOf(address(trader)), 0.1 ether);
    }

    function test_TopUpFromReceiveHookAddsCollateral() public {
        uint256 before = lender.collateralOf(address(trader));
        trader.swapAndBorrow(false, 1 ether, 0.1 ether, 3 ether);
        assertEq(lender.collateralOf(address(trader)), before + 3 ether);
    }
}