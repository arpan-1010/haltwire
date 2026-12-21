// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {Script, console} from "forge-std/Script.sol";
import {VulnerableVault} from "../src/VulnerableVault.sol";
import {VulnerableLender} from "../src/VulnerableLender.sol";
import {MockToken} from "../src/mocks/MockToken.sol";
import {MockAMM} from "../src/mocks/MockAMM.sol";
import {MockFlashLender} from "../src/mocks/MockFlashLender.sol";
import {ReentrancyAttacker} from "../src/attackers/ReentrancyAttacker.sol";
import {PriceAttacker} from "../src/attackers/PriceAttacker.sol";
import {BenignTrader} from "../src/mocks/BenignTrader.sol";
import {BoundedReentrancyAttacker} from "../src/attackers/BoundedReentrancyAttacker.sol";

contract DeployDemo is Script {
    address admin;
    address guardian;

    function run() external {
        uint256 key = vm.envUint("PRIVATE_KEY");
        admin = vm.addr(key);
        guardian = vm.addr(uint256(keccak256("guardian")));

        vm.startBroadcast(key);
        _reentrancy("VAULT_A", "ATTACKER_A", 0);
        _reentrancy("VAULT_LIMITED", "ATTACKER_LIMITED", 1_000);
        _operator();
        _price();
        vm.stopBroadcast();
    }

    function _reentrancy(string memory vaultName, string memory attackerName, uint256 limit) internal {
        VulnerableVault vault = new VulnerableVault(admin, guardian, limit);
        vault.deposit{value: 10 ether}();
        console.log(vaultName, address(vault));
        console.log(attackerName, address(new ReentrancyAttacker(vault)));
        console.log(string.concat("BOUNDED_", attackerName), address(new BoundedReentrancyAttacker(vault)));
    }

    function _operator() internal {
        VulnerableVault vault = new VulnerableVault(admin, guardian, 0);
        vault.grantRole(vault.OPERATOR_ROLE(), admin);
        vault.deposit{value: 10 ether}();
        console.log("VAULT_B", address(vault));
    }

    function _price() internal {
        MockToken token = new MockToken();
        MockAMM amm = new MockAMM(token);
        token.mint(admin, 100 ether);
        token.approve(address(amm), 100 ether);
        amm.seed{value: 100 ether}(100 ether);

        VulnerableLender lender = new VulnerableLender(admin, guardian, 0, token, amm);
        (bool ok,) = address(lender).call{value: 100 ether}("");
        require(ok, "fund lender");

        MockFlashLender flash = new MockFlashLender();
        (ok,) = address(flash).call{value: 200 ether}("");
        require(ok, "fund flash");

        console.log("AMM", address(amm));
        console.log("LENDER", address(lender));
        console.log("ATTACKER_PRICE", address(new PriceAttacker(flash, lender)));
        console.log("TRADER", address(new BenignTrader(lender)));
    }
}