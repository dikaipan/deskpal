#include "link/FileTransfer.h"
#include "link/Protocol.h"
#include <algorithm>
#include <chrono>
#include <stdexcept>
#include <thread>

namespace deskpal {
namespace {
void Send(TlsStream& stream, const std::vector<uint8_t>& bytes) {
    if (!stream.SendAll(bytes.data(), bytes.size())) throw std::runtime_error("Koneksi file terputus");
}
std::string Reply(TlsStream& stream) {
    uint8_t header[3];
    if (!stream.RecvAll(header, sizeof(header))) throw std::runtime_error("HP tidak menjawab pengiriman file");
    link::Reader r(header, sizeof(header));
    const bool success = r.U8() == 1;
    const size_t count = r.U16();
    if (count > 1024) throw std::runtime_error("Balasan file tidak valid");
    std::string message(count, '\0');
    if (count && !stream.RecvAll(message.data(), count)) throw std::runtime_error("Balasan file terputus");
    if (!success) throw std::runtime_error(message);
    return message;
}
}

std::string UploadFile(TlsStream& stream, const std::string& name, uint64_t size, std::istream& input,
                       const std::function<bool()>& cancelled, const std::function<void(unsigned)>& progress) {
    if (name.empty() || name.size() > 240 || name == "." || name == ".." ||
        name.find_first_of("/\\") != std::string::npos ||
        std::any_of(name.begin(), name.end(), [](unsigned char c) { return c < 32; }) || size > link::kMaxFileSize)
        throw std::runtime_error("Nama file tidak valid atau ukuran melebihi 2 GiB");
    link::Writer metadata;
    metadata.Str(name).U64(size);
    Send(stream, metadata.bytes());
    Reply(stream);
    std::vector<uint8_t> data(link::kFileChunk);
    uint64_t sent = 0;
    const auto start = std::chrono::steady_clock::now();
    while (sent < size && !cancelled()) {
        const size_t count = static_cast<size_t>(std::min<uint64_t>(data.size(), size - sent));
        input.read(reinterpret_cast<char*>(data.data()), static_cast<std::streamsize>(count));
        if (input.gcount() != static_cast<std::streamsize>(count)) throw std::runtime_error("Ukuran file berubah saat dikirim");
        link::Writer header;
        header.U32(static_cast<uint32_t>(count));
        Send(stream, header.bytes());
        if (!stream.SendAll(data.data(), count)) throw std::runtime_error("Koneksi file terputus");
        sent += count;
        progress(static_cast<unsigned>(std::min<uint64_t>(99, sent * 100 / size)));
        std::this_thread::sleep_until(start + std::chrono::microseconds(sent * 1'000'000 / (8 * 1024 * 1024)));
    }
    if (cancelled()) throw std::runtime_error("Pengiriman dibatalkan");
    link::Writer end;
    end.U32(0);
    Send(stream, end.bytes());
    auto result = Reply(stream);
    progress(100);
    return result;
}
}
