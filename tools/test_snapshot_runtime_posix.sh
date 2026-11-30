#!/usr/bin/env bash
set -euo pipefail

compiler="${CXX:-c++}"
output="${TMPDIR:-/tmp}/ts4accel-snapshot-runtime-test"
"$compiler" \
  -std=c++23 \
  -Wall -Wextra -Werror \
  -Dwmain=main \
  -Iruntime/tests/win32_shim \
  -Iruntime/src \
  runtime/src/compiled_snapshot.cpp \
  runtime/tests/snapshot_tests.cpp \
  -o "$output"
"$output"
rm -f "$output"
echo "compiled snapshot runtime test passed"

cache_output="${TMPDIR:-/tmp}/ts4accel-cache-policy-test"
"$compiler" \
  -std=c++23 \
  -Wall -Wextra -Werror \
  -Iruntime/src \
  runtime/src/cache_policy.cpp \
  runtime/tests/cache_policy_tests.cpp \
  -o "$cache_output"
"$cache_output"
rm -f "$cache_output"
echo "generated package cache policy test passed"

# Exercise release semantics too: test checks must survive NDEBUG.
for test in cache_policy path_policy; do
  release_output="${TMPDIR:-/tmp}/ts4accel-${test}-release-test"
  "$compiler" -std=c++23 -DNDEBUG -Wall -Wextra -Werror -Iruntime/src \
    "runtime/src/${test}.cpp" "runtime/tests/${test}_tests.cpp" -o "$release_output"
  "$release_output"
  rm -f "$release_output"
  echo "${test} release test passed"
done

readonly_output="${TMPDIR:-/tmp}/ts4accel-readonly-open-release-test"
"$compiler" -std=c++23 -DNDEBUG -Wall -Wextra -Werror -Iruntime/src \
  runtime/tests/readonly_open_tests.cpp -o "$readonly_output"
"$readonly_output"
rm -f "$readonly_output"
echo "redirected read-only open Release callback-shim test passed"
