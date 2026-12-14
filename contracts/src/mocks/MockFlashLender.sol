// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

interface IFlashBorrower {
    function onFlashLoan() external payable;
}

contract MockFlashLender {
    error NotRepaid();

    receive() external payable {}

    function flashLoan(uint256 amount) external {
        uint256 balanceBefore = address(this).balance;
        IFlashBorrower(msg.sender).onFlashLoan{value: amount}();
        if (address(this).balance < balanceBefore) revert NotRepaid();
    }
}