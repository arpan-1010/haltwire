// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

abstract contract OutflowLimiter {
    uint256 public constant WINDOW = 1 hours;
    uint256 public constant BPS = 10_000;

    uint256 public immutable limitBps; // 0 disables the limit
    uint256 public windowStart;
    uint256 public windowLimit;
    uint256 public windowOutflow;

    error InvalidLimit();
    error OutflowLimitExceeded(uint256 attempted, uint256 limit);

    constructor(uint256 limitBps_) {
        if (limitBps_ > BPS) revert InvalidLimit();
        limitBps = limitBps_;
    }

    /// Must be called BEFORE the ETH leaves the contract.
    function _consumeOutflow(uint256 amount) internal {
        if (limitBps == 0) return;
        if (windowStart == 0 || block.timestamp >= windowStart + WINDOW) {
            windowStart = block.timestamp;
            windowLimit = (address(this).balance * limitBps) / BPS;
            windowOutflow = 0;
        }
        windowOutflow += amount;
        if (windowOutflow > windowLimit) {
            revert OutflowLimitExceeded(windowOutflow, windowLimit);
        }
    }
}