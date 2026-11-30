#pragma once

bool AcquireGameLease();
bool InstallPathRedirectHooks();
void RemovePathRedirectHooks();
void WriteRuntimeStatus(bool ready, const wchar_t* message);
