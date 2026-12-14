// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {SafeERC20} from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import {Guarded} from "./Guarded.sol";
import {OutflowLimiter} from "./OutflowLimiter.sol";
import {MockAMM} from "./mocks/MockAMM.sol";

/// DELIBERATELY VULNERABLE: trusts a spot price. No repay or liquidation.
contract VulnerableLender is Guarded, OutflowLimiter {
    using SafeERC20 for IERC20;

    uint256 public constant LTV_BPS = 5_000;
    IERC20 public immutable token;
    MockAMM public immutable amm;
    mapping(address => uint256) public collateralOf;
    mapping(address => uint256) public debtOf;

    event CollateralDeposited(address indexed account, uint256 amount);
    event Borrowed(address indexed account, uint256 amount);

    error Undercollateralized();
    error TransferFailed();

    constructor(address admin, address guardian, uint256 limitBps_, IERC20 token_, MockAMM amm_)
        Guarded(admin, guardian)
        OutflowLimiter(limitBps_)
    {
        token = token_;
        amm = amm_;
    }

    receive() external payable {}

    function depositCollateral(uint256 amount) external whenNotPaused {
        token.safeTransferFrom(msg.sender, address(this), amount);
        collateralOf[msg.sender] += amount;
        emit CollateralDeposited(msg.sender, amount);
    }

    function borrow(uint256 amount) external whenNotPaused {
        uint256 value = (collateralOf[msg.sender] * amm.spotPrice()) / 1e18;
        if (debtOf[msg.sender] + amount > (value * LTV_BPS) / BPS) {
            revert Undercollateralized();
        }
        _consumeOutflow(amount);
        debtOf[msg.sender] += amount;
        (bool ok,) = msg.sender.call{value: amount}("");
        if (!ok) revert TransferFailed();
        emit Borrowed(msg.sender, amount);
    }
}