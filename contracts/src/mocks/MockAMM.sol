// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {SafeERC20} from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";

/// Constant-product pool with no fee and no LP shares.
contract MockAMM {
    using SafeERC20 for IERC20;

    IERC20 public immutable token;
    uint256 public ethReserve;
    uint256 public tokenReserve;

    event Swapped(address indexed account, uint256 ethReserve, uint256 tokenReserve);

    error TransferFailed();

    constructor(IERC20 token_) {
        token = token_;
    }

    function seed(uint256 tokenAmount) external payable {
        token.safeTransferFrom(msg.sender, address(this), tokenAmount);
        ethReserve += msg.value;
        tokenReserve += tokenAmount;
    }

    /// Wei per 1e18 token units.
    function spotPrice() external view returns (uint256) {
        return (ethReserve * 1e18) / tokenReserve;
    }

    function swapEthForToken() external payable returns (uint256 out) {
        out = (tokenReserve * msg.value) / (ethReserve + msg.value);
        ethReserve += msg.value;
        tokenReserve -= out;
        token.safeTransfer(msg.sender, out);
        emit Swapped(msg.sender, ethReserve, tokenReserve);
    }

    function swapTokenForEth(uint256 amountIn) external returns (uint256 out) {
        out = (ethReserve * amountIn) / (tokenReserve + amountIn);
        token.safeTransferFrom(msg.sender, address(this), amountIn);
        tokenReserve += amountIn;
        ethReserve -= out;
        (bool ok,) = msg.sender.call{value: out}("");
        if (!ok) revert TransferFailed();
        emit Swapped(msg.sender, ethReserve, tokenReserve);
    }
}