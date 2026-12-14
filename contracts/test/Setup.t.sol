// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";

contract Dummy is Pausable {
    function pause() external {
        _pause();
    }
}

contract SetupTest is Test {
    function test_PauseWorks() public {
        Dummy dummy = new Dummy();
        dummy.pause();
        assertTrue(dummy.paused());
    }
}