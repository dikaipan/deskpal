#include "probe/LatencyProbe.h"

#include "link/LinkClient.h"
#include "util/Common.h"

#include <algorithm>
#include <chrono>
#include <fstream>
#include <random>
#include <thread>

namespace deskpal {

namespace {
constexpr int64_t kTimeoutUs = 1'000'000;
constexpr int kLumaThreshold = 128;

int64_t Percentile(std::vector<int64_t> v, double p) {
    if (v.empty()) return -1;
    std::sort(v.begin(), v.end());
    const size_t index = static_cast<size_t>(p * (v.size() - 1) + 0.5);
    return v[std::min(index, v.size() - 1)];
}
}  // namespace

void LatencyProbe::Run(LinkClient& link, const std::atomic<bool>& stop) {
    using namespace std::chrono;
    std::this_thread::sleep_for(milliseconds(warmupMs_));
    std::mt19937 rng(12345);
    // Random spacing so clicks do not lock onto the host's or our vsync phase.
    std::uniform_int_distribution<int> gapMs(150, 350);

    for (int i = 1; i <= count_ && !stop; ++i) {
        {
            std::unique_lock lock(mutex_);
            if (lastLuma_ < 0) {  // no frame seen yet
                cv_.wait_for(lock, seconds(2), [&] { return lastLuma_ >= 0 || stop; });
                if (lastLuma_ < 0) continue;
            }
            pending_ = true;
            expectWhite_ = lastLuma_ <= kLumaThreshold;  // the square flips on every click
            pendingId_ = static_cast<uint32_t>(i);
            drawClientUs_ = -1;
            sentUs_ = NowUs();
        }
        link.SendProbeClick(static_cast<uint32_t>(i));

        std::unique_lock lock(mutex_);
        cv_.wait_for(lock, microseconds(kTimeoutUs), [&] { return !pending_ || stop; });
        if (pending_) {
            pending_ = false;
            if (!stop) results_.push_back({static_cast<uint32_t>(i), -1, -1, link.rttUs()});
            lock.unlock();
            // A late flip would be mistaken for the next probe's; let it arrive first.
            std::this_thread::sleep_for(milliseconds(500));
        } else {
            results_.back().rttUs = link.rttUs();
            lock.unlock();
        }
        std::this_thread::sleep_for(milliseconds(gapMs(rng)));
    }
    finished_ = true;
}

void LatencyProbe::OnFrameLuma(int luma, int64_t decodedUs) {
    std::lock_guard lock(mutex_);
    lastLuma_ = luma;
    if (pending_ && (luma > kLumaThreshold) == expectWhite_) {
        pending_ = false;
        Result r;
        r.id = pendingId_;
        r.clickToDecodedUs = decodedUs - sentUs_;
        if (drawClientUs_ >= 0) r.clickToDrawUs = drawClientUs_ - sentUs_;
        results_.push_back(r);
    }
    cv_.notify_all();
}

void LatencyProbe::OnAck(uint32_t id, int64_t hostUs, int64_t clockOffsetUs) {
    std::lock_guard lock(mutex_);
    if (clockOffsetUs == 0) return;
    const int64_t drawClient = hostUs - clockOffsetUs;
    if (pending_ && id == pendingId_) {
        drawClientUs_ = drawClient;
    } else if (!results_.empty() && results_.back().id == id && results_.back().clickToDrawUs < 0) {
        results_.back().clickToDrawUs = drawClient - sentUs_;  // ack arrived after the frame
    }
}

std::wstring LatencyProbe::Status() const {
    std::lock_guard lock(mutex_);
    std::vector<int64_t> ok;
    for (const auto& r : results_)
        if (r.clickToDecodedUs >= 0) ok.push_back(r.clickToDecodedUs);
    wchar_t buf[160];
    swprintf(buf, 160, L"probe %zu/%d  p50 %.1f ms  p95 %.1f ms%s", results_.size(), count_,
             Percentile(ok, 0.50) / 1000.0, Percentile(ok, 0.95) / 1000.0, finished_ ? L"  (done)" : L"");
    return buf;
}

std::string LatencyProbe::Report(const std::string& csvPath) const {
    std::lock_guard lock(mutex_);
    std::ofstream csv(csvPath);
    csv << "probe_id,click_to_decoded_ms,click_to_host_draw_ms,rtt_ms\n";
    std::vector<int64_t> decoded, draw;
    int lost = 0;
    for (const auto& r : results_) {
        csv << r.id << ',' << (r.clickToDecodedUs >= 0 ? std::to_string(r.clickToDecodedUs / 1000.0) : "lost") << ','
            << (r.clickToDrawUs >= 0 ? std::to_string(r.clickToDrawUs / 1000.0) : "") << ',' << r.rttUs / 1000.0
            << '\n';
        if (r.clickToDecodedUs >= 0) decoded.push_back(r.clickToDecodedUs); else ++lost;
        if (r.clickToDrawUs >= 0) draw.push_back(r.clickToDrawUs);
    }
    char buf[512];
    snprintf(buf, sizeof(buf),
             "latency click->decoded (n=%zu, lost=%d): p50 %.1f ms, p95 %.1f ms, p99 %.1f ms, max %.1f ms | "
             "click->host draw p50 %.1f ms | CSV %s",
             decoded.size(), lost, Percentile(decoded, 0.50) / 1000.0, Percentile(decoded, 0.95) / 1000.0,
             Percentile(decoded, 0.99) / 1000.0, Percentile(decoded, 1.0) / 1000.0, Percentile(draw, 0.50) / 1000.0,
             csvPath.c_str());
    return buf;
}

}  // namespace deskpal
