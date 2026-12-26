#pragma once
#include "net/TlsStream.h"
#include <functional>
#include <istream>

namespace deskpal {
// After ATTACH, send one file, returning only after the host confirms publication.
std::string UploadFile(TlsStream& stream, const std::string& name, uint64_t size, std::istream& input,
                       const std::function<bool()>& cancelled, const std::function<void(unsigned)>& progress);
}
