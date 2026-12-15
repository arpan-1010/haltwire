// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {VulnerableLender} from "../VulnerableLender.sol";
import {MockAMM} from "./MockAMM.sol";

/// Honest router-style contract that generates realistic training traffic.
/// It swaps and borrows in one transaction, and sometimes adds collateral
/// from its receive hook, which is a legitimate reentrant call.
contract BenignTrader {
    VulnerableLender public immutable lender;
    MockAMM public immutable amm;
    IERC20 public immutable token;
    uint256 private pendingTopUp;

    constructor(VulnerableLender lender_) {
        lender = lender_;
        amm = lender_.amm();
        token = lender_.token();
    }

    receive() external payable {
        uint256 amount = pendingTopUp;
        if (amount != 0 && msg.sender == address(lender)) {
            pendingTopUp = 0;
            lender.depositCollateral(amount);
        }
    }

    function approveAll() external {
        token.approve(address(lender), type(uint256).max);
        token.approve(address(amm), type(uint256).max);
    }

    function deposit(uint256 amount) external {
        lender.depositCollateral(amount);
    }

    function swapAndBorrow(bool buyToken, uint256 swapAmount, uint256 borrowAmount, uint256 topUpAmount) external {
        if (buyToken) {
            amm.swapEthForToken{value: swapAmount}();
        } else {
            amm.swapTokenForEth(swapAmount);
        }
        pendingTopUp = topUpAmount;
        lender.borrow(borrowAmount);
        pendingTopUp = 0;
    }
}