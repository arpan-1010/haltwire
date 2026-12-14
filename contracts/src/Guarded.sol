// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {AccessControl} from "@openzeppelin/contracts/access/AccessControl.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";

abstract contract Guarded is AccessControl, Pausable {
    bytes32 public constant GUARDIAN_ROLE = keccak256("GUARDIAN_ROLE");
    uint256 public constant GUARDIAN_PAUSE_DURATION = 24 hours;

    bool public guardianArmed = true;
    uint256 public guardianPauseExpiry; // 0 means no expiry

    error GuardianDisarmed();

    constructor(address admin, address guardian) {
        _grantRole(DEFAULT_ADMIN_ROLE, admin);
        _grantRole(GUARDIAN_ROLE, guardian);
    }

    function paused() public view virtual override returns (bool) {
        if (!super.paused()) return false;
        return guardianPauseExpiry == 0 || block.timestamp < guardianPauseExpiry;
    }

    /// One temporary pause, then the admin must re-arm the guardian.
    function pause() external onlyRole(GUARDIAN_ROLE) {
        if (!guardianArmed) revert GuardianDisarmed();
        guardianArmed = false;
        guardianPauseExpiry = block.timestamp + GUARDIAN_PAUSE_DURATION;
        _pause();
    }

    function adminPause() external onlyRole(DEFAULT_ADMIN_ROLE) {
        guardianPauseExpiry = 0;
        if (!super.paused()) _pause();
    }

    /// Also re-arms the guardian.
    function unpause() external onlyRole(DEFAULT_ADMIN_ROLE) {
        guardianArmed = true;
        guardianPauseExpiry = 0;
        if (super.paused()) _unpause();
    }
}