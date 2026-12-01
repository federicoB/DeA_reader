cmake_minimum_required(VERSION 3.18)

project(dea_reader C)

set(CMAKE_C_STANDARD 99)

set(CMAKE_INCLUDE_CURRENT_DIR ON)

# Tests are opt-in so the normal build needs no network and no extra code:
#   cmake -DDEA_TESTS=ON . && make && ctest --output-on-failure
option(DEA_TESTS "Build the fixture tests (downloads cJSON)" OFF)

find_library(LIBUSB_LIBRARY
        NAMES usb
        PATH_SUFFIXES "lib" "lib32" "lib64")

if (LIBUSB_LIBRARY)
    add_executable(dea_reader dea_decode.c deaprotocol.c wvutils.c main.c)
    target_link_libraries(dea_reader ${LIBUSB_LIBRARY})
    target_link_libraries(dea_reader m)
elseif (DEA_TESTS)
    message(WARNING "libusb not found: building the tests only, not dea_reader")
else ()
    message(FATAL_ERROR "libusb (libusb-dev) not found")
endif ()

if (DEA_TESTS)
    if (POLICY CMP0135) # extracted files get the extraction time (CMake 3.24+)
        cmake_policy(SET CMP0135 NEW)
    endif ()
    include(FetchContent)
    FetchContent_Declare(cjson
            URL https://github.com/DaveGamble/cJSON/archive/refs/tags/v1.7.18.tar.gz
            URL_HASH SHA256=3aa806844a03442c00769b83e99970be70fbef03735ff898f4811dd03b9f5ee5
            SOURCE_SUBDIR do-not-build) # only the sources are needed, not cJSON's own build
    FetchContent_MakeAvailable(cjson)

    enable_testing()

    add_executable(run_fixtures tests/run_fixtures.c dea_decode.c ${cjson_SOURCE_DIR}/cJSON.c)
    target_include_directories(run_fixtures PRIVATE ${cjson_SOURCE_DIR})
    add_test(NAME fixtures
            COMMAND run_fixtures ${CMAKE_CURRENT_SOURCE_DIR}/tests/fixtures)

    add_executable(test_decode tests/test_decode.c dea_decode.c)
    add_test(NAME decode_units COMMAND test_decode)
endif ()
