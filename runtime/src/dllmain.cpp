#include <windows.h>

#include <string>

#include "compiled_snapshot.h"
#include "path_redirect.h"

namespace {
DWORD WINAPI Initialize(LPVOID) {
    if (!AcquireGameLease()) {
        WriteRuntimeStatus(false, L"Another accelerated Sims 4 process is already using this workspace");
        return 1u;
    }
    CompiledSnapshotStats snapshot{};
    const bool snapshotReady = InstallCompiledSnapshot(&snapshot);
    const bool hooksReady = InstallPathRedirectHooks();
    if (!hooksReady) {
        WriteRuntimeStatus(false, L"Mods package redirect hook installation failed");
        return 1u;
    }

    if (snapshotReady) {
        const std::wstring status =
            L"Physical shadow redirect active; compiled TGI snapshot staged read-only for a verified resource-manager adapter: "
            + std::to_wstring(snapshot.sourceCount) + L" sources, "
            + std::to_wstring(snapshot.resourceCount) + L" resources, "
            + std::to_wstring(snapshot.uniqueTgiCount) + L" unique TGIs";
        WriteRuntimeStatus(true, status.c_str());
    } else {
        WriteRuntimeStatus(
            true,
            L"Physical shadow redirect active; compiled TGI snapshot unavailable");
    }
    return 0u;
}
} // namespace

BOOL APIENTRY DllMain(HMODULE module, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(module);
        const HANDLE thread = CreateThread(nullptr, 0, Initialize, nullptr, 0, nullptr);
        if (thread) {
            CloseHandle(thread);
        }
    } else if (reason == DLL_PROCESS_DETACH) {
        // The process is exiting and the DLL is not designed for live unload.
        // Avoid MinHook thread suspension or other cleanup under the loader lock.
    }
    return TRUE;
}
