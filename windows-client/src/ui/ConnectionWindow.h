#pragma once
namespace deskpal {
struct Options;
// Native device picker. Returns false when the user closes it.
bool ShowConnectionWindow(Options& options);
}
