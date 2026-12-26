#pragma once

#include <atomic>
#include <condition_variable>
#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace deskpal {

class LinkClient;

// Automatic click-to-decoded-frame latency measurement (PLAN M3, protocol "Pengukur latency").
// A probe thread sends PROBE_CLICK; the decode thread reports the luma of the probe square for
// every decoded frame; the first frame whose square has flipped ends the measurement.
class LatencyProbe {
public:
    struct Result {
        uint32_t id = 0;
        int64_t clickToDecodedUs = -1;  // -1 = lost (no flip seen within the timeout)
        int64_t clickToDrawUs = -1;     // via clock offset; -1 when unknown
        int64_t rttUs = 0;
    };

    LatencyProbe(int count, int warmupMs) : count_(count), warmupMs_(warmupMs) {}

    // Blocking; run on its own thread. Returns when all probes are done or [stop] is set.
    void Run(LinkClient& link, const std::atomic<bool>& stop);

    // Decode thread: luma of the probe square in a freshly decoded frame.
    void OnFrameLuma(int luma, int64_t decodedUs);
    // Control thread: host drew the flipped square at [hostUs] (host clock).
    void OnAck(uint32_t id, int64_t hostUs, int64_t clockOffsetUs);

    bool finished() const { return finished_; }
    // One-line progress for the overlay.
    std::wstring Status() const;
    // Writes CSV next to the executable's working directory and prints percentiles. Returns the summary.
    std::string Report(const std::string& csvPath) const;

private:
    const int count_;
    const int warmupMs_;

    mutable std::mutex mutex_;
    std::condition_variable cv_;
    int lastLuma_ = -1;
    bool pending_ = false;
    bool expectWhite_ = false;
    uint32_t pendingId_ = 0;
    int64_t sentUs_ = 0;
    int64_t drawClientUs_ = -1;
    std::vector<Result> results_;
    std::atomic<bool> finished_{false};
};

}  // namespace deskpal
