// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Guarded} from "./Guarded.sol";
import {OutflowLimiter} from "./OutflowLimiter.sol";

/// DELIBERATELY VULNERABLE. Testnet only.
contract VulnerableVault is Guarded, OutflowLimiter {
    bytes32 public constant OPERATOR_ROLE = keccak256("OPERATOR_ROLE");
    mapping(address => uint256) public balances;

    event Deposited(address indexed account, uint256 amount);
    event Withdrawn(address indexed account, uint256 amount);
    event OperatorWithdrawal(address indexed operator, address indexed to, uint256 amount);

    error InsufficientBalance();
    error TransferFailed();

    constructor(address admin, address guardian, uint256 limitBps_)
        Guarded(admin, guardian)
        OutflowLimiter(limitBps_)
    {}

    function deposit() external payable whenNotPaused {
        balances[msg.sender] += msg.value;
        emit Deposited(msg.sender, msg.value);
    }

    function withdraw(uint256 amount) external whenNotPaused {
        uint256 balance = balances[msg.sender];
        if (amount > balance) revert InsufficientBalance();
        _consumeOutflow(amount);
        (bool ok,) = msg.sender.call{value: amount}("");
        if (!ok) revert TransferFailed();
        balances[msg.sender] = balance - amount; // BUG: updated after the call
        emit Withdrawn(msg.sender, amount);
    }

    /// FLAW: a single key can move everyone's funds.
    function operatorWithdraw(address payable to, uint256 amount)
        external
        onlyRole(OPERATOR_ROLE)
        whenNotPaused
    {
        _consumeOutflow(amount);
        (bool ok,) = to.call{value: amount}("");
        if (!ok) revert TransferFailed();
        emit OperatorWithdrawal(msg.sender, to, amount);
    }
}