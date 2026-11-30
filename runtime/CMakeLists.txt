cmake_minimum_required(VERSION 3.24)
project(ts4accel_runtime LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_WINDOWS_EXPORT_ALL_SYMBOLS OFF)

# Cargo is the sole product-version authority. Reconfigure automatically when
# the workspace manifest changes; retain the full prerelease string in the PE.
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
  "${CMAKE_CURRENT_SOURCE_DIR}/../Cargo.toml")
file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/../Cargo.toml" _cargo_lines)
set(_in_workspace_package FALSE)
foreach(_line IN LISTS _cargo_lines)
  if(_line MATCHES "^\\[workspace\\.package\\][ \t]*(#.*)?$")
    set(_in_workspace_package TRUE)
  elseif(_line MATCHES "^\\[")
    set(_in_workspace_package FALSE)
  elseif(_in_workspace_package AND _line MATCHES "^version[ \t]*=[ \t]*\"([^\"]+)\"")
    set(TS4ACCEL_VERSION "${CMAKE_MATCH_1}")
  endif()
endforeach()
if(NOT TS4ACCEL_VERSION MATCHES "^([0-9]+)\\.([0-9]+)\\.([0-9]+)([-+][0-9A-Za-z.+-]+)?$")
  message(FATAL_ERROR "Cargo workspace.package.version must be a supported semantic version")
endif()
set(TS4ACCEL_VERSION_MAJOR "${CMAKE_MATCH_1}")
set(TS4ACCEL_VERSION_MINOR "${CMAKE_MATCH_2}")
set(TS4ACCEL_VERSION_PATCH "${CMAKE_MATCH_3}")
foreach(_part MAJOR MINOR PATCH)
  if(TS4ACCEL_VERSION_${_part} GREATER 65535)
    message(FATAL_ERROR "Cargo version component exceeds the PE version-resource range")
  endif()
endforeach()
set(TS4ACCEL_VERSION_FLAGS "0")
if(TS4ACCEL_VERSION MATCHES "-")
  set(TS4ACCEL_VERSION_FLAGS "VS_FF_PRERELEASE")
endif()

include(FetchContent)
FetchContent_Declare(
  minhook
  GIT_REPOSITORY https://github.com/TsudaKageyu/minhook.git
  GIT_TAG c3fcafdc10146beb5919319d0683e44e3c30d537 # v1.3.4
)
FetchContent_MakeAvailable(minhook)

add_library(ts4accel_runtime SHARED
  src/dllmain.cpp
  src/compiled_snapshot.cpp
  src/compiled_snapshot.h
  src/cache_policy.cpp
  src/cache_policy.h
  src/path_policy.cpp
  src/path_policy.h
  src/readonly_open.h
  src/last_error.h
  src/path_redirect.cpp
  src/path_redirect.h
)

