cmake_minimum_required(VERSION 3.24)
project(ts4accel_runtime LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_WINDOWS_EXPORT_ALL_SYMBOLS OFF)

include(FetchContent)
FetchContent_Declare(
  minhook
  GIT_REPOSITORY https://github.com/TsudaKageyu/minhook.git
  GIT_TAG v1.3.4
  GIT_SHALLOW TRUE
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
  src/path_redirect.cpp
  src/path_redirect.h
)

target_compile_definitions(ts4accel_runtime PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
target_link_libraries(ts4accel_runtime PRIVATE minhook)
set_target_properties(ts4accel_runtime PROPERTIES OUTPUT_NAME "ts4accel_runtime" PREFIX "")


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
endif()
