#include "security/TrustStore.h"

#include <cstdlib>
#include <iostream>

void Check(bool condition, const char* message) {
    if (!condition) {
        std::cerr << message << '\n';
        std::exit(1);
    }
}

int main() {
    using namespace deskpal::security;
    TrustStore store;  // In memory only: never reads or changes the user's trust file or keys.
    const std::string xiaomiFp(64, 'a'), iqooFp(64, 'b'), unknownFp(64, 'c');
    store.Put({xiaomiFp, "Xiaomi", "127.0.0.1"});
    store.Put({iqooFp, "I2401", "127.0.0.1"});

    // Reproduce the old source of the wrong title: address lookup returns the previous phone.
    Check(store.FindByHost("127.0.0.1")->name == "Xiaomi", "shared address fixture failed");
    const auto* connected = store.RememberConnection(iqooFp, "127.0.0.1");
    Check(connected && connected->name == "I2401", "authenticated iQOO must keep its own name");
    Check(store.Find(xiaomiFp)->name == "Xiaomi", "connecting iQOO must preserve Xiaomi");

    connected = store.RememberConnection(iqooFp, "192.168.1.10");
    Check(connected && connected->name == "I2401" && connected->lastHost == "192.168.1.10",
          "Wi-Fi address change must preserve identity and name");
    Check(store.Find(xiaomiFp)->lastHost == "127.0.0.1", "other phone address must stay unchanged");
    Check(!store.RememberConnection(unknownFp, "127.0.0.1"), "unknown certificate must not create trust");
    Check(store.phones().size() == 2, "unknown certificate must leave trust entries unchanged");

    // Re-pairing supplies the phone's current name, repairing any previously polluted label.
    store.Put({iqooFp, "Xiaomi", "127.0.0.1"});
    store.Put({iqooFp, "I2401", "127.0.0.1"});
    connected = store.RememberConnection(iqooFp, "127.0.0.1");
    Check(connected && connected->name == "I2401", "re-paired name must survive reconnect");
    Check(store.phones().size() == 2, "re-pairing must update the existing identity");
    std::cout << "Shared-address identity regression passed\n";
}
