#include "path_policy.h"

#include <initializer_list>
#include <stdexcept>
#include <string>

#define CHECK(condition) do { if (!(condition)) throw std::runtime_error(#condition); } while (false)

int main() {
    using namespace ts4accel;
    const auto real = NormalizeRedirectComparisonPath(L"\\\\?\\C:\\Users\\Owner\\Mods");
    const std::wstring shadow = L"\\\\?\\D:\\Accelerator\\Shadow\\Mods";
    const auto classify = [&](std::wstring_view path) {
        return ClassifyRedirectPath(path, real, shadow);
    };
    const auto valid = classify(L"C:\\Users\\Owner\\Mods\\__TS4Accel\\Shard.PACKAGE");
    CHECK(valid && valid->generatedPackage);
    CHECK(valid->path == shadow + L"\\__ts4accel\\shard.package");
    CHECK(classify(L"C:/Users/Owner/Mods/__TS4Accel/shard.package"));
    CHECK(classify(L"\\\\?\\C:\\Users\\Owner\\Mods\\__TS4Accel\\shard.package"));
    const auto config = classify(L"C:\\Users\\Owner\\Mods\\Resource.cfg");
    CHECK(config && !config->generatedPackage);
    const auto directory = classify(L"C:\\Users\\Owner\\Mods\\__TS4Accel");
    CHECK(directory && !directory->generatedPackage);
    const auto enumeration = classify(L"C:\\Users\\Owner\\Mods\\__TS4Accel\\*.package");
    CHECK(enumeration && !enumeration->generatedPackage);
    CHECK(!classify(L"C:\\Users\\Owner\\ModsOther\\__TS4Accel\\shard.package"));
    CHECK(!classify(L"C:\\Users\\Owner\\Mods\\__TS4AccelOther\\shard.package"));
    CHECK(!classify(L"C:\\Users\\Owner\\Mods\\ordinary.package"));
    CHECK(!classify(L"Mods\\__TS4Accel\\shard.package"));
    CHECK(!classify(L"\\\\?\\C:/Users/Owner/Mods/__TS4Accel/shard.package"));
    const std::wstring prefix = L"C:\\Users\\Owner\\Mods\\__TS4Accel\\";
    for (const auto* unsafe : {L"..\\outside.package", L".\\shard.package", L"nested\\..\\shard.package",
             L".. \\outside.package", L"nested.\\shard.package", L"nested \\shard.package",
             L"\\shard.package", L"nested\\\\shard.package", L"shard.package:payload.package",
             L"shard.package.", L"shard.package ", L"*\\shard.package", L"?\\shard.package",
             L"shard.package\\", L"shard.package/", L"NUL.package", L"con.package",
             L"COM1.package", L"lpt\u00b2.package", L"bad\n.package"}) {
        CHECK(!classify(prefix + unsafe));
    }
    CHECK(!classify(L"C:\\Users\\Owner\\Mods\\Resource.cfg\\"));
    const auto uncReal = NormalizeRedirectComparisonPath(L"\\\\?\\UNC\\server\\share\\Mods");
    const auto unc = ClassifyRedirectPath(L"\\\\server\\share\\Mods\\__TS4Accel\\a.package", uncReal, shadow);
    CHECK(unc && unc->generatedPackage);
    CHECK(!ClassifyRedirectPath(L"anything", L"", shadow));
    CHECK(!ClassifyRedirectPath(L"anything", real, L""));
    return 0;
}