target_compile_definitions(ts4accel_runtime PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
target_link_libraries(ts4accel_runtime PRIVATE minhook)
set_target_properties(ts4accel_runtime PROPERTIES OUTPUT_NAME "ts4accel_runtime" PREFIX "")

if(WIN32)
  enable_language(RC)
  configure_file(src/runtime_version.rc.in "${CMAKE_CURRENT_BINARY_DIR}/runtime_version.rc" @ONLY)
  target_sources(ts4accel_runtime PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/runtime_version.rc")
endif()


if(WIN32)
  enable_testing()
  add_executable(ts4accel_readonly_open_tests tests/readonly_open_tests.cpp)
  target_include_directories(ts4accel_readonly_open_tests PRIVATE src)
  add_test(NAME redirected_readonly_open COMMAND ts4accel_readonly_open_tests)
  add_executable(ts4accel_path_policy_tests tests/path_policy_tests.cpp src/path_policy.cpp)
  target_include_directories(ts4accel_path_policy_tests PRIVATE src)
  add_test(NAME path_redirect_policy COMMAND ts4accel_path_policy_tests)

  add_executable(ts4accel_snapshot_tests
    tests/snapshot_tests.cpp
    src/compiled_snapshot.cpp
    src/compiled_snapshot.h
  )
  target_include_directories(ts4accel_snapshot_tests PRIVATE src)
  target_compile_definitions(ts4accel_snapshot_tests PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
  if(MINGW)
    target_link_options(ts4accel_snapshot_tests PRIVATE -municode)
  endif()
  add_test(NAME compiled_snapshot_runtime COMMAND ts4accel_snapshot_tests)

  add_executable(ts4accel_cache_policy_tests
    tests/cache_policy_tests.cpp
    src/cache_policy.cpp
    src/cache_policy.h
  )
  target_include_directories(ts4accel_cache_policy_tests PRIVATE src)
  target_compile_definitions(ts4accel_cache_policy_tests PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
  add_test(NAME generated_package_cache_policy COMMAND ts4accel_cache_policy_tests)

  add_executable(ts4accel_hook_contract_tests
    tests/hook_contract_tests.cpp
    src/path_policy.cpp
    src/cache_policy.cpp
  )
  target_include_directories(ts4accel_hook_contract_tests PRIVATE src)
  target_compile_definitions(ts4accel_hook_contract_tests PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
  target_link_libraries(ts4accel_hook_contract_tests PRIVATE minhook)
  add_test(NAME production_hook_contracts COMMAND ts4accel_hook_contract_tests)

  add_executable(ts4accel_native_runtime_tests tests/native_runtime_tests.cpp)
  target_compile_definitions(ts4accel_native_runtime_tests PRIVATE
    UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX
    "TS4ACCEL_EXPECTED_VERSION=\"${TS4ACCEL_VERSION}\""
    "TS4ACCEL_EXPECTED_VERSION_MAJOR=${TS4ACCEL_VERSION_MAJOR}"
    "TS4ACCEL_EXPECTED_VERSION_MINOR=${TS4ACCEL_VERSION_MINOR}"
    "TS4ACCEL_EXPECTED_VERSION_PATCH=${TS4ACCEL_VERSION_PATCH}"
  )
  target_link_libraries(ts4accel_native_runtime_tests PRIVATE version)
  add_dependencies(ts4accel_native_runtime_tests ts4accel_runtime)
  if(MINGW)
    target_link_options(ts4accel_native_runtime_tests PRIVATE -municode)
  endif()
  foreach(policy observe normalize)
    add_test(NAME native_dll_${policy}
      COMMAND ts4accel_native_runtime_tests $<TARGET_FILE:ts4accel_runtime> ${policy})
    set_tests_properties(native_dll_${policy} PROPERTIES TIMEOUT 45)
  endforeach()

  set(TS4ACCEL_CLI "" CACHE FILEPATH "Built Rust CLI for the required actual-launcher integration gate")
  if(TS4ACCEL_CLI)
    if(NOT EXISTS "${TS4ACCEL_CLI}")
      message(FATAL_ERROR "TS4ACCEL_CLI was specified but its executable does not exist")
    endif()
    find_package(Python3 3.10 REQUIRED COMPONENTS Interpreter)
    add_library(ts4accel_fixture_simulation SHARED tests/fixture_simulation.cpp)
    set_target_properties(ts4accel_fixture_simulation PROPERTIES OUTPUT_NAME "Simulation_x64" PREFIX "")
    add_executable(ts4accel_fixture_game tests/launcher_fixture.cpp)
    set_target_properties(ts4accel_fixture_game PROPERTIES OUTPUT_NAME "TS4_x64")
    target_compile_definitions(ts4accel_fixture_game PRIVATE TS4ACCEL_FIXTURE_GAME)
    target_link_libraries(ts4accel_fixture_game PRIVATE ts4accel_fixture_simulation)
    add_executable(ts4accel_launcher_tests tests/launcher_fixture.cpp)
    add_dependencies(ts4accel_launcher_tests ts4accel_runtime ts4accel_fixture_game)
    foreach(_fixture ts4accel_fixture_game ts4accel_launcher_tests)
      target_compile_definitions(${_fixture} PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
      if(MINGW)
        target_link_options(${_fixture} PRIVATE -municode)
      endif()
    endforeach()
    add_test(NAME actual_rust_launcher
      COMMAND ts4accel_launcher_tests "${TS4ACCEL_CLI}"
        $<TARGET_FILE:ts4accel_runtime> $<TARGET_FILE:ts4accel_fixture_game>
        $<TARGET_FILE:ts4accel_fixture_simulation>
        "${CMAKE_CURRENT_SOURCE_DIR}/../fixtures/synthetic.package")
    set_tests_properties(actual_rust_launcher PROPERTIES TIMEOUT 90)
    add_test(NAME native_pe_analyzer
      COMMAND "${Python3_EXECUTABLE}" "${CMAKE_CURRENT_SOURCE_DIR}/tests/check_binary_report.py"
        --cli "${TS4ACCEL_CLI}" --game $<TARGET_FILE:ts4accel_fixture_game>
        --simulation $<TARGET_FILE:ts4accel_fixture_simulation>)
    set_tests_properties(native_pe_analyzer PROPERTIES TIMEOUT 40)
  else()
    message(STATUS "Standalone DLL tests only: actual Rust launcher integration requires -DTS4ACCEL_CLI=<built CLI>. scripts/build.ps1 always supplies it.")
  endif()
endif()
