// Fixture generator R1 (docs/MERGE-PLAN.md): memakai kode ASLI client C++ (Protocol.h Writer,
// Crypto.cpp) untuk menghasilkan byte yang harus disamai crate Rust bit per bit.
//
// Setiap pesan disusun dengan urutan panggilan yang sama persis dengan pengirimnya di
// windows-client/src (baris dicantumkan). Bila pengirim C++ berubah, ubah juga di sini.
//
//   cpp_fixtures.exe fixtures   -> stdout: "<label> <hex>" per baris
//   cpp_fixtures.exe dump-local -> stdout: identitas + trust store pengguna ini apa adanya.
//                                  Hanya membaca; tidak memanggil ClientIdentity::Load (yang bisa
//                                  membuat kunci/sertifikat baru).

#include "link/Protocol.h"
#include "security/ClientIdentity.h"
#include "security/Crypto.h"
#include "security/TrustStore.h"

#include <cstdio>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

using namespace deskpal;
using namespace deskpal::link;
using security::Bytes;

namespace {

std::string Hex(const std::vector<uint8_t>& b) { return security::ToHex(b); }

// LinkClient::SendControl (LinkClient.cpp:218): header lalu payload.
std::vector<uint8_t> Frame(uint16_t type, const std::vector<uint8_t>& payload) {
    Writer header;
    header.U16(type).U16(0).U32(static_cast<uint32_t>(payload.size()));
    std::vector<uint8_t> out = header.bytes();
    out.insert(out.end(), payload.begin(), payload.end());
    return out;
}

void Emit(const char* label, const std::vector<uint8_t>& bytes) { std::printf("%s %s\n", label, Hex(bytes).c_str()); }

Bytes Range(uint8_t start) {
    Bytes b(32);
    for (size_t i = 0; i < b.size(); ++i) b[i] = static_cast<uint8_t>(start + i);
    return b;
}

int Fixtures() {
    {  // LinkClient.cpp:61-63
        Writer hello;
        hello.U32(kMagic).U16(kVersion).U16(0).Str("Laptop Han \xE2\x9C\x93").Str("com.android.chrome/.Main").U16(60)
            .U8(kHelloFlagPair | 2).U32(0x01020304);
        Emit("hello-pair", Frame(kHello, hello.bytes()));
        Writer trusted;
        trusted.U32(kMagic).U16(kVersion).U16(0).Str("x").Str("").U16(30).U8(0 | 2).U32(42);
        Emit("hello-resume", Frame(kHello, trusted.bytes()));
    }
    Emit("pair-nonce", Frame(kPairNonce, Range(0xA0)));                    // LinkClient.cpp:158
    Emit("pair-confirm-same", Frame(kPairConfirm, {static_cast<uint8_t>(1)}));  // :178
    Emit("pair-confirm-differ", Frame(kPairConfirm, {static_cast<uint8_t>(0)}));
    {  // LinkClient.cpp:356-357
        Writer w;
        w.U32(7).U64(0x1122334455667788ULL);
        Emit("ping", Frame(kPing, w.bytes()));
    }
    {  // :227-229
        Writer w;
        w.U32(9).U64(123456789);
        Emit("probe-click", Frame(kProbeClick, w.bytes()));
    }
    Emit("request-keyframe", Frame(kRequestKeyframe, {}));  // :232
    {  // :235-237
        Writer w;
        w.Str("com.example/.A").U8(1);
        Emit("launch-app", Frame(kLaunchApp, w.bytes()));
    }
    Emit("show-desktop-start", Frame(kShowDesktop, {static_cast<uint8_t>(1)}));  // :240
    Emit("goodbye", Frame(kGoodbye, {}));                                       // :241
    {  // :245-247
        Writer w;
        w.U8(3).U8(0).U16(1).U16(1919).U16(1079).U32(0x1000).F32(-0.25f).F32(1.5f);
        Emit("mouse-scroll", Frame(kMouse, w.bytes()));
    }
    {  // :251-253
        Writer w;
        w.U8(0).U8(0).U16(2).U32(29).U32(0x3000);
        Emit("key-down", Frame(kKey, w.bytes()));
    }
    {  // :258-260
        Writer w;
        w.Str("Halo, dunia \xE2\x9C\x93");
        Emit("text", Frame(kText, w.bytes()));
    }
    Emit("clipboard-enable", Frame(kClipboardEnable, {static_cast<uint8_t>(1)}));  // :314
    {  // :318-321
        Writer w;
        w.Str("salin \xE2\x9C\x93");
        Emit("clipboard-text", Frame(kClipboardText, w.bytes()));
    }
    {  // LinkClient.cpp:127-128, DataExchange.cpp:216-217, AudioClient.cpp:48-49
        Writer v, f, a;
        v.U32(kMagic).U32(0xA1B2C3D4).U8(kStreamVideo);
        f.U32(kMagic).U32(0xA1B2C3D4).U8(kStreamFile);
        a.U32(kMagic).U32(0xA1B2C3D4).U8(kStreamAudio);
        Emit("attach-video", v.bytes());
        Emit("attach-file", f.bytes());
        Emit("attach-audio", a.bytes());
    }
    {  // FileTransfer.cpp:33-34, 44-45, 53-54
        Writer offer, chunk, end;
        offer.Str("laporan \xC3\xB1.pdf").U64(1234567890ULL);
        chunk.U32(65536);
        end.U32(0);
        Emit("file-offer", offer.bytes());
        Emit("file-chunk-header", chunk.bytes());
        Emit("file-end", end.bytes());
    }
    {  // Crypto.cpp: PairingCommitment / PairingCode / Sha256 dengan input tetap.
        const Bytes hostFp = Range(0x00), clientFp = Range(0x20), hostNonce = Range(0x40), clientNonce = Range(0x60);
        Emit("pair-commitment", security::PairingCommitment(hostFp, clientFp, hostNonce));
        std::printf("pair-code %s\n", security::PairingCode(hostFp, clientFp, hostNonce, clientNonce).c_str());
        const Bytes otherNonce = Range(0x61);
        std::printf("pair-code-2 %s\n", security::PairingCode(hostFp, clientFp, hostNonce, otherNonce).c_str());
        const Bytes abc{'a', 'b', 'c'};
        Emit("sha256-abc", security::Sha256(abc));
    }
    return 0;
}

int DumpLocal() {
    const auto cert = security::DataDirectory() / L"client.cer";
    std::ifstream in(cert, std::ios::binary);
    const Bytes der((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    if (der.empty()) std::printf("identity none\n");
    else std::printf("identity %s\n", Hex(security::Sha256(der)).c_str());
    security::TrustStore store;
    if (!store.Load()) {
        std::printf("trust unreadable\n");
        return 1;
    }
    for (const auto& p : store.phones())
        std::printf("phone %s\t%s\t%s\n", p.fingerprintHex.c_str(), p.lastHost.c_str(), p.name.c_str());
    return 0;
}

}  // namespace

int main(int argc, char** argv) {
    const std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "fixtures") return Fixtures();
    if (mode == "dump-local") return DumpLocal();
    std::fprintf(stderr, "usage: cpp_fixtures fixtures|dump-local\n");
    return 2;
}
