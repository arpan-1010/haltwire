// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Script, console} from "forge-std/Script.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";

/// Small public-testnet deployment: one vault with a 10% hourly outflow limit and a separate guardian.
contract DeploySepolia is Script {
    function run() external {
        uint256 key = vm.envUint("PRIVATE_KEY");
        address guardian = vm.envAddress("GUARDIAN_ADDRESS");
        address admin = vm.addr(key);

        vm.startBroadcast(key);
        VulnerableVault vault = new VulnerableVault(admin, guardian, 1_000);
        vault.deposit{value: 0.01 ether}();
        vm.stopBroadcast();

        console.log("SEPOLIA_VAULT", address(vault));
    }
}